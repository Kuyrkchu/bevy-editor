use super::*;
use std::collections::{HashMap, HashSet};
use uuid::Uuid;
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Effect {
    Hide,
    Show,
    Toggle,
    Start,
    Stop,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Connection {
    pub target: Uuid,
    pub effect: Effect,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Keyframe {
    pub time: f32,
    pub pos: Vec3,
    pub yaw: f32,
    pub size: Vec3,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Button {
    W,
    A,
    S,
    D,
    Up,
    Left,
    Down,
    Right,
    I,
    J,
    K,
    L,
}
pub const BUTTONS: [Button; 12] = [
    Button::W,
    Button::A,
    Button::S,
    Button::D,
    Button::Up,
    Button::Left,
    Button::Down,
    Button::Right,
    Button::I,
    Button::J,
    Button::K,
    Button::L,
];
pub fn defaults() -> [Button; 4] {
    [Button::W, Button::A, Button::S, Button::D]
}
pub fn enabled() -> bool {
    true
}
impl Node {
    pub fn key(&mut self, time: f32) {
        let frame = Keyframe {
            time,
            pos: self.pos,
            yaw: self.yaw,
            size: self.size,
        };
        self.keys.retain(|k| (k.time - time).abs() > 0.0001);
        self.keys.push(frame);
        self.keys.sort_by(|a, b| a.time.total_cmp(&b.time));
    }
    pub fn sample(&self, time: f32) -> Option<Keyframe> {
        let i = self.keys.partition_point(|k| k.time < time);
        let from = self.keys.get(i.saturating_sub(1))?;
        let to = self.keys.get(i).unwrap_or(from);
        let t = if to.time > from.time {
            ((time - from.time) / (to.time - from.time)).clamp(0., 1.)
        } else {
            0.
        };
        Some(Keyframe {
            time,
            pos: from.pos.lerp(to.pos, t),
            size: from.size.lerp(to.size, t),
            yaw: from.yaw + (to.yaw - from.yaw) * t,
        })
    }
    pub fn apply_frame(&mut self, k: &Keyframe) {
        self.pos = k.pos;
        self.size = k.size;
        self.yaw = k.yaw;
    }
    pub fn play_at(&mut self, source: &Node, time: f32) {
        if !self.playing {
            return;
        }
        if let Some(last) = source.keys.last() {
            let t = if last.time > 0. && source.looping {
                time.rem_euclid(last.time)
            } else {
                time
            };
            if let Some(k) = source.sample(t) {
                self.yaw = k.yaw;
                self.size = k.size;
                if self.role != Role::Player {
                    self.pos = k.pos;
                }
            }
        } else {
            self.yaw = source.yaw + time * self.spin;
            if self.role != Role::Player {
                self.pos =
                    source.pos + self.travel * (std::f32::consts::TAU * time / self.period).sin();
            }
        }
    }
    pub fn validate_track(&self) -> bool {
        self.keys.iter().all(|k| {
            k.time.is_finite()
                && k.time >= 0.
                && k.pos.is_finite()
                && k.yaw.is_finite()
                && k.size.is_finite()
                && k.size.min_element() > 0.
        }) && self.keys.windows(2).all(|w| w[0].time < w[1].time)
    }
}
pub fn renew(nodes: &mut [Node], external: bool) {
    let ids: HashMap<_, _> = nodes.iter().map(|n| (n.id, Uuid::new_v4())).collect();
    for n in nodes {
        n.id = ids[&n.id];
        n.links.retain_mut(|link| {
            if let Some(id) = ids.get(&link.target) {
                link.target = *id;
                true
            } else {
                external
            }
        });
    }
}
impl Scene {
    pub fn validate_links(&self) -> Result<()> {
        let ids: HashSet<_> = self.actors.iter().map(|n| n.id).collect();
        if ids.len() != self.actors.len() || ids.contains(&Uuid::nil()) {
            return Err("Повторяющийся или пустой UUID".into());
        }
        for a in &self.actors {
            if !a.validate_track() {
                return Err(format!("Некорректные ключи у {}", a.name));
            }
            if a.links.iter().any(|l| !ids.contains(&l.target)) {
                return Err(format!("Потерян получатель у {}", a.name));
            }
        }
        Ok(())
    }
    pub fn connect(&mut self, from: usize, to: usize, effect: Effect) -> Result<()> {
        let target = self.actors.get(to).ok_or("Unknown target")?.id;
        let n = self.actors.get_mut(from).ok_or("Unknown sender")?;
        let c = Connection { target, effect };
        if !n.links.contains(&c) {
            n.links.push(c)
        }
        Ok(())
    }
    pub fn pack(&self, i: usize) -> Result<Scene> {
        if i >= self.actors.len() {
            return Err("Unknown root".into());
        }
        self.validate_links()?;
        let mut s = Scene::blank(&self.actors[i].name);
        let mut queue = vec![(i, None)];
        let mut k = 0;
        while k < queue.len() {
            let (id, parent) = queue[k];
            let mut a = self.actors[id].clone();
            a.parent = parent;
            if k == 0 {
                a.pos = self.world(i);
                let shift = a.pos - self.actors[i].pos;
                for f in &mut a.keys {
                    f.pos += shift;
                }
            }
            s.actors.push(a);
            for (j, child) in self.actors.iter().enumerate() {
                if child.parent == Some(id) {
                    queue.push((j, Some(k)));
                }
            }
            if queue.len() > self.actors.len() {
                return Err("Hierarchy cycle".into());
            }
            k += 1
        }
        renew(&mut s.actors, false);
        Ok(s)
    }
    pub fn instantiate(&mut self, packed: &Scene, offset: Vec3) -> Result<usize> {
        let base = self.actors.len();
        if packed.actors.is_empty()
            || base + packed.actors.len() > MAX_SCENE_ACTORS
            || !offset.is_finite()
        {
            return Err("Невозможно создать экземпляр".into());
        }
        packed.validate_links()?;
        let mut nodes = packed.actors.clone();
        for (i, n) in nodes.iter_mut().enumerate() {
            if let Some(p) = n.parent {
                if p >= i {
                    return Err("Invalid prefab order".into());
                }
                n.parent = Some(p + base)
            } else {
                n.pos += offset;
                for k in &mut n.keys {
                    k.pos += offset;
                }
            }
        }
        renew(&mut nodes, false);
        self.actors.extend(nodes);
        Ok(base)
    }
}
impl Run {
    fn emit(&mut self, sender: usize) {
        for c in self.scene.actors[sender].links.clone() {
            if let Some(i) = self.scene.actors.iter().position(|a| a.id == c.target) {
                let dest = &mut self.scene.actors[i];
                match c.effect {
                    Effect::Hide => dest.visible = false,
                    Effect::Show => dest.visible = true,
                    Effect::Toggle => dest.visible = !dest.visible,
                    Effect::Start => {
                        dest.playing = true;
                        self.clocks[i] = 0.;
                    }
                    Effect::Stop => dest.playing = false,
                }
                self.events += 1;
            }
        }
    }
    pub(super) fn contacts(&mut self, held: bool) {
        self.scripts.begin();
        let mut current = HashSet::new();
        for i in 0..self.scene.actors.len() {
            let actor = &self.scene.actors[i];
            if !actor.visible || (actor.links.is_empty() && actor.script.trim().is_empty()) {
                continue;
            }
            if self
                .scene
                .actors
                .iter()
                .enumerate()
                .any(|(j, n)| i != j && n.role == Role::Player && n.visible && self.hit(j, i))
            {
                current.insert(i);
            }
        }
        for i in 0..self.scene.actors.len() {
            let inside = current.contains(&i);
            let previous = self.inside.contains(&i);
            let emit = if self.scene.actors[i].script.trim().is_empty() {
                inside && !previous
            } else {
                let input = crate::scripts::Inputs {
                    motion: self.motion[i],
                    inside,
                    previous,
                    score: self.score,
                    pressed: held && !self.scripts.held,
                    frame: self.scripts.frame,
                    held,
                };
                self.scripts.step(i, &mut self.scene.actors[i], input)
            };
            if emit {
                self.emit(i)
            }
        }
        self.inside = current;
        self.scripts.held = held;
    }
}
impl Project {
    pub fn diagnostics(&self, dir: &std::path::Path) -> Vec<String> {
        let mut d = vec![];
        if let Err(m) = self.check_scripts() {
            d.push(m)
        }
        if let Err(m) = self.validate() {
            d.push(m);
            return d;
        }
        for s in self.scenes.iter().chain(&self.prefabs) {
            if !s.actors.iter().any(|a| a.role == Role::Player && a.visible) {
                d.push(format!("{} — нет активного игрока", s.name))
            }
            if let Some(cfg) = s.platform {
                for (i, n) in s
                    .actors
                    .iter()
                    .enumerate()
                    .filter(|(_, a)| a.visible && a.role == Role::Player)
                {
                    let pos = s.world(i);
                    if pos.y < cfg.fall_limit {
                        d.push(format!(
                            "{} / {} — старт ниже порога сброса",
                            s.name, n.name
                        ));
                    }
                    if let Some(b) = s.actors.iter().enumerate().find(|(j, b)| {
                        let gap = (s.world(*j) - pos).abs() - (n.size + b.size) * 0.5;
                        b.role == Role::Solid
                            && b.visible
                            && b.mask & n.layer != 0
                            && n.mask & b.layer != 0
                            && gap.x < -0.00001
                            && gap.y < -0.00001
                    }) {
                        d.push(format!(
                            "{} / {} — старт внутри объекта {}",
                            s.name, n.name, b.1.name
                        ));
                    }
                }
            }
            for f in s
                .actors
                .iter()
                .map(|a| &a.file)
                .chain([&s.music])
                .filter(|f| !f.is_empty())
            {
                if !asset(f)
                    || !dir
                        .join("assets")
                        .join(f)
                        .symlink_metadata()
                        .is_ok_and(|m| m.is_file())
                {
                    d.push(format!("{} — отсутствует {}", s.name, f))
                }
            }
        }
        if d.is_empty() {
            d.push("Проект прошёл проверку".into())
        }
        d
    }
}
