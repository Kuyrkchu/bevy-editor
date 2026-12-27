//! Draft changes are isolated until Save. The game reads the same graphics.json on export.
use super::*;
use rill::graphics_config::{self as config, AntiAliasing, Settings};
pub struct Draft {
    pub page: usize,
    search: String,
    project: Project,
    display: Settings,
    initial: Settings,
    error: String,
}
const CATEGORIES: [(&str, &str); 4] = [
    ("Общие", "Название Стартовая сцена Title Main scene"),
    (
        "Сцена",
        "Фон Дистанция Музыка Камера Background Camera Music Distance",
    ),
    (
        "Окно и графика",
        "Размер окна Полный экран Сглаживание VSync MSAA HDR TAA Exposure Экспозиция Window Display Resolution Fullscreen",
    ),
    (
        "Карта ввода",
        "Клавиши Движение Управление Keyboard Input Movement",
    ),
];
impl Draft {
    pub fn new(ed: &Editor) -> Self {
        let (display, error) = match config::load(&ed.dir.join(config::DEFAULTS_FILE)) {
            Ok(settings) => (settings, String::new()),
            Err(msg) => (Settings::default(), msg),
        };
        Self {
            page: 0,
            search: String::new(),
            project: ed.p.clone(),
            initial: display.clone(),
            display,
            error,
        }
    }
    fn matches(&self, id: usize) -> bool {
        let (label, tags) = CATEGORIES[id];
        format!("{} {label} {tags}", tr(label))
            .to_lowercase()
            .contains(&self.search.trim().to_lowercase())
    }
    fn save(&mut self, ed: &mut Editor) -> rill::Result<()> {
        if self.project.title.trim().is_empty() {
            return Err(tr("Введите название проекта").into());
        }
        self.project.validate()?;
        if self.initial != self.display {
            config::save(&ed.dir.join(config::DEFAULTS_FILE), &self.display)?;
        }
        self.project.save(&ed.dir)?;
        let old = std::mem::replace(&mut ed.p, self.project.clone());
        ed.remember(old, ed.index);
        ed.saved = ed.p.clone();
        ed.revision += 1;
        ed.info = tr("Сохранено").into();
        Ok(())
    }
    fn fields(&mut self, u: &mut e::Ui, ed: &Editor) {
        u.heading(tr(CATEGORIES[self.page].0));
        u.separator();
        let p = &mut self.project;
        match self.page {
            0 => {
                u.label(tr("Название"));
                u.add(e::TextEdit::singleline(&mut p.title).desired_width(f32::INFINITY));
                u.label(tr("Стартовая сцена"));
                e::ComboBox::from_id_salt("first_scene")
                    .width(u.available_width())
                    .selected_text(&p.scenes[p.start].name)
                    .show_ui(u, |u| {
                        for (id, s) in p.scenes.iter().enumerate() {
                            u.selectable_value(
                                &mut p.start,
                                id,
                                format!("{}  ·  {}", id + 1, s.name),
                            );
                        }
                    });
                u.add_space(12.);
                u.weak(ed.dir.display().to_string());
            }
            1 => {
                let scene = &mut p.scenes[ed.index];
                u.strong(&scene.name);
                u.horizontal(|u| {
                    u.color_edit_button_srgb(&mut scene.background);
                    u.label(tr("Фон"));
                });
                if scene.platform.is_none() {
                    u.checkbox(&mut scene.flat, tr("Ортографическая камера"));
                }
                u.add(e::Slider::new(&mut scene.distance, 2.0..=100.).text(tr("Дистанция")));
                u.label(tr("МУЗЫКА"));
                e::ComboBox::from_id_salt("bgmusic")
                    .selected_text(if scene.music.is_empty() {
                        tr("Нет")
                    } else {
                        &scene.music
                    })
                    .show_ui(u, |u| {
                        u.selectable_value(&mut scene.music, String::new(), tr("Нет"));
                        for file in ed.files.iter().filter(|s| s.ends_with(".ogg")) {
                            u.selectable_value(&mut scene.music, file.clone(), file);
                        }
                    });
            }
            2 => {
                let g = &mut self.display;
                u.checkbox(&mut g.borderless, tr("Полный экран без рамки"));
                u.add_enabled_ui(!g.borderless, |u| {
                    u.horizontal_wrapped(|u| {
                        u.label(tr("Размер окна"));
                        u.add(e::DragValue::new(&mut g.width).range(640..=7680));
                        u.label("×");
                        u.add(e::DragValue::new(&mut g.height).range(480..=4320));
                    });
                });
                u.checkbox(&mut g.vsync, "VSync");
                u.label(tr("Сглаживание"));
                e::ComboBox::from_id_salt("project_aa")
                    .selected_text(g.aa.label())
                    .show_ui(u, |u| {
                        for mode in AntiAliasing::ALL {
                            u.selectable_value(&mut g.aa, mode, mode.label());
                        }
                    });
                u.checkbox(&mut g.hdr, tr("Буфер сцены HDR"));
                if g.aa == AntiAliasing::Temporal {
                    u.weak(tr("TAA включает HDR для совместимых 3D-сцен."));
                }
                let mut ev = g.exposure_tenths as f32 / 10.;
                if u.add(
                    e::Slider::new(&mut ev, -4.0..=4.0)
                        .step_by(0.1)
                        .text(tr("Экспозиция"))
                        .suffix(" EV"),
                )
                .changed()
                {
                    g.exposure_tenths = (ev * 10.).round() as i16;
                }
                u.weak(tr(
                    "Эти параметры применяются при запуске экспортированной игры.",
                ));
                if u.button(tr("Сбросить")).clicked() {
                    *g = Settings::default();
                }
            }
            _ => workbench::input(u, p),
        }
    }
}
pub fn draw(ctx: &e::Context, ed: &mut Editor) -> bool {
    let mut draft = ed.settings.take().unwrap_or_else(|| Draft::new(ed));
    let mut save = false;
    let mut cancel = false;
    let mut ai_settings = false;
    let resp = e::Modal::new("project_settings".into()).show(ctx, |u| {
        let width = (ctx.content_rect().width() - 60.).clamp(280., 740.);
        u.set_width(width);
        u.spacing_mut().item_spacing = e::vec2(8., 10.);
        u.horizontal(|u| {
            u.add(ui::logo(u).fit_to_exact_size(e::Vec2::splat(28.)));
            u.heading(tr("Настройки проекта"));
            let unsaved = draft.project != ed.p || draft.initial != draft.display;
            ai_settings = u
                .add_enabled(!unsaved, e::Button::new(tr("Настройки ИИ")))
                .on_disabled_hover_text(tr("Сначала сохраните или отмените изменения."))
                .clicked();
        });
        u.add(
            e::TextEdit::singleline(&mut draft.search)
                .hint_text(tr("Поиск настроек"))
                .desired_width(f32::INFINITY),
        );
        let found: Vec<_> = (0..CATEGORIES.len())
            .filter(|&id| draft.matches(id))
            .collect();
        if !found.contains(&draft.page)
            && let Some(&first) = found.first()
        {
            draft.page = first;
        }
        e::ScrollArea::vertical()
            .max_height((ctx.content_rect().height() - 190.).max(110.))
            .show(u, |u| {
                u.set_min_height(245.);
                if found.is_empty() {
                    u.weak(tr("Ничего не найдено"));
                    return;
                }
                let list = |u: &mut e::Ui, draft: &mut Draft| {
                    for &id in &found {
                        let icon = ui::tab_icon(u, [1, 8, 9, 4][id]);
                        if u.add_sized(
                            [164., 32.],
                            e::Button::image_and_text(icon, tr(CATEGORIES[id].0))
                                .selected(id == draft.page)
                                .frame_when_inactive(false),
                        )
                        .clicked()
                        {
                            draft.page = id;
                        }
                    }
                };
                if width > 530. {
                    u.horizontal_top(|u| {
                        u.vertical(|u| {
                            u.set_width(168.);
                            list(u, &mut draft);
                        });
                        u.separator();
                        u.vertical(|u| {
                            u.set_width(width - 205.);
                            draft.fields(u, ed);
                        });
                    });
                } else {
                    u.horizontal_wrapped(|u| list(u, &mut draft));
                    draft.fields(u, ed);
                }
            });
        if !draft.error.is_empty() {
            u.colored_label(e::Color32::LIGHT_RED, &draft.error);
        }
        u.separator();
        u.with_layout(e::Layout::right_to_left(e::Align::Center), |u| {
            save = u
                .add_sized(
                    [132., 32.],
                    e::Button::new(tr("Сохранить")).fill(theme::BLUE),
                )
                .clicked();
            cancel = u.button(tr("Отмена")).clicked();
        });
    });
    let mut applied = false;
    if save {
        match draft.save(ed) {
            Ok(()) => applied = true,
            Err(msg) => draft.error = msg,
        }
    }
    if ai_settings {
        super::ai_studio::open(ed, true);
    }
    ed.manager = !(cancel || ai_settings || applied || resp.should_close());
    if ed.manager {
        ed.settings = Some(draft);
    }
    applied
}
#[test]
fn settings_roundtrip() {
    let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    let mut ed = Editor::new(Project::template("Game", false), dir.clone(), false);
    let mut draft = Draft::new(&ed);
    draft.search = "vsync".into();
    assert!(draft.matches(2) && !draft.matches(1));
    draft.project.title = " ".into();
    assert!(draft.save(&mut ed).is_err() && !dir.exists());
    draft.project.title = "Sun".into();
    draft.display.width = 1600;
    draft.display.aa = AntiAliasing::Temporal;
    draft.display.hdr = true;
    draft.display.exposure_tenths = -12;
    draft.save(&mut ed).unwrap();
    assert_eq!(Project::load(&dir).unwrap().title, "Sun");
    assert_eq!(Draft::new(&ed).display, draft.display);
    ed.history(true);
    assert_eq!(ed.p.title, "Game");
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
fn desktop_previews() {
    let mut ed = Editor::new(Project::template("Game", false), PathBuf::new(), false);
    super::preview_test::capture("Navigation", |ctx| {
        ui::draw(ctx, &mut ed);
    });
    ed.manager = true;
    super::preview_test::capture("ProjectSettings", |ctx| {
        ui::draw(ctx, &mut ed);
        draw(ctx, &mut ed);
    });
}
