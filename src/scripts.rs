//! Small, deterministic Rhai programs attached to scene nodes.
use crate::{Node, Project, Result, Run, Scene};
use rhai::{AST, Engine, OptimizationLevel, Scope};
use std::collections::VecDeque;
use std::sync::OnceLock;
pub const MAX_BYTES: usize = 8192;
const MAX_PROGRAMS: usize = 128;
pub const PLATE: &str = r#"// Hold the switch for two seconds
if inside && state == 0 {
    timer += dt;
    hint = "Оставайтесь на плите";
    if timer + 0.000001 >= 2.0 {
        state = 1;
        emit = true;
        hint = "Проход открыт";
        log = "Дверь запущена";
    }
}
if left { timer = 0.0; }
"#;
pub const INTERACT: &str = r#"if inside {
    hint = "Пробел — действие";
    if pressed {
        emit = true;
        state += 1;
        log = "Действие " + state;
    }
}"#;
pub const CLOCK: &str = r#"timer += dt;
if timer >= 1.0 {
    timer = 0.0;
    emit = true;
    state += 1;
}"#;
pub fn example(name: &str) -> Project {
    let mut p = crate::gate_example(name);
    let s = &mut p.scenes[0];
    s.name = "Delay".into();
    s.actors[1].script = PLATE.into();
    p
}
fn engine() -> &'static Engine {
    static ENGINE: OnceLock<Engine> = OnceLock::new();
    ENGINE.get_or_init(|| {
        let mut e = Engine::new();
        e.set_optimization_level(OptimizationLevel::None)
            .set_strict_variables(true)
            .set_allow_shadowing(false)
            .set_allow_looping(false)
            .set_max_expr_depths(24)
            .set_max_operations(2000)
            .set_max_variables(48)
            .set_max_string_size(1024)
            .set_max_array_size(64)
            .set_max_map_size(24);
        for name in ["eval", "print", "debug", "import", "export", "Fn", "call"] {
            e.disable_symbol(name);
        }
        e
    })
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Memory {
    pub state: i64,
    pub timer: f64,
}
#[derive(Clone, Copy, Default)]
pub(crate) struct Inputs {
    pub motion: crate::platform::Motion,
    pub inside: bool,
    pub previous: bool,
    pub score: usize,
    pub pressed: bool,
    pub frame: u64,
    pub held: bool,
}
impl Inputs {
    fn scope(self, n: &Node, m: Memory) -> Scope<'static> {
        let mut s = Scope::new();
        s.push_constant("dt", 1.0_f64 / 60.)
            .push_constant("grounded", self.motion.grounded)
            .push_constant("landed", self.motion.landed)
            .push_constant("vy", self.motion.velocity as f64)
            .push_constant("frame", self.frame as i64)
            .push_constant("score", self.score as i64)
            .push_constant("inside", self.inside)
            .push_constant("entered", self.inside && !self.previous)
            .push_constant("left", !self.inside && self.previous)
            .push_constant("pressed", self.pressed)
            .push_constant("held", self.held)
            .push("state", m.state)
            .push("timer", m.timer)
            .push("speed", n.speed as f64)
            .push("spin", n.spin as f64)
            .push("visible", n.visible)
            .push("emit", false)
            .push("hint", String::new())
            .push("log", String::new());
        s
    }
}
fn compile(source: &str) -> Result<AST> {
    if source.len() > MAX_BYTES {
        return Err("Скрипт длиннее 8192 байт".into());
    }
    let n = Node::new(crate::Shape::Group);
    engine()
        .compile_with_scope(&Inputs::default().scope(&n, Memory::default()), source)
        .map_err(crate::err)
}
pub fn check(source: &str) -> Result<()> {
    compile(source).map(|_| ())
}
impl Project {
    pub fn check_scripts(&self) -> Result<()> {
        for s in self.scenes.iter().chain(&self.prefabs) {
            for (i, n) in s
                .actors
                .iter()
                .filter(|n| !n.script.trim().is_empty())
                .enumerate()
            {
                if i >= MAX_PROGRAMS {
                    return Err(format!("{} — максимум {MAX_PROGRAMS} скриптов", s.name));
                }
                check(&n.script).map_err(|e| format!("{} / {} — {}", s.name, n.name, e))?;
            }
        }
        Ok(())
    }
}
#[derive(Clone)]
struct Program {
    ast: AST,
    memory: Memory,
    failed: bool,
}
#[derive(Clone, Default)]
pub struct Runtime {
    slots: Vec<Option<Program>>,
    pub frame: u64,
    pub console: VecDeque<String>,
    pub hint: String,
    remaining: u32,
    pub errors: usize,
    pub(crate) held: bool,
}
fn string(s: &Scope, key: &str) -> Result<String> {
    s.get_value::<rhai::ImmutableString>(key)
        .map(|v| v.chars().take(180).collect())
        .ok_or_else(|| format!("{key}: ожидается строка"))
}
fn number(s: &Scope, key: &str) -> Result<f64> {
    s.get_value::<f64>(key)
        .or_else(|| s.get_value::<i64>(key).map(|v| v as f64))
        .filter(|n| n.is_finite())
        .ok_or_else(|| format!("{key}: ожидается конечное число"))
}
fn boolean(s: &Scope, key: &str) -> Result<bool> {
    s.get_value(key)
        .ok_or_else(|| format!("{key}: ожидается true или false"))
}
impl Runtime {
    pub(crate) fn new(scene: &Scene) -> Self {
        let mut r = Self {
            slots: vec![None; scene.actors.len()],
            ..Self::default()
        };
        for (i, n) in scene.actors.iter().enumerate() {
            if !n.script.trim().is_empty()
                && let Err(e) = r.reload(i, &n.script)
            {
                r.errors += 1;
                r.record(&n.name, &e);
            }
        }
        r
    }
    pub fn memory(&self, i: usize) -> Option<Memory> {
        Some(self.slots.get(i)?.as_ref()?.memory)
    }
    fn record(&mut self, name: &str, msg: &str) {
        if self.console.len() == 64 {
            self.console.pop_front();
        }
        self.console
            .push_back(format!("[{}] {} · {}", self.frame, name, msg));
    }
    fn reload(&mut self, i: usize, source: &str) -> Result<()> {
        if i >= self.slots.len() {
            return Err("Нет объекта".into());
        }
        if source.trim().is_empty() {
            self.slots[i] = None;
            return Ok(());
        }
        if self.slots[i].is_none() && self.slots.iter().flatten().count() >= MAX_PROGRAMS {
            return Err("Лимит скриптов".into());
        }
        let ast = compile(source)?;
        let memory = self.memory(i).unwrap_or_default();
        self.slots[i] = Some(Program {
            ast,
            memory,
            failed: false,
        });
        Ok(())
    }
    pub(crate) fn begin(&mut self) {
        self.frame += 1;
        self.remaining = self.remaining.saturating_sub(1);
        if self.remaining == 0 {
            self.hint.clear();
        }
    }
    pub(crate) fn step(&mut self, i: usize, n: &mut Node, input: Inputs) -> bool {
        let Some(program) = self.slots[i].as_mut() else {
            return false;
        };
        if program.failed {
            return false;
        }
        let mut s = input.scope(n, program.memory);
        let apply = || -> Result<(Memory, f32, f32, bool, bool, String, String)> {
            engine()
                .run_ast_with_scope(&mut s, &program.ast)
                .map_err(crate::err)?;
            let state = s
                .get_value::<i64>("state")
                .ok_or("state: ожидается целое число")?;
            let timer = number(&s, "timer")?;
            Ok((
                Memory { state, timer },
                number(&s, "speed")?.clamp(0., 32.) as f32,
                number(&s, "spin")?.clamp(-3600., 3600.) as f32,
                boolean(&s, "visible")?,
                boolean(&s, "emit")?,
                string(&s, "hint")?,
                string(&s, "log")?,
            ))
        };
        let mut apply = apply;
        match apply() {
            Ok((mem, speed, spin, visible, emit, hint, log)) => {
                program.memory = mem;
                n.speed = speed;
                n.spin = spin;
                n.visible = visible;
                if !hint.is_empty() {
                    self.hint = hint;
                    self.remaining = 75;
                }
                if !log.is_empty() {
                    self.record(&n.name, &log)
                }
                emit
            }
            Err(e) => {
                program.failed = true;
                self.errors += 1;
                self.record(&n.name, &e);
                false
            }
        }
    }
}
impl Run {
    /// Replace one program without resetting the running level. Failures keep the previous AST.
    pub fn reload_script(&mut self, id: usize, source: &str) -> Result<()> {
        self.scripts.reload(id, source)?;
        self.scene.actors[id].script = source.into();
        self.original.actors[id].script = source.into();
        Ok(())
    }
}
