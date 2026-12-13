use super::*;
use rill::logic_graph::{Action, ActionKind, Event, Graph, MAX_ACTIONS, MAX_RULES, Rule};

#[derive(Default)]
pub struct Panel {
    id: Option<uuid::Uuid>,
    source: String,
    graph: Graph,
    replace: bool,
    status: String,
}

pub fn logic(u: &mut e::Ui, ed: &mut Editor) {
    let Some(node) = ed.sel.and_then(|i| ed.p.scenes[ed.index].actors.get_mut(i)) else {
        u.label(tr("Выберите узел в дереве сцены"));
        return;
    };
    let panel = &mut ed.work.graph;
    if panel.id != Some(node.id) || panel.source != node.script {
        panel.id = Some(node.id);
        panel.source.clone_from(&node.script);
        panel.graph = Graph::from_source(&node.script).unwrap_or_default();
        panel.replace = false;
        panel.status.clear();
    }
    u.strong(format!("{} · {}", tr("Граф логики"), node.name));
    let custom = !node.script.trim().is_empty() && Graph::from_source(&node.script).is_none();
    if custom {
        u.checkbox(&mut panel.replace, tr("Заменить существующий скрипт"));
    }
    u.horizontal_wrapped(|u| {
        if u.add_enabled(
            panel.graph.rules.len() < MAX_RULES,
            e::Button::new(tr("Добавить событие")),
        )
        .clicked()
        {
            panel.graph.rules.push(Rule::default());
        }
        if u.add_enabled(
            !custom || panel.replace,
            e::Button::new(tr("Применить граф")),
        )
        .clicked()
        {
            match panel.graph.source() {
                Ok(source) => {
                    node.script = source;
                    panel.source.clone_from(&node.script);
                    panel.status = tr("Синтаксис проверен").into();
                    panel.replace = false;
                }
                Err(message) => panel.status = message,
            }
        }
        u.label(&panel.status);
    });
    let count = panel.graph.rules.len();
    let mut remove_rule = None;
    for (i, rule) in panel.graph.rules.iter_mut().enumerate() {
        u.push_id(("logic_rule", i), |u| {
            u.group(|u| {
                u.horizontal_wrapped(|u| {
                    u.colored_label(
                        e::Color32::from_rgb(125, 185, 255),
                        format!("{} {}", tr("Событие"), i + 1),
                    );
                    e::ComboBox::from_id_salt("event")
                        .selected_text(rule.event.label())
                        .show_ui(u, |u| {
                            for event in Event::ALL {
                                u.selectable_value(&mut rule.event, event, event.label());
                            }
                        });
                    if u.add_enabled(count > 1, e::Button::new("×")).clicked() {
                        remove_rule = Some(i);
                    }
                });
                let actions = rule.actions.len();
                let mut remove = None;
                for (j, action) in rule.actions.iter_mut().enumerate() {
                    u.push_id(j, |u| {
                        u.horizontal_wrapped(|u| {
                            u.label("↓");
                            u.colored_label(
                                e::Color32::from_rgb(150, 215, 164),
                                format!("{} {}", tr("Действие"), j + 1),
                            );
                            e::ComboBox::from_id_salt("action")
                                .selected_text(action.kind.label())
                                .show_ui(u, |u| {
                                    for kind in ActionKind::ALL {
                                        if u.selectable_value(&mut action.kind, kind, kind.label())
                                            .changed()
                                        {
                                            action.value = 0.;
                                        }
                                    }
                                });
                            match action.kind {
                                ActionKind::Speed => {
                                    u.add(
                                        e::DragValue::new(&mut action.value)
                                            .range(0.0..=32.)
                                            .speed(0.1),
                                    );
                                }
                                ActionKind::Spin => {
                                    u.add(
                                        e::DragValue::new(&mut action.value)
                                            .range(-3600.0..=3600.)
                                            .speed(1.),
                                    );
                                }
                                _ => {}
                            }
                            if u.add_enabled(actions > 1, e::Button::new("×")).clicked() {
                                remove = Some(j);
                            }
                        });
                    });
                }
                if let Some(j) = remove {
                    rule.actions.remove(j);
                }
                if u.add_enabled(
                    rule.actions.len() < MAX_ACTIONS,
                    e::Button::new(tr("Добавить действие")),
                )
                .clicked()
                {
                    rule.actions.push(Action::default());
                }
            });
        });
    }
    if let Some(i) = remove_rule {
        panel.graph.rules.remove(i);
    }
    u.collapsing(tr("Сгенерированный код"), |u| match panel.graph.source() {
        Ok(source) => {
            u.monospace(source);
        }
        Err(message) => {
            u.weak(message);
        }
    });
}

pub fn animation(u: &mut e::Ui, ed: &mut Editor) {
    let Some(node) = ed.sel.and_then(|i| ed.p.scenes[ed.index].actors.get_mut(i)) else {
        u.label(tr("Выберите узел в дереве сцены"));
        return;
    };
    if node.shape != Shape::Model || node.file.is_empty() {
        u.label(tr("Выберите модель GLB с анимациями."));
        return;
    }
    let names = match forma::animation_names(&ed.dir.join("assets").join(&node.file)) {
        Ok(names) => names,
        Err(message) => {
            u.label(message);
            return;
        }
    };
    u.strong(format!("{} · {}", tr("Граф анимаций"), node.name));
    u.weak("Idle ↔ Move · 150 ms");
    u.horizontal_wrapped(|u| {
        u.group(|u| {
            u.strong("Idle");
            clip_picker(u, "idle_clip", &names, &mut node.model_animation);
            u.checkbox(&mut node.model_animation_loop, tr("Цикл GLB"));
        });
        u.label("⇄");
        u.group(|u| {
            u.strong("Move");
            u.add_enabled_ui(node.model_animation.is_some(), |u| {
                clip_picker(u, "move_clip", &names, &mut node.model_move_animation);
            });
        });
    });
    if node.model_animation.is_none() {
        node.model_move_animation = None;
    }
    u.weak(tr(
        "Переход зависит от фактического перемещения во время игры.",
    ));
}

fn clip_picker(u: &mut e::Ui, id: &str, names: &[String], selected: &mut Option<usize>) {
    e::ComboBox::from_id_salt(id)
        .selected_text(
            selected
                .and_then(|i| names.get(i))
                .map_or(tr("Нет"), String::as_str),
        )
        .show_ui(u, |u| {
            u.selectable_value(selected, None, tr("Нет"));
            for (i, name) in names.iter().enumerate() {
                u.selectable_value(selected, Some(i), name);
            }
        });
}
