//! Editor controls for generating a new ECS module.
use super::*;
use ecs_authoring::{Field, FieldType, Schedule, Spec};
use std::path::Path;

#[derive(Default)]
pub struct Panel {
    spec: Spec,
    status: String,
}

pub fn draw(u: &mut e::Ui, panel: &mut Panel, directory: &str, enabled: bool) {
    u.collapsing("ECS Authoring", |u| {
        u.weak("Generate a Rust component and optional system in an existing Bevy Cargo project.");
        u.horizontal_wrapped(|u| {
            u.label("Module");
            u.text_edit_singleline(&mut panel.spec.module);
            u.label("Component");
            u.text_edit_singleline(&mut panel.spec.component);
        });
        let mut remove = None;
        for (i, field) in panel.spec.fields.iter_mut().enumerate() {
            u.horizontal_wrapped(|u| {
                u.label(format!("Field {}", i + 1));
                u.text_edit_singleline(&mut field.name);
                e::ComboBox::from_id_salt(("ecs_field_type", i))
                    .selected_text(field.kind.label())
                    .show_ui(u, |u| {
                        for kind in FieldType::ALL {
                            u.selectable_value(&mut field.kind, kind, kind.label());
                        }
                    });
                if u.small_button("Remove").clicked() {
                    remove = Some(i);
                }
            });
        }
        if let Some(i) = remove {
            panel.spec.fields.remove(i);
        }
        if u.add_enabled(panel.spec.fields.len() < 16, e::Button::new("Add field"))
            .clicked()
        {
            panel.spec.fields.push(Field::default());
        }
        u.checkbox(&mut panel.spec.system, "Generate system");
        if panel.spec.system {
            u.checkbox(&mut panel.spec.mutable, "Mutable query");
            e::ComboBox::from_id_salt("ecs_schedule")
                .selected_text(panel.spec.schedule.label())
                .show_ui(u, |u| {
                    for schedule in Schedule::ALL {
                        u.selectable_value(&mut panel.spec.schedule, schedule, schedule.label());
                    }
                });
        }
        match panel.spec.render() {
            Ok(code) => {
                e::ScrollArea::vertical()
                    .id_salt("ecs_generated_code")
                    .max_height(180.)
                    .show(u, |u| {
                        u.monospace(code);
                    });
                u.weak(format!(
                    "Register manually: mod {}; then add_plugins({}::GeneratedPlugin).",
                    panel.spec.module, panel.spec.module
                ));
                if u.add_enabled(enabled, e::Button::new("Create Rust module"))
                    .clicked()
                {
                    panel.status = match panel.spec.create(Path::new(directory)) {
                        Ok(path) => format!("Created {}. Refresh source files.", path.display()),
                        Err(error) => error,
                    };
                }
            }
            Err(error) => {
                u.label(error);
            }
        }
        u.label(&panel.status);
        u.weak(
            "No existing source is rewritten. Generated systems are stubs, not running game logic.",
        );
    });
}
