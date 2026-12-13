//! Game graphics menu and live application of supported desktop settings.
use super::*;
use bevy::window::{MonitorSelection, PresentMode, PrimaryWindow, WindowMode};
use rill::graphics_config::{self as config, AntiAliasing, Settings, Upscaler};
use std::path::Path;

#[derive(Resource)]
pub struct Graphics {
    standalone: bool,
    path: Option<PathBuf>,
    defaults: Settings,
    pub(super) active: Settings,
    pub(super) applied: Option<temporal::Applied>,
    draft: Settings,
    open: bool,
    status: String,
}

impl Graphics {
    pub fn new(project: &Path, standalone: bool) -> Self {
        let defaults_path = project.join(config::DEFAULTS_FILE);
        let mut status = String::new();
        let defaults = config::load(&defaults_path).unwrap_or_else(|error| {
            status = format!("Invalid game defaults; using safe settings: {error}");
            Settings::default()
        });
        let path = if standalone {
            config::player_path(project)
        } else {
            Some(defaults_path)
        };
        let active = if standalone {
            path.as_ref()
                .filter(|p| p.is_file())
                .map(|p| {
                    config::load(p).unwrap_or_else(|error| {
                        status = format!("Invalid player settings; using game defaults: {error}");
                        defaults.clone()
                    })
                })
                .unwrap_or_else(|| defaults.clone())
        } else {
            defaults.clone()
        };
        Self {
            standalone,
            path,
            defaults,
            draft: active.clone(),
            active,
            applied: None,
            open: false,
            status,
        }
    }
}

pub fn apply(
    graphics: Res<Graphics>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
    mut last: Local<Option<Settings>>,
) {
    if !graphics.standalone || last.as_ref() == Some(&graphics.active) {
        return;
    }
    let Ok(mut window) = windows.single_mut() else {
        return;
    };
    let s = &graphics.active;
    window.mode = if s.borderless {
        WindowMode::BorderlessFullscreen(MonitorSelection::Current)
    } else {
        WindowMode::Windowed
    };
    if !s.borderless {
        window.resolution.set(s.width as f32, s.height as f32);
    }
    window.present_mode = if s.vsync {
        PresentMode::AutoVsync
    } else {
        PresentMode::AutoNoVsync
    };
    *last = Some(s.clone());
}

pub fn draw(
    mut contexts: EguiContexts,
    mut graphics: ResMut<Graphics>,
    mut ed: ResMut<Editor>,
) -> bevy::prelude::Result {
    let ctx = contexts.ctx_mut()?;
    if !ed.standalone && ed.run.is_none() {
        if ctx.input(|i| i.key_pressed(e::Key::F10)) {
            ed.manager = true;
            let draft = project_settings::Draft::new(&ed);
            ed.settings.get_or_insert(draft).page = 2;
        }
        if ed.manager && project_settings::draw(ctx, &mut ed) {
            *graphics = Graphics::new(&ed.dir, false);
        }
    } else {
        draw_menu(ctx, &mut graphics);
    }
    Ok(())
}

fn draw_menu(ctx: &e::Context, graphics: &mut Graphics) {
    if ctx.input(|i| i.key_pressed(e::Key::F10)) {
        graphics.open = !graphics.open;
    }
    if graphics.standalone {
        e::Area::new(e::Id::new("graphics_menu_shortcut"))
            .anchor(e::Align2::RIGHT_TOP, [-12., 12.])
            .show(ctx, |u| {
                if u.button("Graphics · F10").clicked() {
                    graphics.open = !graphics.open;
                }
            });
    }
    if !graphics.open {
        return;
    }
    let mut open = graphics.open;
    let title = if graphics.standalone {
        "Graphics settings"
    } else {
        "Game graphics defaults"
    };
    e::Window::new(title)
        .open(&mut open)
        .default_width(360.)
        .show(ctx, |u| {
            u.checkbox(&mut graphics.draft.borderless, "Borderless fullscreen");
            u.add_enabled_ui(!graphics.draft.borderless, |u| {
                u.horizontal(|u| {
                    u.label("Window size");
                    u.add(e::DragValue::new(&mut graphics.draft.width).range(640..=7680));
                    u.label("×");
                    u.add(e::DragValue::new(&mut graphics.draft.height).range(480..=4320));
                });
            });
            u.checkbox(&mut graphics.draft.vsync, "VSync");
            e::ComboBox::from_id_salt("game_aa")
                .selected_text(graphics.draft.aa.label())
                .show_ui(u, |u| {
                    for aa in AntiAliasing::ALL {
                        u.selectable_value(&mut graphics.draft.aa, aa, aa.label());
                    }
                });
            u.checkbox(&mut graphics.draft.hdr, "HDR scene buffer");
            if graphics.draft.aa == AntiAliasing::Temporal {
                u.weak("TAA uses HDR and motion vectors on compatible 3D scenes.");
            }
            let mut ev = graphics.draft.exposure_tenths as f32 / 10.;
            if u.add(
                e::Slider::new(&mut ev, -4.0..=4.0)
                    .step_by(0.1)
                    .text("Exposure (EV)"),
            )
            .changed()
            {
                graphics.draft.exposure_tenths = (ev * 10.).round() as i16;
            }
            if let Some(active) = graphics.applied {
                u.label(format!(
                    "Camera: {} · {} · {:+.1} EV",
                    active.aa.label(),
                    if active.hdr { "HDR" } else { "SDR" },
                    active.ev_tenths as f32 / 10.
                ));
                if let Some(reason) = active.reason {
                    u.weak(reason);
                }
            }
            u.separator();
            u.label(format!(
                "{} / {}%",
                graphics.active.active_upscaler().label(),
                graphics.active.active_scale()
            ));
            u.collapsing("Upscaling preferences", |u| {
                u.weak("Vendor backends are unavailable. Preferences are saved for future use.");
                e::ComboBox::from_id_salt("game_upscaler")
                    .selected_text(graphics.draft.upscaler.label())
                    .show_ui(u, |u| {
                        for mode in Upscaler::ALL {
                            u.selectable_value(&mut graphics.draft.upscaler, mode, mode.label());
                        }
                    });
                u.add(e::Slider::new(&mut graphics.draft.render_scale, 50..=100).suffix("%"));
            });
            u.separator();
            u.horizontal_wrapped(|u| {
                let label = if graphics.standalone {
                    "Apply and save"
                } else {
                    "Save game defaults"
                };
                if u.button(label).clicked() {
                    let settings = graphics.draft.clone().normalized();
                    let result = graphics.path.as_ref().map_or_else(
                        || Err("No writable user config directory".into()),
                        |path| config::save(path, &settings),
                    );
                    match result {
                        Ok(()) => {
                            graphics.active = settings.clone();
                            graphics.draft = settings.clone();
                            if !graphics.standalone {
                                graphics.defaults = settings;
                            }
                            graphics.status = "Settings saved".into();
                        }
                        Err(error) => graphics.status = error,
                    }
                }
                if u.button("Reset draft").clicked() {
                    graphics.draft = graphics.defaults.clone();
                }
            });
            u.label(&graphics.status);
            if !graphics.standalone {
                u.weak("Defaults are exported with the game; editor display is unchanged.");
            }
        });
    graphics.open = open;
}

#[test]
fn graphics_settings_preview() {
    let root = std::env::temp_dir().join(format!("rill-graphics-preview-{}", uuid::Uuid::new_v4()));
    let mut graphics = Graphics::new(&root, true);
    graphics.open = true;
    graphics.draft.aa = AntiAliasing::Temporal;
    graphics.draft.upscaler = Upscaler::Dlss;
    graphics.draft.render_scale = 75;
    super::preview_test::sized("GraphicsSettings", 960, 640, |ctx| {
        ctx.set_visuals(theme::visuals());
        draw_menu(ctx, &mut graphics);
    });
    assert_eq!(graphics.active.active_upscaler(), Upscaler::Native);
}
