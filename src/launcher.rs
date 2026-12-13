//! Project selection happens before editor assets or a playable scene are loaded.
use super::*;
use e::{Color32 as C, RichText as R};
use std::path::Path;
const ACCENT: C = theme::BLUE;
const MUTED: C = theme::MUTED;
const DARK: C = theme::BACKGROUND;
#[derive(Default, Clone, Copy, PartialEq, Debug)]
enum Kind {
    #[default]
    Empty,
    FirstLight,
    Gallery,
    Relay,
    Gate,
    Delay,
    Platform,
}
const TEMPLATES: [(Kind, &str, &str); 6] = [
    (
        Kind::Platform,
        "Платформер",
        "Прыжки, гравитация и камера сбоку",
    ),
    (Kind::Delay, "Таймер", "Скрипт на Rhai и дверь с задержкой"),
    (Kind::Gate, "Шлюз", "Сигнал от плиты и анимация двери"),
    (
        Kind::FirstLight,
        "First Light",
        "Лабиринт, три предмета и портал",
    ),
    (Kind::Gallery, "Витрина", "Свет, материалы и вращение"),
    (
        Kind::Relay,
        "Эстафета",
        "Две сцены с видом сверху и переходом",
    ),
];
impl Kind {
    fn build(self, name: &str) -> Project {
        if self == Kind::Platform {
            return platform::example(name);
        }
        if self == Kind::Delay {
            return scripts::example(name);
        }
        if self == Kind::Gate {
            return gate_example(name);
        }
        let mut p = Project::template(name, self == Self::FirstLight);
        if self == Self::FirstLight {
            return p;
        }
        let s = &mut p.scenes[0];
        s.name = "Scene".into();
        if self == Self::Gallery {
            s.name = "Gallery".into();
            s.distance = 10.;
            for (i, shape) in [Shape::Box, Shape::Sphere, Shape::Cylinder, Shape::Light]
                .into_iter()
                .enumerate()
            {
                let mut a = Actor::new(shape);
                a.pos = Vec3::new(i as f32 * 2. - 2., 0.65, 0.);
                a.tint = [
                    [84, 193, 166],
                    [234, 170, 90],
                    [115, 150, 230],
                    [255, 243, 210],
                ][i];
                a.metallic = i as f32 * 0.25;
                a.roughness = 0.25;
                a.spin = 32.;
                if shape == Shape::Light {
                    a.pos = Vec3::new(0., 3., 1.);
                }
                s.actors.push(a)
            }
        } else if self == Self::Relay {
            s.name = "Departure".into();
            s.flat = true;
            s.distance = 13.;
            for (role, x, z, tint) in [
                (Role::Player, -5., 0., [76, 225, 182]),
                (Role::Pickup, 0., -2., [255, 178, 66]),
                (Role::Exit, 5., 0., [151, 122, 254]),
            ] {
                let mut a = Actor::new(if role == Role::Player {
                    Shape::Sphere
                } else {
                    Shape::Box
                });
                a.role = role;
                a.name = format!("{role:?}");
                a.pos = Vec3::new(x, 0.5, z);
                a.tint = tint;
                s.actors.push(a);
            }
            let mut next = s.clone();
            renew(&mut next.actors, false);
            next.name = "Arrival".into();
            next.background = [45, 31, 59];
            for a in &mut next.actors {
                a.pos.x *= -1.;
                a.pos.z *= -1.;
            }
            p.scenes.push(next);
        }
        p
    }
}
#[derive(Resource)]
struct Hub {
    base: String,
    name: String,
    path: String,
    mode: usize,
    kind: Kind,
    info: String,
    projects: Vec<PathBuf>,
    browser: Option<(PathBuf, Vec<PathBuf>)>,
}
impl Hub {
    fn new(base: PathBuf) -> Self {
        let mut h = Self {
            base: base.to_string_lossy().into(),
            name: String::new(),
            path: String::new(),
            mode: 0,
            kind: Kind::Empty,
            info: String::new(),
            projects: vec![],
            browser: None,
        };
        h.scan();
        h
    }
    fn browse(&mut self, mut path: PathBuf) {
        while !path.is_dir() {
            if !path.pop() {
                path = PathBuf::from(".");
                break;
            }
        }
        if let Ok(p) = path.canonicalize() {
            path = p;
        }
        match std::fs::read_dir(&path) {
            Ok(entries) => {
                let mut dirs: Vec<_> = entries
                    .flatten()
                    .filter(|e| {
                        !e.file_name().to_string_lossy().starts_with('.') && e.path().is_dir()
                    })
                    .map(|e| e.path())
                    .collect();
                dirs.sort();
                self.browser = Some((path, dirs));
            }
            Err(msg) => self.info = msg.to_string(),
        }
    }
    fn scan(&mut self) {
        self.projects.clear();
        if self.base.trim().is_empty() {
            return;
        }
        self.projects = std::fs::read_dir(self.base.trim())
            .into_iter()
            .flatten()
            .flatten()
            .map(|f| f.path())
            .filter(|p| p.join("project.json").is_file())
            .collect();
        self.projects.sort();
    }
    fn create(&self) -> rill::Result<PathBuf> {
        let name = self.name.trim();
        if name.is_empty()
            || name.len() > 160
            || !name
                .chars()
                .all(|c| c.is_alphanumeric() || " _-".contains(c))
        {
            return Err(tr("Введите имя из букв, цифр, пробелов, дефисов или _").into());
        }
        if self.base.trim().is_empty() {
            return Err(tr("Выберите папку для проектов").into());
        }
        let dir = Path::new(self.base.trim()).join(name);
        let p = self.kind.build(name);
        p.validate()?;
        std::fs::create_dir_all(self.base.trim()).map_err(err)?;
        if dir.is_dir() {
            if std::fs::read_dir(&dir).map_err(err)?.next().is_some() {
                return Err(
                    tr("Папка уже занята. Откройте проект или выберите другое имя.").into(),
                );
            }
        } else {
            std::fs::create_dir(&dir).map_err(err)?;
        }
        p.save(&dir)?;
        Ok(dir)
    }
    fn open(&self) -> rill::Result<PathBuf> {
        if self.path.trim().is_empty() {
            return Err(tr("Укажите папку проекта или project.json").into());
        }
        let mut dir = PathBuf::from(self.path.trim());
        if dir.is_file() && dir.ends_with("project.json") {
            dir.pop();
        }
        Project::load(&dir)?;
        Ok(dir)
    }
}
pub fn spawn(path: Option<&Path>) -> rill::Result<()> {
    let mut cmd = std::process::Command::new(std::env::current_exe().map_err(err)?);
    if let Some(dir) = path {
        cmd.arg("--edit").arg(dir);
    }
    cmd.spawn().map_err(err)?;
    Ok(())
}
pub fn run() -> rill::Result<()> {
    let base = std::env::current_dir().map_err(err)?.join("Projects");
    App::new()
        .add_plugins((
            DefaultPlugins.set(WindowPlugin {
                primary_window: Some(Window {
                    title: "Bevy Editor · Project Manager · Unofficial Rill edition".into(),
                    resolution: (1080, 680).into(),
                    ..default()
                }),
                ..default()
            }),
            EguiPlugin::default(),
        ))
        .insert_resource(Hub::new(base))
        .insert_resource(ClearColor(Color::srgb(0.06, 0.07, 0.09)))
        .add_systems(Startup, |mut commands: Commands| {
            commands.spawn(Camera3d::default());
        })
        .add_systems(EguiPrimaryContextPass, show)
        .run();
    Ok(())
}
fn show(
    mut contexts: EguiContexts,
    mut h: ResMut<Hub>,
    mut exit: MessageWriter<AppExit>,
    mut drop: MessageReader<FileDragAndDrop>,
) -> bevy::prelude::Result {
    for ev in drop.read() {
        if let FileDragAndDrop::DroppedFile { path_buf, .. } = ev {
            h.mode = 1;
            h.path = path_buf.to_string_lossy().into();
        }
    }
    if let Some(result) = draw(contexts.ctx_mut()?, &mut h) {
        match result.and_then(|path| spawn(Some(&path))) {
            Ok(()) => {
                exit.write(AppExit::Success);
            }
            Err(msg) => h.info = msg,
        }
    }
    Ok(())
}
fn draw(ctx: &e::Context, h: &mut Hub) -> Option<rill::Result<PathBuf>> {
    locale::ensure_fonts(ctx);
    let mut root = e::Ui::new(
        ctx.clone(),
        "start".into(),
        e::UiBuilder::new()
            .layer_id(e::LayerId::background())
            .max_rect(ctx.content_rect()),
    );
    let mut action = None;
    if let Some((dir, entries)) = &h.browser {
        let mut next = None;
        let mut close = false;
        e::Window::new(tr("Выбор папки"))
            .anchor(e::Align2::CENTER_CENTER, [0., 0.])
            .collapsible(false)
            .resizable(true)
            .show(ctx, |u| {
                u.set_min_width(360.);
                u.label(dir.display().to_string());
                if let Some(parent) = dir.parent()
                    && u.button(tr("На уровень выше")).clicked()
                {
                    next = Some(parent.to_owned());
                }
                u.separator();
                e::ScrollArea::vertical().max_height(280.).show(u, |u| {
                    for p in entries {
                        let name = p.file_name().unwrap_or_default().to_string_lossy();
                        if u.button(name.as_ref()).clicked() {
                            next = Some(p.clone());
                        }
                    }
                });
                u.separator();
                u.horizontal(|u| {
                    if u.button(tr("Выбрать папку")).clicked() {
                        if h.mode == 0 {
                            h.base = dir.display().to_string()
                        } else {
                            h.path = dir.display().to_string()
                        }
                        close = true;
                    }
                    if u.button(tr("Отмена")).clicked() {
                        close = true;
                    }
                });
            });
        if let Some(p) = next {
            h.browse(p)
        }
        if close || ctx.input(|i| i.key_pressed(e::Key::Escape)) {
            h.browser = None;
        }
        return None;
    }
    let w = root.available_width();
    root.style_mut().visuals = theme::visuals();
    root.spacing_mut().item_spacing = e::vec2(8., 12.);
    root.painter()
        .rect_filled(ctx.content_rect(), 0., theme::PANEL);
    let frame = |col| e::Frame::new().fill(col).inner_margin(26);
    e::Panel::left("nav")
        .default_size((w * 0.23).clamp(170., 250.))
        .resizable(false)
        .frame(frame(DARK))
        .show(&mut root, |u| {
            u.add_space(12.);
            u.horizontal(|u| {
                u.add(ui::logo(u).fit_to_exact_size(e::vec2(36., 36.)));
                u.label(R::new("Bevy Editor").strong().size(22.).color(theme::TEXT));
            });
            u.horizontal(|u| {
                u.add(ui::bevy_logo(u).fit_to_exact_size(e::vec2(24., 24.)));
                u.label(R::new("Powered by Bevy").color(MUTED));
            });
            u.label(
                R::new(concat!(
                    env!("CARGO_PKG_VERSION"),
                    " · Unofficial Rill edition"
                ))
                .monospace()
                .color(MUTED),
            );
            u.add_space(12.);
            crate::locale::selector(u);
            u.add_space(20.);
            for (i, label) in [tr("Создать"), tr("Открыть"), tr("Шаблоны")]
                .iter()
                .enumerate()
            {
                if u.add_sized(
                    [u.available_width(), 40.],
                    e::Button::image_and_text(ui::launch_icon(u, i), R::new(*label).size(16.))
                        .selected(h.mode == i),
                )
                .clicked()
                {
                    h.mode = i;
                    h.info.clear();
                    h.kind = Kind::Empty;
                    h.scan();
                }
            }
        });
    frame(C::TRANSPARENT).show(&mut root, |u| {
        e::ScrollArea::vertical().show(u, |u| {
            u.set_max_width(660.);
            u.add_space(12.);
            u.label(
                R::new([tr("Новый проект"), tr("Открыть проект"), tr("Шаблоны")][h.mode])
                    .size(30.)
                    .strong()
                    .color(C::WHITE),
            );
            if h.mode == 2 {
                u.colored_label(MUTED, tr("Выберите основу, затем задайте имя и папку."));
                for (kind, name, desc) in TEMPLATES {
                    if u.add_sized(
                        [u.available_width(), 65.],
                        e::Button::new(
                            R::new(format!("{}    /    {}", tr(name), tr(desc))).size(15.),
                        ),
                    )
                    .clicked()
                    {
                        h.kind = kind;
                        h.mode = 0;
                        h.info.clear();
                    }
                }
            } else {
                let creating = h.mode == 0;
                let input = |u: &mut e::Ui, value: &mut String, prompt: &str| {
                    u.add_sized(
                        [u.available_width(), 38.],
                        e::TextEdit::singleline(value)
                            .hint_text(prompt)
                            .font(e::FontId::proportional(16.))
                            .margin(e::vec2(10., 9.)),
                    )
                };
                if creating {
                    let selected = TEMPLATES
                        .iter()
                        .find(|t| t.0 == h.kind)
                        .map_or(tr("Пустая сцена"), |t| tr(t.1));
                    u.horizontal(|u| {
                        u.colored_label(ACCENT, selected);
                        if h.kind != Kind::Empty && u.button(tr("Начать с нуля")).clicked()
                        {
                            h.kind = Kind::Empty;
                        }
                    });
                    u.add_space(12.);
                    u.label(tr("Название"));
                    input(u, &mut h.name, tr("Название вашей игры"));
                    u.horizontal(|u| {
                        u.label(tr("Родительская папка"));
                        if u.button(tr("Обзор…")).clicked() {
                            h.browse(PathBuf::from(h.base.trim()));
                        }
                    });
                    input(u, &mut h.base, tr("Путь к папке"));
                    if h.name.trim().is_empty() {
                        u.colored_label(
                            MUTED,
                            tr("Папка появится после нажатия «Создать проект»."),
                        );
                    } else {
                        u.colored_label(
                            MUTED,
                            Path::new(h.base.trim())
                                .join(h.name.trim())
                                .display()
                                .to_string(),
                        );
                    }
                } else {
                    u.colored_label(
                        MUTED,
                        tr("Перетащите project.json в это окно или укажите путь."),
                    );
                    input(u, &mut h.path, tr("Папка проекта или project.json"));
                    if u.button(tr("Обзор…")).clicked() {
                        h.browse(PathBuf::from(if h.path.is_empty() {
                            &h.base
                        } else {
                            &h.path
                        }));
                    }
                }
                u.add_space(8.);
                let label = if creating {
                    tr("Создать проект")
                } else {
                    tr("Открыть проект")
                };
                if u.add_sized(
                    [194., 42.],
                    e::Button::new(R::new(label).strong().color(theme::TEXT).size(16.))
                        .fill(ACCENT),
                )
                .clicked()
                {
                    action = Some(if creating { h.create() } else { h.open() })
                }
                if !h.info.is_empty() {
                    u.colored_label(C::from_rgb(255, 163, 122), tr(&h.info));
                }
                if !creating {
                    u.separator();
                    u.label(tr("Проекты на диске"));
                    u.horizontal(|u| {
                        if u.text_edit_singleline(&mut h.base).lost_focus()
                            || u.button(tr("Обновить")).clicked()
                        {
                            h.scan()
                        }
                    });
                    for dir in &h.projects {
                        if u.button(dir.display().to_string()).clicked() {
                            h.path = dir.to_string_lossy().into();
                            action = Some(h.open());
                        }
                    }
                }
            }
        });
    });
    action
}
#[test]
fn start_does_not_create_anything() {
    let dir = std::env::temp_dir().join(format!(
        "rill-hub-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let mut h = Hub::new(PathBuf::from("Projects"));
    crate::preview_test::capture("Launcher", |ctx| {
        draw(ctx, &mut h);
    });
    h.base = dir.display().to_string();
    assert!(!dir.exists());
    for bad in ["", "..", "/tmp/demo", "nested/name"] {
        h.name = bad.into();
        assert!(h.create().is_err());
    }
    h.name = "Моя игра".into();
    let path = h.create().unwrap();
    let p = Project::load(&path).unwrap();
    assert!(p.scenes[0].actors.is_empty());
    assert!(h.create().is_err());
    h.path = path.join("project.json").display().to_string();
    assert_eq!(h.open().unwrap(), path);
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
fn opt_in_templates() {
    for (kind, ..) in TEMPLATES {
        let p = kind.build("Example");
        p.validate().unwrap();
        assert!(!p.scenes[0].actors.is_empty())
    }
}
