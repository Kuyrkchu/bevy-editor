use super::*;
use e::{Color32 as C, RichText};
use rill::Button as Bind;
#[derive(Clone, Copy, PartialEq, Default)]
pub enum Mode {
    Select,
    #[default]
    Move,
    Rotate,
    Scale,
}
impl Mode {
    pub fn drag(self, node: &mut Actor, initial: &Actor, pixels: f32, snap: bool) {
        match self {
            Mode::Rotate => {
                let angle = initial.yaw + pixels * 0.6;
                let angle = if snap {
                    (angle / 15.).round() * 15.
                } else {
                    angle
                };
                node.yaw = (angle + 180.).rem_euclid(360.) - 180.;
            }
            Mode::Scale => {
                let factor = (pixels * 0.008).exp().clamp(0.01, 100.);
                node.size = (initial.size * factor).clamp(Vec3::splat(0.01), Vec3::splat(999.));
            }
            _ => {}
        }
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum Workspace {
    #[default]
    Scene,
    Modeling,
    Animation,
    Scripting,
    Debug,
}

#[derive(Default)]
pub struct Workbench {
    pub workspace: Workspace,
    pub hide_tree: bool,
    pub hide_inspector: bool,
    pub swap_docks: bool,
    pub files_pane: bool,
    pub brush: bool,
    pub mode: Mode,
    pub focus_mode: bool,
    pub compact_panel: usize,
    pub hide_bottom: bool,
    pub stroke: Option<Vec3>,
    pub arcs: bool,
    pub add: Option<ui::picker::Picker>,
    pub code: bool,
    pub debug: crate::script_ui::Panel,
    pub file_filter: String,
    pub collapsed: std::collections::HashSet<uuid::Uuid>,
    pub tab: usize,
    pub time: f32,
    pub scrub: bool,
    pub animate: bool,
    pub import: String,
    pub report: Vec<String>,
    pub forma: crate::forma_ui::Panel,
}
impl Editor {
    pub fn preview(&self) -> Option<Scene> {
        if self.run.is_some() || self.work.tab != 2 || !self.work.scrub {
            return None;
        }
        let mut s = self.p.scenes[self.index].clone();
        for n in &mut s.actors {
            if let Some(k) = n.sample(self.work.time) {
                n.apply_frame(&k);
            }
        }
        Some(s)
    }
}
pub fn movement(bindings: &[Bind; 4], keys: &ButtonInput<KeyCode>) -> Vec3 {
    let [up, left, down, right] = bindings.map(|b| {
        keys.pressed(match b {
            Bind::W => KeyCode::KeyW,
            Bind::A => KeyCode::KeyA,
            Bind::S => KeyCode::KeyS,
            Bind::D => KeyCode::KeyD,
            Bind::Up => KeyCode::ArrowUp,
            Bind::Left => KeyCode::ArrowLeft,
            Bind::Down => KeyCode::ArrowDown,
            Bind::Right => KeyCode::ArrowRight,
            Bind::I => KeyCode::KeyI,
            Bind::J => KeyCode::KeyJ,
            Bind::K => KeyCode::KeyK,
            Bind::L => KeyCode::KeyL,
        }) as i32 as f32
    });
    Vec3::new(right - left, 0., down - up)
}
impl Workbench {
    pub fn select_workspace(&mut self, workspace: Workspace) {
        self.workspace = workspace;
        self.focus_mode = false;
        self.compact_panel = 0;
        self.hide_tree = false;
        self.hide_inspector = false;
        self.code = workspace == Workspace::Scripting;
        self.animate = false;
        self.scrub = false;
        self.brush = false;
        self.hide_bottom = false;
        self.files_pane = workspace == Workspace::Modeling;
        self.tab = match workspace {
            Workspace::Scene | Workspace::Scripting => 0,
            Workspace::Modeling => 7,
            Workspace::Animation => 2,
            Workspace::Debug => 6,
        };
    }
}

pub fn workspaces(u: &mut e::Ui, ed: &mut Editor) {
    u.horizontal_wrapped(|u| {
        u.weak(tr("Рабочие пространства"));
        for (workspace, label, icon) in [
            (Workspace::Scene, tr("Сцена"), 1),
            (Workspace::Modeling, tr("Моделирование"), 7),
            (Workspace::Animation, tr("Анимация"), 2),
            (Workspace::Scripting, tr("Скрипт"), 3),
            (Workspace::Debug, tr("Отладка"), 6),
        ] {
            if u.add(
                e::Button::image_and_text(ui::tab_icon(u, icon), label)
                    .selected(ed.work.workspace == workspace),
            )
            .clicked()
            {
                ed.work.select_workspace(workspace);
                if workspace == Workspace::Modeling {
                    ed.plan = false;
                }
            }
        }
    });
}

pub fn tools(u: &mut e::Ui, ed: &mut Editor) {
    u.horizontal_wrapped(|u| {
        ui::toggle_dock(u, &mut ed.work.hide_bottom);
        for (i, s) in [
            tr("Модели"),
            tr("Сборки"),
            tr("Анимация"),
            tr("Сигналы"),
            tr("Ввод"),
            tr("Импорт Godot"),
            tr("Проверка"),
            "Forma",
        ]
        .iter()
        .enumerate()
        {
            if u.add(
                e::Button::image_and_text(ui::tab_icon(u, i), *s)
                    .selected(ed.work.tab == i)
                    .frame_when_inactive(ed.work.tab == i && !ed.work.hide_bottom),
            )
            .clicked()
            {
                ed.work.hide_bottom = ed.work.tab == i && !ed.work.hide_bottom;
                ed.work.tab = i;
                ed.work.animate = false;
                ed.work.scrub = false;
            }
        }
    });
    if ed.work.hide_bottom {
        return;
    }
    u.separator();
    match ed.work.tab {
        0 => crate::ui::library(u, ed),
        1 => prefabs(u, ed),
        2 => timeline(u, ed),
        3 => signals(u, ed),
        4 => input(u, ed),
        5 => import(u, ed),
        7 => crate::forma_ui::draw(u, ed),
        _ => diagnose(u, ed),
    }
}
fn prefabs(u: &mut e::Ui, ed: &mut Editor) {
    u.horizontal_wrapped(|u| {
        if u.add_enabled(ed.sel.is_some(), e::Button::new(tr("Сохранить ветку")))
            .clicked()
        {
            match ed.scene().pack(ed.sel.unwrap()) {
                Ok(mut p) => {
                    p.name = format!("{} · {}", p.name, ed.p.prefabs.len() + 1);
                    ed.p.prefabs.push(p);
                }
                Err(m) => ed.info = m,
            }
        }
        u.label(tr(
            "Независимые копии с дочерними узлами и внутренними связями",
        ));
    });
    e::ScrollArea::horizontal().show(u, |u| {
        u.horizontal(|u| {
            let mut remove = None;
            for (i, p) in ed.p.prefabs.iter_mut().enumerate() {
                u.push_id(i, |u| {
                    u.group(|u| {
                        u.set_width(180.);
                        u.text_edit_singleline(&mut p.name);
                        u.horizontal(|u| {
                            if u.button(tr("+ В сцену")).clicked() {
                                match ed.p.scenes[ed.index].instantiate(p, Vec3::X) {
                                    Ok(id) => ed.sel = Some(id),
                                    Err(m) => ed.info = m,
                                }
                            }
                            if u.button(tr("Убрать")).clicked() {
                                remove = Some(i)
                            }
                            u.label(p.actors.len().to_string());
                        });
                    });
                });
            }
            if let Some(i) = remove {
                ed.p.prefabs.remove(i);
            }
        });
    });
}
fn timeline(u: &mut e::Ui, ed: &mut Editor) {
    let Some(i) = ed.sel else {
        u.label(tr("Выберите объект и запишите его первую позу."));
        return;
    };
    let n = &mut ed.p.scenes[ed.index].actors[i];
    let w = &mut ed.work;
    let end = n.keys.last().map_or(5., |k| k.time.max(5.));
    if w.animate {
        let last = n.keys.last().map_or(end, |k| k.time.max(0.1));
        w.time += u.input(|i| i.stable_dt);
        if w.time >= last {
            if n.looping {
                w.time %= last
            } else {
                w.animate = false;
                w.time = last
            }
        }
        u.ctx().request_repaint();
    }
    u.horizontal_wrapped(|u| {
        u.strong(&n.name);
        if u.button(if w.animate {
            tr("Пауза")
        } else {
            tr("Смотреть")
        })
        .clicked()
        {
            w.animate = !w.animate;
            w.scrub = true;
        }
        if u.button(tr("К правке")).clicked() {
            w.animate = false;
            w.scrub = false;
        }
        u.checkbox(&mut n.looping, tr("Цикл"));
        u.checkbox(&mut n.playing, tr("Автостарт"));
        if u.add(
            e::DragValue::new(&mut w.time)
                .range(0.0..=600.)
                .speed(0.02)
                .suffix(" с"),
        )
        .changed()
        {
            w.animate = false;
        }
        if u.add_enabled(!w.scrub, e::Button::new(tr("Записать позу")))
            .clicked()
        {
            n.key(w.time);
        }
        if u.button(tr("Удалить ключ")).clicked() {
            n.keys.retain(|k| (k.time - w.time).abs() > 0.001);
        }
    });
    let (r, response) = u.allocate_exact_size(
        e::vec2(u.available_width(), 45.),
        e::Sense::click_and_drag(),
    );
    let painter = u.painter_at(r);
    painter.rect_filled(r, 3., C::from_rgb(35, 40, 49));
    let range = end.max(w.time.ceil());
    let x = |t: f32| r.left() + 10. + (r.width() - 20.) * t / range;
    for j in 0..=10 {
        let t = j as f32 * range / 10.;
        painter.line_segment(
            [e::pos2(x(t), r.top()), e::pos2(x(t), r.bottom())],
            (1., C::from_gray(68)),
        );
        painter.text(
            e::pos2(x(t), r.top() + 3.),
            e::Align2::CENTER_TOP,
            format!("{t:.1}"),
            e::FontId::monospace(11.),
            C::LIGHT_GRAY,
        );
    }
    for k in &n.keys {
        let p = e::pos2(x(k.time), r.bottom() - 13.);
        let d = 6.;
        painter.add(e::Shape::convex_polygon(
            vec![
                p + e::vec2(-d, 0.),
                p + e::vec2(0., -d),
                p + e::vec2(d, 0.),
                p + e::vec2(0., d),
            ],
            C::GOLD,
            e::Stroke::NONE,
        ));
    }
    painter.vline(x(w.time), r.y_range(), (2., C::LIGHT_GREEN));
    if let Some(m) = response.interact_pointer_pos() {
        w.time =
            (((m.x - r.left() - 10.) / (r.width() - 20.).max(1.)).clamp(0., 1.) * range * 100.)
                .round()
                / 100.;
        if let Some(k) = n.keys.iter().find(|k| (x(k.time) - m.x).abs() < 6.) {
            w.time = k.time;
        }
        w.scrub = true;
        w.animate = false;
    }
    if w.scrub {
        u.horizontal(|u| {
            u.label(tr("Просмотр без изменения сцены"));
            if u.button(tr("Применить позу")).clicked() {
                if let Some(k) = n.sample(w.time) {
                    n.apply_frame(&k)
                }
                w.animate = false;
                w.scrub = false;
            }
        });
    } else {
        u.label(tr("Укажите секунду, измените трансформацию и запишите позу. Нажмите на шкалу для просмотра."));
    }
}
fn signals(u: &mut e::Ui, ed: &mut Editor) {
    let Some(i) = ed.sel else {
        u.label(tr("Выберите объект, в зону которого войдёт игрок."));
        return;
    };
    let s = &mut ed.p.scenes[ed.index];
    u.horizontal_wrapped(|u| {
        u.strong(&s.actors[i].name);
        u.label(tr("Когда игрок входит в габариты объекта"));
        u.menu_button(tr("+ Получатель"), |u| {
            e::ScrollArea::vertical().max_height(240.).show(u, |u| {
                for j in 0..s.actors.len() {
                    if i != j
                        && u.button(format!("{}   {}", j + 1, s.actors[j].name))
                            .clicked()
                    {
                        let _ = s.connect(i, j, Effect::Hide);
                        u.close();
                    }
                }
            });
        });
    });
    let list: Vec<_> = s.actors.iter().map(|n| (n.id, n.name.clone())).collect();
    e::ScrollArea::vertical().max_height(108.).show(u, |u| {
        let mut remove = None;
        for (k, c) in s.actors[i].links.iter_mut().enumerate() {
            u.horizontal(|u| {
                if let Some((j, (_, name))) = list.iter().enumerate().find(|(_, a)| a.0 == c.target)
                {
                    u.label(format!("{}   {}", j + 1, name));
                }
                for (ef, t) in [
                    (Effect::Hide, tr("Скрыть")),
                    (Effect::Show, tr("Показать")),
                    (Effect::Toggle, tr("Переключить")),
                    (Effect::Start, tr("Запустить движение")),
                    (Effect::Stop, tr("Остановить")),
                ] {
                    u.selectable_value(&mut c.effect, ef, t);
                }
                if u.button(tr("Отвязать")).clicked() {
                    remove = Some(k);
                }
            });
        }
        if let Some(k) = remove {
            s.actors[i].links.remove(k);
        }
    });
}
fn input(u: &mut e::Ui, ed: &mut Editor) {
    u.label(tr(
        "Назначения клавиш проекта. Занятые клавиши меняются местами.",
    ));
    u.horizontal_wrapped(|u| {
        for (i, label) in [tr("Вперёд"), tr("Влево"), tr("Назад"), tr("Вправо")]
            .iter()
            .enumerate()
        {
            u.label(*label);
            let mut key = ed.p.bindings[i];
            e::ComboBox::from_id_salt(("bind", i))
                .width(75.)
                .selected_text(format!("{key:?}"))
                .show_ui(u, |u| {
                    for b in BUTTONS {
                        u.selectable_value(&mut key, b, format!("{b:?}"));
                    }
                });
            if key != ed.p.bindings[i] {
                if let Some(j) = ed.p.bindings.iter().position(|v| *v == key) {
                    ed.p.bindings.swap(i, j)
                } else {
                    ed.p.bindings[i] = key
                }
            }
        }
        if u.button(tr("Сбросить")).clicked() {
            ed.p.bindings = defaults()
        }
    });
}
fn import(u: &mut e::Ui, ed: &mut Editor) {
    u.label(
        tr("Перетащите сцену .tscn или материал .tres или укажите её путь. Оригинал останется без изменений."),
    );
    u.horizontal(|u| {
        u.add(e::TextEdit::singleline(&mut ed.work.import).desired_width(460.));
        if u.button(tr("Импортировать в новую сцену")).clicked() {
            match rill::godot::read(std::path::Path::new(ed.work.import.trim())) {
                Ok((s, report)) => {
                    ed.index = ed.p.scenes.len();
                    ed.p.scenes.push(s);
                    ed.sel = None;
                    ed.work.report = report;
                    ed.target = Vec3::ZERO;
                    ed.zoom = 1.;
                }
                Err(m) => ed.work.report = vec![m],
            }
        }
    });
    e::ScrollArea::vertical().max_height(110.).show(u, |u| {
        for m in &ed.work.report {
            u.label(m);
        }
    });
}
fn diagnose(u: &mut e::Ui, ed: &mut Editor) {
    if u.button(tr("Проверить все сцены и файлы")).clicked() {
        ed.work.report = ed.p.diagnostics(&ed.dir);
    }
    e::ScrollArea::vertical().max_height(120.).show(u, |u| {
        for msg in &ed.work.report {
            u.label(RichText::new(msg).monospace());
        }
    });
}
