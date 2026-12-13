use super::*;
use rill::studio::{self, Brush, Material, Terrain};

pub struct EcsSnapshot {
    pub id: uuid::Uuid,
    pub entity: String,
    pub translation: Vec3,
    pub scale: Vec3,
    pub visibility: String,
    pub mesh: bool,
    pub material: bool,
    pub light: bool,
    pub world_root: bool,
    pub animation: bool,
    pub rigid_body: Option<String>,
    pub collider: bool,
}

pub struct Panel {
    clipboard: Option<Material>,
    terrain: Terrain,
    undo: Vec<Terrain>,
    brush: Brush,
    radius: usize,
    strength: f32,
    size: f32,
    filename: String,
    last_cell: Option<(usize, usize)>,
}
impl Default for Panel {
    fn default() -> Self {
        Self {
            clipboard: None,
            terrain: Terrain::default(),
            undo: Vec::new(),
            brush: Brush::Raise,
            radius: 4,
            strength: 0.6,
            size: 32.,
            filename: "Terrain.glb".into(),
            last_cell: None,
        }
    }
}

pub fn materials(u: &mut e::Ui, ed: &mut Editor) {
    let Some(node) = ed.sel.and_then(|i| ed.p.scenes[ed.index].actors.get_mut(i)) else {
        u.label(tr("Выберите примитив для редактирования материала."));
        return;
    };
    if !Material::supported(node) {
        u.label(tr("Выберите примитив для редактирования материала."));
        return;
    }
    u.strong(&node.name);
    u.horizontal_wrapped(|u| {
        for (i, label) in ["Matte", "Steel", "Stone", "Brass"].iter().enumerate() {
            if u.button(*label).clicked() {
                if let Err(message) = Material::preset(i).apply(node) {
                    ed.info = message;
                }
            }
        }
        if u.button(tr("Копировать материал")).clicked() {
            ed.work.studio.clipboard = Some(Material::from_node(node));
        }
        if u.add_enabled(
            ed.work.studio.clipboard.is_some(),
            e::Button::new(tr("Применить материал")),
        )
        .clicked()
            && let Some(material) = &ed.work.studio.clipboard
            && let Err(message) = material.apply(node)
        {
            ed.info = message;
        }
    });
    u.horizontal_wrapped(|u| {
        u.color_edit_button_srgb(&mut node.tint);
        u.add(e::Slider::new(&mut node.metallic, 0.0..=1.).text(tr("Металл")));
        u.add(e::Slider::new(&mut node.roughness, 0.0..=1.).text(tr("Шероховатость")));
        e::ComboBox::from_id_salt("studio_texture")
            .selected_text(if node.file.is_empty() {
                tr("Нет")
            } else {
                &node.file
            })
            .show_ui(u, |u| {
                u.selectable_value(&mut node.file, String::new(), tr("Нет"));
                for file in ed.files.iter().filter(|f| f.ends_with(".png")) {
                    u.selectable_value(&mut node.file, file.clone(), file);
                }
            });
    });
}

pub fn components(u: &mut e::Ui, ed: &mut Editor) {
    let Some(node) = ed.sel.and_then(|i| ed.scene().actors.get(i)) else {
        u.label(tr("Выберите узел в дереве сцены"));
        return;
    };
    u.strong(format!("{} · {}", tr("Компоненты сцены"), node.name));
    u.monospace(node.id.to_string());
    u.weak(tr("Снимок компонентов только для чтения."));
    if node.particles.is_some() {
        u.label("Hanabi · configured particle emitter");
    }
    if let Some(snapshot) = ed.work.ecs.as_ref().filter(|s| s.id == node.id) {
        u.label(format!("Entity {}", snapshot.entity));
        u.collapsing("Transform", |u| {
            u.monospace(format!("translation: {:?}", snapshot.translation));
            u.monospace(format!("scale: {:?}", snapshot.scale));
        });
        u.label(format!("Visibility: {}", snapshot.visibility));
        if let Some(body) = &snapshot.rigid_body {
            u.label(format!("RigidBody: {body}"));
        }
        for (name, present) in [
            ("Mesh3d", snapshot.mesh),
            ("MeshMaterial3d<StandardMaterial>", snapshot.material),
            ("PointLight", snapshot.light),
            ("WorldAssetRoot", snapshot.world_root),
            ("ModelAnimation", snapshot.animation),
            ("Collider", snapshot.collider),
        ] {
            if present {
                u.label(name);
            }
        }
    } else {
        u.label(tr("Нет данных ECS"));
    }
    u.separator();
    u.monospace(format!("Authoring: {:?} / {:?}", node.shape, node.role));
    u.monospace(format!("Position: {:?}", node.pos));
    u.monospace(format!("Size: {:?}", node.size));
}

fn remember(panel: &mut Panel) {
    if panel.undo.len() == 32 {
        panel.undo.remove(0);
    }
    panel.undo.push(panel.terrain.clone());
}

pub fn terrain(u: &mut e::Ui, ed: &mut Editor) {
    let panel = &mut ed.work.studio;
    let mut export = false;
    u.horizontal_wrapped(|u| {
        u.strong(tr("Редактируемая карта высот"));
        for (brush, label) in [
            (Brush::Raise, tr("Поднять")),
            (Brush::Lower, tr("Опустить")),
            (Brush::Smooth, tr("Сгладить")),
            (Brush::Flatten, tr("Выровнять")),
        ] {
            u.selectable_value(&mut panel.brush, brush, label);
        }
    });
    u.horizontal_wrapped(|u| {
        u.add(e::Slider::new(&mut panel.radius, 1..=12).text(tr("Радиус")));
        u.add(e::Slider::new(&mut panel.strength, 0.05..=1.).text(tr("Сила")));
        if u.add_enabled(!panel.undo.is_empty(), e::Button::new(tr("Отменить мазок")))
            .clicked()
            && let Some(previous) = panel.undo.pop()
        {
            panel.terrain = previous;
        }
        if u.button(tr("Очистить ландшафт")).clicked() {
            remember(panel);
            panel.terrain = Terrain::default();
        }
    });
    let size = u.available_width().clamp(120., 340.);
    let (rect, response) = u.allocate_exact_size(e::vec2(size, size), e::Sense::click_and_drag());
    let cell = size / studio::SIDE as f32;
    if response.drag_started() || response.clicked() {
        remember(panel);
        panel.last_cell = None;
    }
    if (response.dragged() || response.clicked())
        && let Some(pos) = response
            .interact_pointer_pos()
            .filter(|p| rect.contains(*p))
    {
        let x = ((pos.x - rect.left()) / cell) as usize;
        let z = ((pos.y - rect.top()) / cell) as usize;
        let point = (x.min(studio::SIDE - 1), z.min(studio::SIDE - 1));
        if panel.last_cell != Some(point) {
            panel
                .terrain
                .paint(point.0, point.1, panel.radius, panel.strength, panel.brush);
            panel.last_cell = Some(point);
        }
    }
    let painter = u.painter_at(rect);
    for z in 0..studio::SIDE {
        for x in 0..studio::SIDE {
            let h = panel.terrain.height(x, z);
            let shade = ((h + 16.) / 32. * 200. + 30.) as u8;
            let color = e::Color32::from_rgb(shade / 2, shade, shade / 3);
            let min = rect.min + e::vec2(x as f32 * cell, z as f32 * cell);
            painter.rect_filled(
                e::Rect::from_min_size(min, e::vec2(cell + 0.5, cell + 0.5)),
                0.,
                color,
            );
        }
    }
    u.horizontal_wrapped(|u| {
        u.add(e::Slider::new(&mut panel.size, 1.0..=200.).text(tr("Размер")));
        u.text_edit_singleline(&mut panel.filename);
        export = u
            .add_enabled(
                !ed.dir.as_os_str().is_empty(),
                e::Button::new(tr("Экспортировать GLB")),
            )
            .clicked();
    });
    u.weak(tr("Статическая модель без точных столкновений."));
    if export {
        match panel.terrain.export(&ed.dir, &panel.filename, panel.size) {
            Ok(name) => {
                let scene = &mut ed.p.scenes[ed.index];
                if scene.actors.len() < 4096 {
                    let mut node = Actor::new(Shape::Model);
                    node.name = name.trim_end_matches(".glb").into();
                    node.file = name.clone();
                    node.pos = Vec3::new(ed.target.x, 0., ed.target.z);
                    ed.sel = Some(scene.actors.len());
                    scene.actors.push(node);
                    ed.plan = false;
                }
                ed.refresh();
                ed.work.selected_asset = Some(name.clone());
                ed.info = format!("{}: {name}", tr("Импортировано"));
            }
            Err(message) => ed.info = message,
        }
    }
}
