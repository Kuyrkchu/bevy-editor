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
#[derive(Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Library {
    recent: Vec<PathBuf>,
    favorites: Vec<PathBuf>,
    base: Option<PathBuf>,
}
impl Library {
    fn path() -> Option<PathBuf> {
        locale::settings_path().map(|p| p.with_file_name("projects.json"))
    }
    fn load() -> Self {
        Self::path()
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|data| serde_json::from_slice(&data).ok())
            .unwrap_or_default()
    }
    fn save(&self) -> rill::Result<()> {
        let Some(p) = Self::path() else {
            return Err(tr("Не удалось сохранить список проектов").into());
        };
        std::fs::create_dir_all(p.parent().unwrap()).map_err(err)?;
        std::fs::write(p, serde_json::to_vec_pretty(self).map_err(err)?).map_err(err)
    }
    fn remember(&mut self, dir: PathBuf) {
        self.recent.retain(|p| p != &dir);
        self.recent.insert(0, dir);
        self.recent.truncate(100);
    }
}
#[derive(Resource)]
struct Hub {
    base: String,
    name: String,
    path: String,
    mode: usize,
    library: Library,
    search: String,
    favorites_only: bool,
    alphabetical: bool,
    flat: bool,
    kind: Kind,
    info: String,
    projects: Vec<PathBuf>,
    titles: std::collections::BTreeMap<PathBuf, String>,
    browser: Option<(PathBuf, Vec<PathBuf>)>,
}
impl Hub {
    fn new(base: PathBuf) -> Self {
        let mut h = Self {
            base: base.to_string_lossy().into(),
            name: String::new(),
            path: String::new(),
            mode: 3,
            library: Library::default(),
            search: String::new(),
            favorites_only: false,
            alphabetical: false,
            flat: false,
            kind: Kind::Empty,
            info: String::new(),
            projects: vec![],
            titles: default(),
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
        self.titles.clear();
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
        for path in self.library.recent.iter().chain(&self.library.favorites) {
            if path.join("project.json").is_file() && !self.projects.contains(path) {
                self.projects.push(path.clone());
            }
        }
        #[derive(serde::Deserialize)]
        struct Header {
            title: String,
        }
        for path in &self.projects {
            use std::io::Read;
            let file = std::fs::File::open(path.join("project.json"));
            let title = file
                .ok()
                .and_then(|f| {
                    serde_json::from_reader::<_, Header>(std::io::BufReader::new(
                        f.take(1024 * 1024),
                    ))
                    .ok()
                })
                .map(|h| h.title)
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| {
                    path.file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned()
                });
            self.titles.insert(path.clone(), title);
        }
        self.sort();
    }
    fn sort(&mut self) {
        let lib = &self.library;
        self.projects.sort_by_key(|p| {
            (
                !lib.favorites.contains(p),
                if self.alphabetical {
                    0
                } else {
                    lib.recent.iter().position(|v| v == p).unwrap_or(usize::MAX)
                },
                self.titles[p].to_lowercase(),
            )
        });
    }
    fn change(&mut self, mode: usize) {
        self.mode = mode;
        self.info.clear();
        self.kind = Kind::Empty;
        self.flat = false;
        if mode == 3 {
            self.scan();
        }
    }
    fn matches(&self, p: &Path) -> bool {
        (!self.favorites_only || self.library.favorites.iter().any(|f| f == p))
            && (p
                .to_string_lossy()
                .to_lowercase()
                .contains(&self.search.trim().to_lowercase())
                || self.titles[p]
                    .to_lowercase()
                    .contains(&self.search.trim().to_lowercase()))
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
        let mut p = self.kind.build(name);
        if self.kind == Kind::Empty {
            p.scenes[0].flat = self.flat;
        }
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
pub fn window_icon(
    windows: Query<Entity, With<bevy::window::PrimaryWindow>>,
    _main: bevy::ecs::system::NonSendMarker,
) {
    if let Ok(id) = windows.single() {
        bevy::winit::WINIT_WINDOWS.with_borrow(|all| {
            if let Some(window) = all.get_window(id) {
                let pixels = image::load_from_memory(include_bytes!("../icons/Bevy.png"))
                    .unwrap()
                    .to_rgba8();
                let (w, h) = pixels.dimensions();
                if let Ok(icon) = winit::window::Icon::from_rgba(pixels.into_raw(), w, h) {
                    window.set_window_icon(Some(icon));
                }
            }
        });
    }
}
pub fn run() -> rill::Result<()> {
    let base = std::env::current_dir().map_err(err)?.join("Projects");
    let library = Library::load();
    let mut hub = Hub::new(library.base.clone().unwrap_or(base));
    hub.library = library;
    hub.scan();
    App::new()
        .add_plugins((
            DefaultPlugins.set(WindowPlugin {
                primary_window: Some(Window {
                    title: "Bevy Editor · Project Manager · Unofficial edition".into(),
                    resolution: (1080, 680).into(),
                    ..default()
                }),
                ..default()
            }),
            EguiPlugin::default(),
        ))
        .insert_resource(hub)
        .add_systems(Startup, window_icon)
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
        match result.and_then(|path| {
            spawn(Some(&path))?;
            h.library.remember(path.canonicalize().unwrap_or(path));
            h.library.base = Some(PathBuf::from(h.base.trim()));
            if let Err(msg) = h.library.save() {
                eprintln!("{msg}");
            }
            Ok(())
        }) {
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
    ctx.set_visuals(theme::visuals());
    root.painter().rect_filled(ctx.content_rect(), 0., DARK);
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
                        if h.mode != 1 {
                            h.base = dir.display().to_string();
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
            if h.mode == 3 {
                h.scan();
            }
        }
        return None;
    }

    root.spacing_mut().item_spacing = e::vec2(8., 10.);
    e::Panel::top("brand")
        .frame(e::Frame::new().fill(theme::PANEL).inner_margin(14))
        .show(&mut root, |u| {
            u.horizontal_wrapped(|u| {
                u.add(ui::logo(u).fit_to_exact_size(e::Vec2::splat(32.)));
                u.label(R::new("Bevy Editor").size(21.).strong());
                u.weak(env!("CARGO_PKG_VERSION"));
                u.separator();
                for (mode, label) in [(3, "Проекты"), (2, "Шаблоны")] {
                    if u.selectable_label(h.mode == mode, tr(label)).clicked() {
                        h.change(mode);
                    }
                }
                u.with_layout(e::Layout::right_to_left(e::Align::Center), locale::selector);
            });
        });
    e::Panel::bottom("footer")
        .frame(e::Frame::new().fill(theme::PANEL).inner_margin(9))
        .show(&mut root, |u| {
            u.horizontal_wrapped(|u| {
                u.weak("Powered by Bevy · Unofficial edition");
                u.separator();
                u.weak(tr("Перетащите project.json в это окно или укажите путь."));
            });
        });
    if ctx.input(|i| i.key_pressed(e::Key::Escape)) {
        h.change(3);
    }
    e::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(&mut root, |u| {
            u.add_space(26.);
            let width =
                (u.available_width() - 36.).clamp(270., if h.mode < 2 { 660. } else { 1050. });
            u.horizontal_top(|u| {
                u.add_space(((u.available_width() - width) / 2. - 8.).max(0.));
                u.vertical(|u| {
                    action = content(u, h, width);
                });
            });
        });
    action
}
fn content(u: &mut e::Ui, h: &mut Hub, width: f32) -> Option<rill::Result<PathBuf>> {
    let mut action = None;
    u.set_width(width);
    let primary = |label: &str| {
        e::Button::new(R::new(label.to_owned()).strong().color(C::WHITE))
            .fill(ACCENT)
            .min_size(e::vec2(130., 34.))
    };
    if h.mode == 3 {
        u.horizontal_wrapped(|u| {
            u.label(R::new(tr("Проекты")).size(26.).strong());
            u.weak(h.projects.len().to_string());
            u.with_layout(e::Layout::right_to_left(e::Align::Center), |u| {
                if u.add(primary(tr("Создать проект"))).clicked() {
                    h.change(0);
                }
                if u.add(
                    e::Button::image_and_text(ui::launch_icon(u, 1), tr("Открыть"))
                        .min_size(e::vec2(110., 34.)),
                )
                .clicked()
                {
                    h.change(1);
                }
            });
        });
        u.add_space(6.);
        u.horizontal_wrapped(|u| {
            let w = (width - 356.).max(140.);
            u.add_sized(
                [w, 30.],
                e::TextEdit::singleline(&mut h.search).hint_text(tr("Поиск по названию или пути")),
            );
            u.toggle_value(&mut h.favorites_only, tr("Избранное"));
            e::ComboBox::from_id_salt("order")
                .selected_text(if h.alphabetical {
                    tr("По имени")
                } else {
                    tr("Недавние")
                })
                .show_ui(u, |u| {
                    let recent = u.selectable_value(&mut h.alphabetical, false, tr("Недавние"));
                    let name = u.selectable_value(&mut h.alphabetical, true, tr("По имени"));
                    if recent.changed() || name.changed() {
                        h.sort();
                    }
                });
            if u.button(tr("Обновить")).clicked() {
                h.scan();
            }
        });
        u.horizontal_wrapped(|u| {
            if u.add(e::Button::image_and_text(
                ui::launch_icon(u, 1),
                tr("Выбрать папку"),
            ))
            .clicked()
            {
                h.browse(PathBuf::from(&h.base));
            }
            u.weak(&h.base);
        });
        u.separator();
        let paths: Vec<_> = h
            .projects
            .iter()
            .filter(|p| h.matches(p))
            .cloned()
            .collect();
        if paths.is_empty() {
            e::Frame::new()
                .fill(theme::PANEL)
                .corner_radius(8)
                .inner_margin(24)
                .show(u, |u| {
                    u.vertical_centered(|u| {
                        u.add_space(30.);
                        u.add(ui::logo(u).fit_to_exact_size(e::Vec2::splat(64.)));
                        u.label(
                            R::new(tr(if h.projects.is_empty() {
                                "Начните с нового проекта"
                            } else {
                                "Ничего не найдено"
                            }))
                            .size(22.)
                            .strong(),
                        );
                        if h.projects.is_empty() {
                            u.weak(tr("Создайте пустую сцену или выберите готовый пример."));
                            u.add_space(6.);
                            if u.add(primary(tr("Новый проект"))).clicked() {
                                h.change(0);
                            }
                            if u.link(tr("Шаблоны")).clicked() {
                                h.change(2);
                            }
                        } else if u.button(tr("Сбросить")).clicked() {
                            h.search.clear();
                            h.favorites_only = false;
                        }
                        u.add_space(34.);
                    });
                });
        }
        for path in paths {
            u.push_id(&path, |u| {
                e::Frame::new()
                    .fill(theme::PANEL)
                    .corner_radius(6)
                    .inner_margin(12)
                    .show(u, |u| {
                        u.horizontal(|u| {
                            let pinned = h.library.favorites.contains(&path);
                            if u.add(e::Button::image(ui::favorite_icon(u)).selected(pinned))
                                .on_hover_text(tr("Избранное"))
                                .clicked()
                            {
                                if pinned {
                                    h.library.favorites.retain(|p| p != &path);
                                } else {
                                    h.library.favorites.push(path.clone());
                                }
                                if let Err(msg) = h.library.save() {
                                    h.info = msg;
                                }
                                h.sort();
                            }
                            let title = &h.titles[&path];
                            let row = u.vertical(|u| {
                                u.set_width((width - 205.).max(70.));
                                u.label(R::new(title).size(17.).strong());
                                u.add(
                                    e::Label::new(R::new(path.display().to_string()).color(MUTED))
                                        .truncate(),
                                )
                                .on_hover_text(path.display().to_string());
                            });
                            if u.add_sized([105., 32.], e::Button::new(tr("Открыть")))
                                .clicked()
                                || row.response.interact(e::Sense::click()).double_clicked()
                            {
                                h.path = path.display().to_string();
                                action = Some(h.open());
                            }
                        });
                    });
            });
        }
    } else {
        if u.link(tr("Все проекты")).clicked() {
            h.change(3);
        }
        u.add_space(6.);
        let creating = h.mode == 0;
        u.label(
            R::new(tr(if creating {
                "Новый проект"
            } else if h.mode == 1 {
                "Открыть проект"
            } else {
                "Шаблоны"
            }))
            .strong()
            .size(26.),
        );
        if h.mode == 2 {
            for (kind, name, desc) in TEMPLATES {
                if u.add_sized(
                    [width, 54.],
                    e::Button::image_and_text(
                        ui::launch_icon(u, 2),
                        format!("{}     ·     {}", tr(name), tr(desc)),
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
            e::Frame::new()
                .fill(theme::PANEL)
                .inner_margin(24)
                .corner_radius(8)
                .show(u, |u| {
                    let input = |u: &mut e::Ui, value: &mut String, prompt: &str| {
                        u.add_sized(
                            [u.available_width(), 34.],
                            e::TextEdit::singleline(value)
                                .hint_text(prompt)
                                .margin(e::vec2(9., 8.)),
                        )
                    };
                    if creating {
                        u.strong(tr("Название"));
                        input(u, &mut h.name, tr("Название вашей игры"));
                        u.strong(tr("Родительская папка"));
                    } else {
                        u.strong(tr("Папка проекта или project.json"));
                    }
                    u.horizontal(|u| {
                        let field = if creating { &mut h.base } else { &mut h.path };
                        u.add_sized(
                            [(u.available_width() - 100.).max(100.), 32.],
                            e::TextEdit::singleline(field).hint_text(tr("Путь к папке")),
                        );
                        if u.button(tr("Обзор…")).clicked() {
                            let p = PathBuf::from(field.trim());
                            h.browse(if p.as_os_str().is_empty() {
                                PathBuf::from(&h.base)
                            } else {
                                p
                            });
                        }
                    });
                    if creating {
                        u.weak(
                            Path::new(h.base.trim())
                                .join(h.name.trim())
                                .display()
                                .to_string(),
                        );
                        u.separator();
                        u.strong(tr("Начальная сцена"));
                        u.horizontal_wrapped(|u| {
                            if h.kind == Kind::Empty {
                                u.selectable_value(&mut h.flat, false, tr("Пустая 3D"));
                                u.selectable_value(&mut h.flat, true, tr("Пустая 2D"));
                                if u.link(tr("Шаблоны")).clicked() {
                                    h.change(2);
                                }
                            } else {
                                if let Some((_, name, _)) = TEMPLATES.iter().find(|t| t.0 == h.kind)
                                {
                                    u.label(tr(name));
                                }
                                if u.link(tr("Начать с нуля")).clicked() {
                                    h.kind = Kind::Empty;
                                }
                            }
                        });
                    }
                    u.add_space(10.);
                    u.horizontal(|u| {
                        let valid = if creating {
                            !h.name.trim().is_empty() && !h.base.trim().is_empty()
                        } else {
                            !h.path.trim().is_empty()
                        };
                        if u.add_enabled(
                            valid,
                            primary(tr(if creating {
                                "Создать проект"
                            } else {
                                "Открыть проект"
                            })),
                        )
                        .clicked()
                            || valid && u.input(|i| i.key_pressed(e::Key::Enter))
                        {
                            action = Some(if creating { h.create() } else { h.open() });
                        }
                        if u.button(tr("Отмена")).clicked() {
                            h.change(3);
                        }
                    });
                });
        }
    }
    if !h.info.is_empty() {
        u.colored_label(C::from_rgb(255, 163, 122), tr(&h.info));
    }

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
    h.projects.clear();
    super::preview_test::capture("Launcher", |ctx| {
        draw(ctx, &mut h);
    });
    h.change(0);
    super::preview_test::sized("NewProject", 1080, 680, |ctx| {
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

#[test]
fn projects_are_searchable_pinned_and_sorted() {
    let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    let a = root.join("one");
    let b = root.join("two");
    Project::template("Ясный день", false).save(&a).unwrap();
    Project::template("Aurora", false).save(&b).unwrap();
    let mut hub = Hub::new(root.clone());
    hub.library.remember(b.clone());
    hub.library.remember(a.clone());
    hub.library.remember(a.clone());
    assert_eq!(hub.library.recent.len(), 2);
    hub.sort();
    assert_eq!(hub.projects[0], a);
    hub.alphabetical = true;
    hub.sort();
    assert_eq!(hub.projects[0], b);
    hub.library.favorites.push(a.clone());
    hub.sort();
    assert_eq!(hub.projects[0], a);
    hub.search = "ЯСНЫЙ".into();
    assert!(hub.matches(&a) && !hub.matches(&b));
    hub.favorites_only = true;
    hub.search.clear();
    assert!(!hub.matches(&b));
    hub.favorites_only = false;
    let mut preview = Hub::new(PathBuf::from("Projects"));
    preview.projects = vec![
        "Projects/Aurora".into(),
        "Projects/Skyline".into(),
        "Projects/FirstLight".into(),
    ];
    for path in &preview.projects {
        preview.titles.insert(
            path.clone(),
            path.file_name().unwrap().to_string_lossy().to_string(),
        );
    }
    preview.library.favorites.push(preview.projects[0].clone());
    super::preview_test::sized("ProjectList", 1080, 680, |ctx| {
        draw(ctx, &mut preview);
    });
    hub.name = "TopDown".into();
    hub.flat = true;
    assert!(Project::load(&hub.create().unwrap()).unwrap().scenes[0].flat);
    std::fs::remove_dir_all(root).unwrap();
}
