use super::*;
use std::sync::{Arc, Mutex};

type Job = Arc<Mutex<Option<rill::Result<String>>>>;

pub struct Panel {
    program: String,
    script: String,
    name: String,
    source_glb: String,
    ready: Option<String>,
    job: Option<Job>,
    recipe: studio::GeometryRecipe,
}
impl Default for Panel {
    fn default() -> Self {
        Self {
            program: "forma".into(),
            script: "part = box(1, 1, 1) | bevel(all, 0.08)".into(),
            name: "FormaModel.glb".into(),
            source_glb: String::new(),
            ready: None,
            job: None,
            recipe: studio::GeometryRecipe::default(),
        }
    }
}

pub fn animation_picker(u: &mut e::Ui, dir: &std::path::Path, a: &mut Actor) {
    if a.file.is_empty() {
        return;
    }
    e::ComboBox::from_id_salt(("glb_animation", a.id))
        .selected_text(
            a.model_animation
                .map_or_else(|| tr("Нет").into(), |i| format!("Клип {}", i + 1)),
        )
        .show_ui(u, |u| {
            u.selectable_value(&mut a.model_animation, None, tr("Нет"));
            match forma::animation_names(&dir.join("assets").join(&a.file)) {
                Ok(names) => {
                    for (i, name) in names.into_iter().enumerate() {
                        u.selectable_value(&mut a.model_animation, Some(i), name);
                    }
                }
                Err(message) => {
                    u.label(message);
                }
            }
        });
    if a.model_animation.is_some() {
        u.checkbox(&mut a.model_animation_loop, tr("Цикл GLB"));
    } else {
        a.model_move_animation = None;
    }
}

pub fn draw(u: &mut e::Ui, ed: &mut Editor) {
    let p = &mut ed.work.forma;
    let done = p.job.as_ref().and_then(|job| job.lock().ok()?.take());
    if let Some(done) = done {
        p.job = None;
        match done {
            Ok(name) => {
                ed.info = format!("Forma: {name}");
                p.ready = Some(name);
            }
            Err(message) => ed.info = message,
        }
        ed.refresh();
    }

    let p = &mut ed.work.forma;
    u.label(tr("Forma-Pipe · локальный движок 3D-моделей"));
    u.label(tr(
        "Запускайте только доверенный CLI и скрипты. Не нужен для запуска игры.",
    ));
    u.horizontal_wrapped(|u| {
        u.label(tr("Исполняемый файл"));
        u.text_edit_singleline(&mut p.program);
        u.label(tr("Имя GLB"));
        u.text_edit_singleline(&mut p.name);
    });
    u.collapsing(tr("Конструктор CSG"), |u| {
        use studio::{Boolean, Primitive};
        e::ComboBox::from_id_salt("csg_operation")
            .selected_text(p.recipe.operation.label())
            .show_ui(u, |u| {
                for op in Boolean::ALL {
                    u.selectable_value(&mut p.recipe.operation, op, op.label());
                }
            });
        e::ComboBox::from_id_salt("csg_operand")
            .selected_text(p.recipe.operand.label())
            .show_ui(u, |u| {
                for operand in Primitive::ALL {
                    u.selectable_value(&mut p.recipe.operand, operand, operand.label());
                }
            });
        u.horizontal_wrapped(|u| {
            u.label(tr("Размер основы"));
            for value in &mut p.recipe.size {
                u.add(e::DragValue::new(value).speed(0.1).range(0.1..=100.));
            }
        });
        u.add(e::Slider::new(&mut p.recipe.radius, 0.05..=10.).text(tr("Радиус")));
        u.add(e::Slider::new(&mut p.recipe.depth, 0.1..=100.).text(tr("Глубина")));
        u.horizontal_wrapped(|u| {
            u.label(tr("Смещение резака"));
            for value in &mut p.recipe.offset {
                u.add(e::DragValue::new(value).speed(0.1).range(-100.0..=100.));
            }
        });
        if u.add_enabled(p.job.is_none(), e::Button::new(tr("Создать рецепт")))
            .clicked()
        {
            match p.recipe.script() {
                Ok(script) => p.script = script,
                Err(message) => ed.info = message,
            }
        }
        u.weak(tr("Рецепт можно изменить перед генерацией GLB."));
    });
    u.add(
        e::TextEdit::multiline(&mut p.script)
            .code_editor()
            .desired_rows(4)
            .desired_width(f32::INFINITY),
    );
    let mut refresh = false;
    let mut add = None;
    u.horizontal_wrapped(|u| {
        if u.add_enabled(p.job.is_none(), e::Button::new(tr("Сгенерировать GLB")))
            .clicked()
        {
            let (dir, program, name, script) = (
                ed.dir.clone(),
                p.program.clone(),
                p.name.clone(),
                p.script.clone(),
            );
            let job = Arc::new(Mutex::new(None));
            let result = job.clone();
            std::thread::spawn(move || {
                let value = forma::generate(&dir, &program, &name, &script);
                if let Ok(mut slot) = result.lock() {
                    *slot = Some(value);
                }
            });
            p.job = Some(job);
            ed.info = "Forma: генерация…".into();
        }
        if p.job.is_some() {
            u.spinner();
            u.ctx().request_repaint();
        }
        if let Some(name) = &p.ready
            && u.button(format!("В сцену: {name}")).clicked()
        {
            add = Some(name.clone());
        }
    });
    u.horizontal_wrapped(|u| {
        u.label(tr("Scout / другой GLB"));
        u.text_edit_singleline(&mut p.source_glb);
        if u.button(tr("Импортировать")).clicked() {
            let source = PathBuf::from(&p.source_glb);
            match forma::animation_names(&source).and_then(|_| import_asset(&source, &ed.dir)) {
                Ok(name) => {
                    ed.info = format!("Добавлен {name}");
                    p.ready = Some(name);
                    refresh = true;
                }
                Err(message) => ed.info = message,
            }
        }
    });
    if refresh {
        ed.refresh();
    }
    if let Some(name) = add {
        let scene = &mut ed.p.scenes[ed.index];
        if scene.actors.len() >= 4096 {
            ed.info = tr("Лимит объектов").into();
            return;
        }
        let mut actor = Actor::new(Shape::Model);
        actor.name = name.trim_end_matches(".glb").into();
        actor.file = name;
        actor.pos = Vec3::new(ed.target.x, 0., ed.target.z);
        actor.model_animation = forma::animation_names(&ed.dir.join("assets").join(&actor.file))
            .ok()
            .filter(|names| !names.is_empty())
            .map(|_| 0);
        ed.sel = Some(scene.actors.len());
        scene.actors.push(actor);
        ed.plan = false;
    }
}
