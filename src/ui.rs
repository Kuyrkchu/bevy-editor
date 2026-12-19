use super::*;
use e::{Color32 as C, RichText as R};
const PANEL: C = theme::PANEL;
const BG: C = theme::BACKGROUND;
const MINT: C = C::from_rgb(125, 185, 255);
const DIM: C = theme::MUTED;
fn icon(u: &e::Ui, name: &'static str, bytes: &[u8]) -> e::Image<'static> {
    let id = e::Id::new(("godot", name));
    let tex = u
        .ctx()
        .data(|d| d.get_temp::<e::TextureHandle>(id))
        .unwrap_or_else(|| {
            let im = image::load_from_memory(bytes).unwrap().to_rgba8();
            let tex = u.ctx().load_texture(
                name,
                e::ColorImage::from_rgba_unmultiplied(
                    [im.width() as usize, im.height() as usize],
                    &im,
                ),
                Default::default(),
            );
            u.ctx().data_mut(|d| d.insert_temp(id, tex.clone()));
            tex
        });
    e::Image::new((tex.id(), e::vec2(16., 16.)))
}
macro_rules! ico {
    ($u:expr,$name:literal) => {
        icon(
            $u,
            $name,
            include_bytes!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/icons/",
                $name,
                ".png"
            )),
        )
    };
}
#[path = "ui/picker.rs"]
pub(crate) mod picker;
pub(crate) fn favorite_icon(u: &e::Ui) -> e::Image<'static> {
    ico!(u, "Favorites")
}
pub(crate) fn logo(u: &e::Ui) -> e::Image<'static> {
    bevy_logo(u)
}
pub(crate) fn bevy_logo(u: &e::Ui) -> e::Image<'static> {
    icon(u, "Bevy", include_bytes!("../icons/Bevy.png"))
}
pub(crate) fn launch_icon(u: &e::Ui, i: usize) -> e::Image<'static> {
    match i {
        0 => ico!(u, "Add"),
        1 => ico!(u, "Folder"),
        3 => ico!(u, "PackedScene"),
        4 => ico!(u, "Bevy"),
        5 => ico!(u, "Filesystem"),
        6 => ico!(u, "Script"),
        7 => ico!(u, "Signals"),
        8 => ico!(u, "EditorInspector"),
        9 => ico!(u, "Reload"),
        _ => ico!(u, "ProjectList"),
    }
}
pub(crate) fn tab_icon(u: &e::Ui, i: usize) -> e::Image<'static> {
    match i {
        0 => ico!(u, "MeshLibrary"),
        1 => ico!(u, "PackedScene"),
        2 => ico!(u, "AnimationPlayer"),
        3 => ico!(u, "Signals"),
        4 => ico!(u, "Keyboard"),
        5 => ico!(u, "ImportCheck"),
        7 => ico!(u, "BoxMesh"),
        8 => ico!(u, "Filesystem"),
        9 => ico!(u, "MeshLibrary"),
        10 => ico!(u, "EditorInspector"),
        11 => ico!(u, "BoxMesh"),
        12 => ico!(u, "Script"),
        13 => ico!(u, "AnimationPlayer"),
        14 => ico!(u, "BoxMesh"),
        15 => ico!(u, "AnimationPlayer"),
        16 => ico!(u, "Script"),
        _ => ico!(u, "StatusSuccess"),
    }
}
fn tool(u: &mut e::Ui, pic: e::Image<'static>, tip: &str, active: bool, enabled: bool) -> bool {
    u.add_enabled(
        enabled,
        e::Button::image(pic)
            .min_size(e::vec2(26., 24.))
            .selected(active)
            .frame_when_inactive(active),
    )
    .on_hover_text(tip)
    .clicked()
}
pub(crate) fn toggle_dock(u: &mut e::Ui, hidden: &mut bool) {
    if tool(
        u,
        if *hidden {
            ico!(u, "ExpandBottomDock")
        } else {
            ico!(u, "Collapse")
        },
        tr("Свернуть или развернуть нижнюю панель"),
        false,
        true,
    ) {
        *hidden = !*hidden;
    }
}
fn dock(c: C) -> e::Frame {
    theme::panel(c)
}
fn title(u: &mut e::Ui, t: &str) {
    u.add_space(6.);
    u.label(R::new(t).size(12.).color(DIM).strong());
    u.separator();
}
fn xyz(u: &mut e::Ui, label: &str, v: &mut Vec3, min: f32) {
    u.label(label);
    let field = ((u.available_width() - 2. * u.spacing().item_spacing.x) / 3.).max(40.);
    u.horizontal(|u| {
        for (i, key) in ["X ", "Y ", "Z "].iter().enumerate() {
            let response = u.add_sized(
                [field, 23.],
                e::DragValue::new(&mut v[i])
                    .range(min..=999.)
                    .speed(0.05)
                    .prefix(*key),
            );
            let color = [
                C::from_rgb(233, 105, 117),
                C::from_rgb(143, 202, 99),
                C::from_rgb(96, 159, 236),
            ][i];
            let line = response.rect.shrink(2.);
            u.painter()
                .line_segment([line.left_top(), line.left_bottom()], (2., color));
        }
    });
}
fn files(u: &mut e::Ui, list: &[String], file: &mut String, ext: &str) {
    e::ComboBox::from_id_salt(ext)
        .width(212.)
        .selected_text(if file.is_empty() {
            tr("Нет")
        } else {
            file.as_str()
        })
        .show_ui(u, |u| {
            u.selectable_value(file, String::new(), tr("Нет"));
            for f in list.iter().filter(|f| f.ends_with(ext)) {
                u.selectable_value(file, f.clone(), f);
            }
        });
}
const CARDS: [(&str, &str); 6] = [
    (
        "Трансформация",
        "transform position scale rotation xyz размер позиция угол",
    ),
    (
        "Отображение",
        "mesh material texture tint color модель материал цвет",
    ),
    (
        "Поведение",
        "role collision layers speed роль скорость слой",
    ),
    ("Анимация", "animation spin period амплитуда период"),
    ("Физика 3D", "avian rigid body collider friction трение"),
    ("Частицы", "particles hanabi emitter эмиттер"),
];
fn component_order(filter: &str, pinned: [bool; 6]) -> Vec<usize> {
    let query = filter.trim().to_lowercase();
    let mut ids: Vec<_> = (0..6)
        .filter(|&i| {
            let (title, words) = CARDS[i];
            format!("{} {title} {words}", tr(title))
                .to_lowercase()
                .contains(&query)
        })
        .collect();
    ids.sort_by_key(|&id| !pinned[id]);
    ids
}
fn component_cards(u: &mut e::Ui, ed: &mut Editor, i: usize) {
    use physics_config::Body;
    let scene = &ed.p.scenes[ed.index];
    let emitter = scene.actors[i].particles.is_some();
    let physics = scene.actors[i].physics.body != Body::Disabled;
    let static_ok = physics_config::supported(scene, i, Body::Static);
    let dynamic_ok = physics_config::supported(scene, i, Body::Dynamic);
    let platform = scene.platform.is_some();
    u.menu_button(tr("+ Добавить компонент"), |u| {
        for (body, label, ok) in [
            (Body::Static, "Avian · Static", static_ok),
            (Body::Dynamic, "Avian · Dynamic", dynamic_ok),
        ] {
            if u.add_enabled(ok && !physics, e::Button::new(label))
                .on_hover_text(tr("Физика доступна для подходящих корневых 3D-примитивов."))
                .clicked()
            {
                ed.p.scenes[ed.index].actors[i].physics.body = body;
                ed.work.folded[4] = false;
                ed.work.component_filter.clear();
                u.close();
            }
        }
        if u.add_enabled(!emitter, e::Button::new("Hanabi · GPU"))
            .clicked()
        {
            ed.p.scenes[ed.index].actors[i].particles = Some(default());
            ed.work.folded[5] = false;
            ed.work.component_filter.clear();
            u.close();
        }
    });
    let mut shown = false;
    for id in component_order(&ed.work.component_filter, ed.work.pinned) {
        if (id == 4 && !physics) || (id == 5 && !emitter) {
            continue;
        }
        shown = true;
        u.push_id(("component", id), |u| {
            e::Frame::new()
                .fill(BG)
                .corner_radius(5)
                .inner_margin(6)
                .show(u, |u| {
                    u.set_width(u.available_width());
                    u.horizontal(|u| {
                        let arrow = if ed.work.folded[id] {
                            ico!(u, "GuiTreeArrowRight")
                        } else {
                            ico!(u, "GuiTreeArrowDown")
                        };
                        if u.add(e::Button::image_and_text(arrow, tr(CARDS[id].0)).frame(false))
                            .clicked()
                        {
                            ed.work.folded[id] = !ed.work.folded[id];
                        }
                        u.with_layout(e::Layout::right_to_left(e::Align::Center), |u| {
                            if tool(
                                u,
                                ico!(u, "Pin"),
                                tr("Закрепить сверху"),
                                ed.work.pinned[id],
                                true,
                            ) {
                                ed.work.pinned[id] = !ed.work.pinned[id];
                            }
                        });
                    });
                    if ed.work.folded[id] {
                        return;
                    }
                    u.separator();
                    if id == 4 {
                        physics_ui::draw(u, ed);
                        return;
                    }
                    if id == 5 {
                        particle_ui::draw(u, ed);
                        return;
                    }
                    let a = &mut ed.p.scenes[ed.index].actors[i];
                    match id {
                        0 => {
                            xyz(u, tr("Позиция"), &mut a.pos, -999.);
                            xyz(u, tr("Размер"), &mut a.size, 0.01);
                            u.add(e::Slider::new(&mut a.yaw, -180.0..=180.).text(
                                if platform && a.shape == Shape::Sprite {
                                    tr("Угол Z")
                                } else {
                                    tr("Угол Y")
                                },
                            ));
                        }
                        1 => {
                            u.horizontal(|u| {
                                u.color_edit_button_srgb(&mut a.tint);
                                u.label(format!("{:?}", a.shape));
                            });
                            if a.shape == Shape::Model {
                                let old_file = a.file.clone();
                                files(u, &ed.files, &mut a.file, ".glb");
                                if old_file != a.file {
                                    a.model_animation = None;
                                    a.model_move_animation = None;
                                }
                                super::forma_ui::animation_picker(u, &ed.dir, a);
                            } else if !matches!(a.shape, Shape::Group | Shape::Light) {
                                files(u, &ed.files, &mut a.file, ".png");
                                u.add(
                                    e::Slider::new(&mut a.roughness, 0.0..=1.)
                                        .text(tr("Шероховатость")),
                                );
                                u.add(e::Slider::new(&mut a.metallic, 0.0..=1.).text(tr("Металл")));
                            }
                        }
                        2 => {
                            e::ComboBox::from_id_salt("role")
                                .selected_text(format!("{:?}", a.role))
                                .show_ui(u, |u| {
                                    for (v, t) in [
                                        (Role::Decoration, tr("Декорация")),
                                        (Role::Solid, tr("Преграда")),
                                        (Role::Player, tr("Игрок • WASD")),
                                        (Role::Pickup, tr("Предмет")),
                                        (Role::Exit, tr("Переход")),
                                        (Role::Reset, tr("Перезапуск")),
                                    ] {
                                        u.selectable_value(&mut a.role, v, t);
                                    }
                                });
                            if platform {
                                u.horizontal(|u| {
                                    u.selectable_value(&mut a.role, Role::OneWay, tr("Сквозная"))
                                        .on_hover_text(tr("Можно запрыгнуть снизу"));
                                    u.selectable_value(
                                        &mut a.role,
                                        Role::Checkpoint,
                                        tr("Чекпоинт"),
                                    )
                                    .on_hover_text(tr(
                                        "Возврат после падения. Активируется на земле",
                                    ));
                                });
                            }
                            if a.role == Role::Player {
                                u.add(e::Slider::new(&mut a.speed, 0.0..=16.).text(tr("Скорость")));
                            }
                            u.collapsing(tr("Слои столкновений"), |u| {
                                for (name, bits) in
                                    [(tr("Слой"), &mut a.layer), (tr("Маска"), &mut a.mask)]
                                {
                                    u.label(name);
                                    u.horizontal_wrapped(|u| {
                                        for n in 0..8 {
                                            let bit = 1 << n;
                                            if u.selectable_label(
                                                *bits & bit != 0,
                                                (n + 1).to_string(),
                                            )
                                            .clicked()
                                            {
                                                *bits ^= bit;
                                            }
                                        }
                                    });
                                }
                            });
                        }
                        3 => {
                            u.add(
                                e::Slider::new(&mut a.spin, -360.0..=360.).text(tr("Градусы / с")),
                            );
                            if a.role != Role::Player {
                                xyz(u, tr("Амплитуда"), &mut a.travel, -999.);
                                u.add(
                                    e::Slider::new(&mut a.period, 0.1..=16.).text(tr("Период, с")),
                                );
                            }
                        }
                        _ => unreachable!(),
                    }
                });
        });
        u.add_space(3.);
    }
    if !shown {
        u.weak(tr("Ничего не найдено"));
    }
}
#[test]
fn filter_pins_only_matching_cards() {
    assert_eq!(component_order("xyz", [false; 6]), vec![0]);
    assert_eq!(component_order("трение", [false; 6]), vec![4]);
    assert_eq!(
        component_order("", [false, true, false, true, false, false]),
        vec![1, 3, 0, 2, 4, 5]
    );
}
fn inspector(u: &mut e::Ui, ed: &mut Editor) {
    u.horizontal(|u| {
        u.add(ico!(u, "EditorInspector"));
        u.strong(tr("Инспектор"));
        u.separator();
        if u.add_enabled(
            ed.sel.is_some(),
            e::Button::image_and_text(ico!(u, "Script"), tr("Скрипт")),
        )
        .clicked()
        {
            ed.work.code = true;
        }
    });
    u.separator();
    if ed.sel.is_some() {
        u.add(
            e::TextEdit::singleline(&mut ed.work.component_filter)
                .hint_text(tr("Поиск компонентов"))
                .desired_width(f32::INFINITY),
        );
    }
    let s = &mut ed.p.scenes[ed.index];
    if let Some(i) = ed.sel {
        let mut parent = s.actors[i].parent;
        u.text_edit_singleline(&mut s.actors[i].name);
        e::ComboBox::from_label(tr("Родитель"))
            .selected_text(parent.map_or(tr("Корень"), |p| s.actors[p].name.as_str()))
            .show_ui(u, |u| {
                u.selectable_value(&mut parent, None, tr("Корень"));
                for (j, a) in s.actors.iter().enumerate() {
                    if i != j {
                        u.selectable_value(&mut parent, Some(j), format!("{}  {}", j + 1, a.name));
                    }
                }
            });
        if parent != s.actors[i].parent
            && let Err(msg) = s.reparent(i, parent)
        {
            ed.info = msg
        }
        let a = &mut s.actors[i];
        u.checkbox(&mut a.visible, tr("Активен"));
        u.collapsing(tr("Идентификатор"), |u| {
            u.monospace(a.id.to_string());
        });
        component_cards(u, ed, i);
    } else {
        title(u, tr("ПРОЕКТ"));
        u.text_edit_singleline(&mut ed.p.title);
        u.label(ed.dir.display().to_string());
        title(u, tr("СЦЕНА"));
        let scene_name = u.text_edit_singleline(&mut s.name);
        // Diagnostics for the disposable GUI fixture only. Do not log scene names or typed text.
        if let Some(expected) =
            INSPECTOR_SMOKE.get_or_init(|| std::env::var("RILL_INSPECTOR_SMOKE").ok())
        {
            let scale = u.ctx().pixels_per_point();
            let rect = scene_name.rect.intersect(u.clip_rect());
            let bounds = [
                (rect.min.x * scale).floor() as i32,
                (rect.min.y * scale).floor() as i32,
                (rect.max.x * scale).ceil() as i32,
                (rect.max.y * scale).ceil() as i32,
            ];
            if rect.is_positive()
                && u.data_mut(|data| {
                    let key = scene_name.id.with("windows-inspector-bounds");
                    let previous = data.get_temp::<[i32; 4]>(key);
                    data.insert_temp(key, bounds);
                    previous != Some(bounds)
                })
            {
                let [left, top, right, bottom] = bounds;
                eprintln!(
                    "RILL_INSPECTOR_FIELD: left={left} top={top} right={right} bottom={bottom}"
                );
            }
            let selected = e::TextEdit::load_state(u.ctx(), scene_name.id)
                .and_then(|state| state.cursor.char_range())
                .is_some_and(|range| !range.is_empty());
            let state = (
                scene_name.hovered(),
                scene_name.is_pointer_button_down_on(),
                scene_name.has_focus(),
                selected,
            );
            let changed_state = u.data_mut(|data| {
                let key = scene_name.id.with("windows-inspector-smoke");
                let previous = data.get_temp::<(bool, bool, bool, bool)>(key);
                data.insert_temp(key, state);
                previous != Some(state)
            });
            let (keys, texts) = u.input(|input| {
                (
                    input
                        .events
                        .iter()
                        .filter(|event| matches!(event, e::Event::Key { pressed: true, .. }))
                        .count(),
                    input
                        .events
                        .iter()
                        .filter(|event| matches!(event, e::Event::Text(_)))
                        .count(),
                )
            });
            if changed_state || scene_name.changed() || (state.2 && keys + texts > 0) {
                let ms = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_millis();
                eprintln!(
                    "RILL_INSPECTOR_SMOKE: ms={ms} hovered={} down={} focus={} selected={} changed={} keys={keys} text_events={texts} length={} expected_match={}",
                    state.0,
                    state.1,
                    state.2,
                    state.3,
                    scene_name.changed(),
                    s.name.chars().count(),
                    s.name.as_str() == expected.as_str()
                );
            }
        }
        if u.selectable_label(ed.index == ed.p.start, tr("Стартовая сцена"))
            .clicked()
        {
            ed.p.start = ed.index
        }
        u.horizontal(|u| {
            u.color_edit_button_srgb(&mut s.background);
            u.label(tr("Фон"));
        });
        let mut side = s.platform.is_some();
        if u.checkbox(&mut side, tr("Платформер · XY"))
            .on_hover_text(tr(
                "В игре гравитация направлена вниз по Y. Глубина Z не участвует в столкновениях.",
            ))
            .changed()
        {
            s.platform = side.then(platform::Settings::default);
            ed.plan = true;
            ed.target = Vec3::ZERO;
            ed.work.stroke = None;
            ed.work.brush = false;
        }
        if let Some(cfg) = &mut s.platform {
            u.checkbox(&mut cfg.follow, tr("Камера следует за игроком"));
            u.add(e::Slider::new(&mut cfg.gravity, 1.0..=100.).text(tr("Гравитация")));
            u.add(e::Slider::new(&mut cfg.jump, 0.1..=50.).text(tr("Прыжок")));
            u.add(
                e::DragValue::new(&mut cfg.fall_limit)
                    .speed(0.25)
                    .prefix(tr("Сброс ниже Y = ")),
            );
            u.label(format!(
                "Высота ≈ {:.2} м   •   Время ≈ {:.2} с",
                cfg.jump.powi(2) / (2. * cfg.gravity),
                2. * cfg.jump / cfg.gravity
            ));
        } else {
            u.checkbox(&mut s.flat, tr("Ортографическая камера"));
        }
        u.add(e::Slider::new(&mut s.distance, 2.0..=100.).text(tr("Дистанция")));
        title(u, tr("МУЗЫКА"));
        files(u, &ed.files, &mut s.music, ".ogg");
        title(u, tr("УПРАВЛЕНИЕ"));
        u.label("ЛКМ    Выбор и перемещение\nСКМ    Орбита\nShift + СКМ    Панорама\nПКМ + WASD / QE    Полёт\nF          Фокус\nF5        Запуск сцены\nEsc      Возврат");
    }
}
pub(super) fn library(u: &mut e::Ui, ed: &mut Editor) {
    u.horizontal(|u| {
        u.label(R::new(tr("БИБЛИОТЕКА")).strong());
        u.separator();
        u.label(tr("Добавить в сцену"));
        u.separator();
        u.label("assets /");
        if tool(u, ico!(u, "Reload"), tr("Обновить ресурсы"), false, true) {
            ed.refresh()
        }
    });
    e::ScrollArea::horizontal().show(u, |u| {
        u.horizontal(|u| {
            let mut items = vec![
                (tr("Куб"), Shape::Box, ""),
                (tr("Спрайт"), Shape::Sprite, ""),
                (tr("Сфера"), Shape::Sphere, ""),
                (tr("Цилиндр"), Shape::Cylinder, ""),
                (tr("Свет"), Shape::Light, ""),
                (tr("Группа"), Shape::Group, ""),
            ];
            for f in &ed.files {
                if f.ends_with(".glb") {
                    items.push((f, Shape::Model, f))
                } else if f.ends_with(".png") {
                    items.push((f, Shape::Sprite, f))
                }
            }
            for (label, shape, file) in items {
                let (r, response) = u.allocate_exact_size(e::vec2(105., 79.), e::Sense::click());
                let p = u.painter_at(r);
                p.rect_filled(
                    r,
                    4.,
                    if response.hovered() {
                        C::from_rgb(56, 76, 89)
                    } else {
                        PANEL
                    },
                );
                let center = r.center() - e::vec2(0., 9.);
                let base = C::from_rgb(168, 185, 206);
                let pt = |x, y| center + e::vec2(x, y);
                match shape {
                    Shape::Sprite => {
                        p.rect_filled(
                            e::Rect::from_center_size(center, e::vec2(40., 31.)),
                            2.,
                            MINT,
                        );
                        p.circle_filled(pt(9., -7.), 5., C::WHITE);
                        p.add(e::Shape::convex_polygon(
                            vec![pt(-18., 13.), pt(-4., -7.), pt(15., 13.)],
                            BG,
                            e::Stroke::NONE,
                        ));
                    }
                    Shape::Box | Shape::Model => {
                        for (pts, col) in [
                            (
                                vec![pt(-19., -10.), pt(0., -18.), pt(19., -10.), pt(0., -2.)],
                                C::WHITE,
                            ),
                            (
                                vec![pt(-19., -10.), pt(0., -2.), pt(0., 19.), pt(-19., 11.)],
                                base,
                            ),
                            (
                                vec![pt(0., -2.), pt(19., -10.), pt(19., 11.), pt(0., 19.)],
                                DIM.gamma_multiply(0.7),
                            ),
                        ] {
                            p.add(e::Shape::convex_polygon(pts, col, e::Stroke::NONE));
                        }
                    }
                    Shape::Sphere => {
                        for i in 0..15 {
                            p.circle_filled(
                                pt(-0.4 * i as f32, -0.5 * i as f32),
                                19. - i as f32,
                                C::from_gray(107 + i * 9),
                            );
                        }
                    }
                    Shape::Cylinder => {
                        p.rect_filled(
                            e::Rect::from_center_size(center, e::vec2(32., 34.)),
                            6.,
                            base,
                        );
                        p.add(e::Shape::ellipse_filled(
                            pt(0., -12.),
                            e::vec2(16., 6.),
                            C::WHITE,
                        ));
                    }
                    Shape::Light => {
                        p.circle_filled(center, 10., C::GOLD);
                        for i in 0..8 {
                            let d = e::Vec2::angled(i as f32 * 0.7854);
                            p.line_segment([center + d * 14., center + d * 20.], (2., C::GOLD));
                        }
                    }
                    Shape::Group => {
                        for j in 0..3 {
                            p.rect_filled(
                                e::Rect::from_center_size(
                                    pt(0., j as f32 * 11. - 11.),
                                    e::vec2(34., 7.),
                                ),
                                2.,
                                base,
                            );
                        }
                    }
                }
                p.text(
                    r.center_bottom() - e::vec2(0., 12.),
                    e::Align2::CENTER_CENTER,
                    label,
                    e::FontId::proportional(13.),
                    C::WHITE,
                );
                if response.clicked() {
                    let s = &mut ed.p.scenes[ed.index];
                    let mut a = Actor::new(shape);
                    if s.actors.len() >= 4096 {
                        ed.info = tr("Лимит объектов").into();
                        continue;
                    }
                    if shape == Shape::Sprite {
                        a.tint = [255; 3];
                        s.flat = true;
                    }
                    a.file = file.into();
                    a.pos += ed.target;
                    a.name = format!("{} {}", label, s.actors.len() + 1);
                    ed.sel = Some(s.actors.len());
                    s.actors.push(a);
                }
            }
        });
    });
}
fn plan(u: &mut e::Ui, ed: &mut Editor) {
    let r = u.available_rect_before_wrap();
    let p = u.painter_at(r);
    let c = r.center();
    let preview = ed.preview();
    let s = preview.as_ref().unwrap_or(&ed.p.scenes[ed.index]);
    if r.width() < 1. || r.height() < 1. {
        return;
    }
    let side = s.platform.is_some();
    let scale = (r.width() / 21.).min(r.height() / if side { 10. } else { 14. }) / ed.zoom;
    let xy = |v: Vec3| e::vec2(v.x, if side { -v.y } else { v.z }) * scale;
    let from_screen = |x: f32, y: f32| {
        if side {
            Vec3::new(x, -y, 0.) / scale
        } else {
            Vec3::new(x, 0., y) / scale
        }
    };
    let pt = |v: Vec3| c + xy(v - ed.target);
    let [red, green, blue] = s.background;
    p.rect_filled(
        r,
        0.,
        if side {
            C::from_rgb(red, green, blue)
        } else {
            BG
        },
    );
    for i in -80..=80 {
        if !ed.grid {
            break;
        }
        let w = i as f32;
        let col = if side {
            C::from_white_alpha(if i % 5 == 0 { 34 } else { 12 })
        } else if i % 5 == 0 {
            C::from_gray(55)
        } else {
            C::from_gray(34)
        };
        let pos = pt(Vec3::splat(w));
        p.vline(pos.x, r.y_range(), (1., col));
        p.hline(r.x_range(), pos.y, (1., col));
    }
    let mouse = u.ctx().pointer_hover_pos().filter(|v| r.contains(*v));
    let mut hit = None;
    let mut order: Vec<_> = (0..s.actors.len()).collect();
    let depth = if side { 2 } else { 1 };
    order.sort_by(|&a, &b| s.world(a)[depth].total_cmp(&s.world(b)[depth]));
    if let Some(cfg) = s.platform {
        let y = pt(Vec3::Y * cfg.fall_limit).y;
        p.hline(r.x_range(), y, (1.5, C::LIGHT_RED));
        if ed.work.arcs {
            for (i, n) in s
                .actors
                .iter()
                .enumerate()
                .filter(|(_, n)| n.role == Role::Player && n.visible)
                .take(8)
            {
                let origin = s.world(i);
                for sign in [-1., 1.] {
                    for v in platform::trajectory(cfg, n.speed) {
                        let point = pt(origin + Vec3::new(v.x * sign, v.y, 0.));
                        p.circle_filled(point, 2., C::from_rgb(255, 202, 112));
                    }
                }
            }
        }
    }
    for i in order {
        let a = &s.actors[i];
        if !a.visible {
            continue;
        }
        let mid = pt(s.world(i));
        let size = xy(a.size).abs().max(e::vec2(6., 6.));
        let rect = e::Rect::from_center_size(mid, size);
        let [x, y, z] = a.tint;
        let color = C::from_rgb(x, y, z);
        let round = if matches!(a.shape, Shape::Sphere | Shape::Cylinder | Shape::Light) {
            100.
        } else {
            3.
        };
        p.rect_filled(
            rect.translate(e::vec2(2., 4.)),
            round,
            C::from_black_alpha(65),
        );
        p.rect_filled(rect, round, color);
        p.rect_stroke(
            rect,
            round,
            (1., C::from_white_alpha(55)),
            e::StrokeKind::Inside,
        );
        if a.role == Role::Pickup || a.role == Role::Exit {
            p.circle_stroke(mid, size.x * 0.68 + 3., (1.5, color));
        }
        if side && a.role == Role::OneWay {
            p.hline(rect.x_range(), rect.top(), (3., MINT));
        }
        if side && a.role == Role::Checkpoint {
            p.text(
                mid,
                e::Align2::CENTER_CENTER,
                "CP",
                e::FontId::proportional(17.),
                C::WHITE,
            );
        }
        if Some(i) == ed.sel {
            p.rect_stroke(rect.expand(5.), 2., (2., MINT), e::StrokeKind::Outside);
            for v in [
                rect.left_top(),
                rect.left_bottom(),
                rect.right_top(),
                rect.right_bottom(),
            ] {
                p.circle_filled(v, 3., C::WHITE);
            }
        }
        if matches!(a.role, Role::Player | Role::Exit) || Some(i) == ed.sel {
            p.text(
                mid + e::vec2(0., size.y * 0.5 + 17.),
                e::Align2::CENTER_CENTER,
                &a.name,
                e::FontId::proportional(14.),
                C::WHITE,
            );
        }
        if mouse.is_some_and(|m| rect.contains(m)) {
            hit = Some(i)
        }
    }
    if let Some(m) = mouse.filter(|_| preview.is_none()) {
        let world = ed.target + from_screen(m.x - c.x, m.y - c.y);
        let (click, held, moved, scroll) = u.input(|i| {
            (
                i.pointer.primary_pressed(),
                i.pointer.primary_down(),
                i.pointer.delta(),
                i.smooth_scroll_delta.y,
            )
        });
        ed.zoom = (ed.zoom * (-scroll * 0.002).exp()).clamp(0.25, 4.);
        let pan = u.input(|i| i.pointer.middle_down());
        if side && ed.work.brush {
            let end = (world * 2.).round() * 0.5;
            if click {
                ed.work.stroke = Some(end);
            }
            if let Some(start) = ed.work.stroke {
                let node = platform::block(start, end);
                let rect = e::Rect::from_center_size(pt(node.pos), xy(node.size).abs());
                p.rect_filled(rect, 3., C::from_rgba_unmultiplied(98, 198, 255, 90));
                p.rect_stroke(rect, 3., (2., MINT), e::StrokeKind::Inside);
                p.text(
                    rect.center(),
                    e::Align2::CENTER_CENTER,
                    format!("{} × {}", node.size.x, node.size.y),
                    e::FontId::monospace(13.),
                    C::WHITE,
                );
                if !held && s.actors.len() >= 4096 {
                    ed.info = tr("Лимит объектов").into();
                }
                if !held && s.actors.len() < 4096 {
                    ed.sel = Some(s.actors.len());
                    ed.p.scenes[ed.index].actors.push(node);
                }
            }
        } else {
            if click {
                ed.sel = hit;
                if let Some(i) = hit
                    && ed.work.mode != workbench::Mode::Select
                {
                    let start = if ed.work.mode == workbench::Mode::Scale {
                        Vec3::X * m.x
                    } else {
                        s.actors[i].pos - world
                    };
                    ed.drag = Some((ed.p.clone(), start));
                }
            }
            if held
                && moved != e::Vec2::ZERO
                && let (Some(i), Some((initial, delta))) = (ed.sel, &ed.drag)
            {
                if ed.work.mode == workbench::Mode::Scale {
                    ed.work.mode.drag(
                        &mut ed.p.scenes[ed.index].actors[i],
                        &initial.scenes[ed.index].actors[i],
                        m.x - delta.x,
                        ed.snap,
                    );
                } else {
                    ed.p.scenes[ed.index].actors[i].pos = workbench::move_position(
                        initial.scenes[ed.index].actors[i].pos,
                        world + *delta,
                        side,
                        ed.work.move_axis,
                        ed.snap.then_some(ed.work.snap_step),
                    );
                }
            }
        }
        if pan {
            ed.target -= from_screen(moved.x, moved.y);
        }
    }
    if !u.input(|i| i.pointer.primary_down()) {
        ed.work.stroke = None;
    }
    if !u.input(|i| i.pointer.primary_down())
        && let Some((old, _)) = ed.drag.take()
    {
        ed.remember(old, ed.index)
    }
    p.text(
        r.left_top() + e::vec2(16., 13.),
        e::Align2::LEFT_TOP,
        if side {
            "2D   /   XY     •     1 м"
        } else {
            "ПЛАН   /   XZ     •     1 м"
        },
        e::FontId::monospace(12.),
        DIM,
    );
}

fn hierarchy(u: &mut e::Ui, ed: &mut Editor) {
    u.horizontal(|u| {
        u.add(ico!(u, "PackedScene"));
        u.strong(tr("Сцена"));
        if u.add(e::Button::image(ico!(u, "Add")))
            .on_hover_text(tr("Добавить дочерний узел   Ctrl+A"))
            .clicked()
        {
            ed.work.add = Some(picker::Picker::open(&ed.dir));
        }
        if tool(
            u,
            ico!(u, "Signals"),
            tr("Сигналы выбранного узла"),
            ed.work.tab == 3 && !ed.work.code,
            true,
        ) {
            ed.work.code = false;
            ed.work.tab = 3;
            ed.work.hide_bottom = false;
        }
    });
    u.separator();
    u.add(
        e::TextEdit::singleline(&mut ed.search)
            .hint_text(tr("Фильтр по имени"))
            .desired_width(f32::INFINITY),
    );
    if u.add(
        e::Button::image_and_text(ico!(u, "Node"), &ed.scene().name).selected(ed.sel.is_none()),
    )
    .clicked()
    {
        ed.sel = None
    }
    let s = &ed.p.scenes[ed.index];
    let mut visibility = None;
    let mut order = vec![vec![]; s.actors.len() + 1];
    for (i, a) in s.actors.iter().enumerate() {
        order[a.parent.map_or(0, |p| p + 1)].push(i)
    }
    let mut stack: Vec<_> = order[0].iter().rev().map(|&i| (i, 0)).collect();
    let tree = e::ScrollArea::vertical()
        .auto_shrink([false, false])
        .max_height(u.available_height().max(0.))
        .id_salt("tree")
        .show(u, |u| {
            while let Some((i, depth)) = stack.pop() {
                let id = s.actors[i].id;
                let folded = ed.work.collapsed.contains(&id);
                if !folded || !ed.search.is_empty() {
                    stack.extend(order[i + 1].iter().rev().map(|&j| (j, depth + 1)));
                }
                let a = &s.actors[i];
                if !a.name.to_lowercase().contains(&ed.search.to_lowercase()) {
                    continue;
                }
                let mut visible = a.visible;
                u.push_id(id, |u| {
                    u.horizontal(|u| {
                        u.add_space((depth.min(6) * 10) as f32);
                        if !order[i + 1].is_empty()
                            && u.add(
                                e::Button::image(if folded {
                                    ico!(u, "GuiTreeArrowRight")
                                } else {
                                    ico!(u, "GuiTreeArrowDown")
                                })
                                .frame(false),
                            )
                            .clicked()
                        {
                            if folded {
                                ed.work.collapsed.remove(&id);
                            } else {
                                ed.work.collapsed.insert(id);
                            }
                        }
                        let pic = picker::picture(u, a.shape, a.role, s.platform.is_some());
                        let r = u.add(
                            e::Button::image_and_text(pic, &a.name)
                                .selected(ed.sel == Some(i))
                                .frame_when_inactive(ed.sel == Some(i)),
                        );
                        if r.clicked() {
                            ed.sel = Some(i)
                        }
                        if r.double_clicked() {
                            ed.target = s.world(i)
                        }
                        u.with_layout(e::Layout::right_to_left(e::Align::Center), |u| {
                            if u.add(
                                e::Button::image(if visible {
                                    ico!(u, "GuiVisibilityVisible")
                                } else {
                                    ico!(u, "GuiVisibilityHidden")
                                })
                                .frame(false),
                            )
                            .on_hover_text(tr("Активность узла в проекте"))
                            .clicked()
                            {
                                visible = !visible;
                            }
                            if !a.script.is_empty()
                                && u.add(e::Button::image(ico!(u, "Script")).frame(false))
                                    .clicked()
                            {
                                ed.sel = Some(i);
                                ed.work.code = true;
                            }
                        });
                    })
                });
                if visible != a.visible {
                    visibility = Some((i, visible));
                }
            }
        });
    if *TREE_SCROLL_SMOKE.get_or_init(|| std::env::var_os("RILL_TREE_SCROLL_SMOKE").is_some()) {
        let scale = u.ctx().pixels_per_point();
        let visible = tree.inner_rect.intersect(u.clip_rect());
        if visible.width() > 0. && visible.height() > 0. {
            let at = visible.center();
            let x = (at.x * scale).round() as i32;
            let y = (at.y * scale).round() as i32;
            let scroll = (tree.state.offset.y * scale).round() as i32;
            let view = (visible.height() * scale).round() as i32;
            let content = (tree.content_size.y * scale).round() as i32;
            let ms = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis();
            eprintln!(
                "RILL_TREE_SCROLL_SMOKE: ms={ms} x={x} y={y} offset={scroll} view={view} content={content}"
            );
        }
    }
    if let Some((i, v)) = visibility {
        ed.p.scenes[ed.index].actors[i].visible = v;
    }
}

fn asset_list(u: &mut e::Ui, ed: &mut Editor) {
    u.horizontal(|u| {
        u.add(ico!(u, "Filesystem"));
        u.strong(tr("Файловая система"));
        if tool(
            u,
            ico!(u, "Reload"),
            tr("Обновить список файлов"),
            false,
            true,
        ) {
            ed.refresh();
        }
    });
    u.add(e::TextEdit::singleline(&mut ed.work.file_filter).hint_text(tr("Поиск файлов")));
    u.horizontal(|u| {
        u.add(ico!(u, "Folder"));
        u.label("res://assets/");
    });
    e::ScrollArea::vertical().id_salt("files").show(u, |u| {
        let query = ed.work.file_filter.to_lowercase();
        for f in ed
            .files
            .iter()
            .filter(|f| f.to_lowercase().contains(&query))
        {
            if u.add(
                e::Button::image_and_text(
                    if f.ends_with(".png") {
                        ico!(u, "Sprite2D")
                    } else if f.ends_with(".glb") {
                        ico!(u, "MeshInstance3D")
                    } else {
                        ico!(u, "File")
                    },
                    f,
                )
                .frame(false),
            )
            .on_hover_text(tr("Добавить на сцену или выбрать музыку"))
            .clicked()
            {
                let scene = &mut ed.p.scenes[ed.index];
                if f.ends_with(".ogg") {
                    scene.music = f.clone();
                } else if scene.actors.len() < 4096 && (f.ends_with(".glb") || f.ends_with(".png"))
                {
                    let mut n = Actor::new(if f.ends_with(".glb") {
                        Shape::Model
                    } else {
                        Shape::Sprite
                    });
                    n.name = f.clone();
                    n.file = f.clone();
                    n.pos += ed.target;
                    n.tint = [255; 3];
                    ed.sel = Some(scene.actors.len());
                    scene.actors.push(n);
                }
            }
        }
        if ed.files.is_empty() {
            u.colored_label(DIM, tr("Папка ресурсов пуста"));
        }
    });
}

fn pane_icon(u: &e::Ui, kind: workbench::PaneKind) -> e::Image<'static> {
    use workbench::PaneKind;
    match kind {
        PaneKind::Hierarchy => ico!(u, "PackedScene"),
        PaneKind::Properties => ico!(u, "EditorInspector"),
        PaneKind::Assets => ico!(u, "Filesystem"),
    }
}

fn pane_header(u: &mut e::Ui, ed: &mut Editor, primary: bool) {
    use workbench::PaneKind;
    let original = ed.work.pane_kind(primary);
    let mut kind = original;
    e::Frame::new()
        .fill(BG)
        .inner_margin(3)
        .corner_radius(4)
        .show(u, |u| {
            u.horizontal(|u| {
                u.add(pane_icon(u, kind));
                e::ComboBox::from_id_salt(("pane_type", primary))
                    .selected_text(kind.label())
                    .width((u.available_width() - 34.).max(60.))
                    .show_ui(u, |u| {
                        for choice in PaneKind::ALL {
                            u.selectable_value(&mut kind, choice, choice.label());
                        }
                    });
                if kind != original {
                    ed.work.set_pane_kind(primary, kind);
                }
                u.menu_button("⋮", |u| pane_menu(u, ed, primary));
            });
        });
    u.add_space(3.);
}

fn pane_menu(u: &mut e::Ui, ed: &mut Editor, primary: bool) {
    if u.button(tr("Разделить по вертикали")).clicked() {
        ed.work.set_stacked(true);
        ed.work.hide_tree = false;
        ed.work.hide_inspector = false;
        u.close();
    }
    if u.button(tr("Разделить по горизонтали")).clicked() {
        ed.work.set_stacked(false);
        ed.work.hide_tree = false;
        ed.work.hide_inspector = false;
        u.close();
    }
    if u.button(tr("Поменять панели местами")).clicked() {
        ed.work.swap_panes();
        u.close();
    }
    if u.button(tr("Закрыть панель")).clicked() {
        if primary {
            ed.work.hide_tree = true;
        } else {
            ed.work.hide_inspector = true;
        }
        u.close();
    }
}

fn side_content(u: &mut e::Ui, ed: &mut Editor, primary: bool) {
    use workbench::PaneKind;
    u.push_id(("side_content", primary), |u| {
        pane_header(u, ed, primary);
        match ed.work.pane_kind(primary) {
            PaneKind::Hierarchy => hierarchy(u, ed),
            PaneKind::Properties => {
                e::ScrollArea::vertical()
                    .id_salt("props")
                    .show(u, |u| inspector(u, ed));
            }
            PaneKind::Assets => asset_list(u, ed),
        }
    });
}

pub(crate) fn asset_browser(u: &mut e::Ui, ed: &mut Editor) {
    u.horizontal_wrapped(|u| {
        u.add(ico!(u, "BevySource"));
        u.label("assets");
        u.add(ico!(u, "BevyDirectory"));
        u.label("/");
        if tool(
            u,
            ico!(u, "Reload"),
            tr("Обновить список файлов"),
            false,
            true,
        ) {
            ed.refresh();
        }
        u.add(
            e::TextEdit::singleline(&mut ed.work.file_filter)
                .hint_text(tr("Поиск файлов"))
                .desired_width(150.),
        );
    });
    u.horizontal_wrapped(|u| {
        u.add(
            e::TextEdit::singleline(&mut ed.work.asset_source)
                .hint_text(tr("Путь к файлу"))
                .desired_width(200.),
        );
        if u.add_enabled(
            !ed.work.asset_source.trim().is_empty() && !ed.dir.as_os_str().is_empty(),
            e::Button::new(tr("Импортировать")),
        )
        .clicked()
        {
            let source = PathBuf::from(ed.work.asset_source.trim());
            match import_asset(&source, &ed.dir) {
                Ok(name) => {
                    ed.work.selected_asset = Some(name);
                    ed.work.asset_source.clear();
                    ed.work.file_filter.clear();
                    ed.work.asset_filter = workbench::AssetFilter::All;
                    ed.info = tr("Готово").into();
                    ed.refresh();
                }
                Err(message) => ed.info = message,
            }
        }
    });
    u.horizontal_wrapped(|u| {
        use workbench::AssetFilter;
        for (filter, name) in [
            (AssetFilter::All, tr("Все ресурсы")),
            (AssetFilter::Model, "GLB"),
            (AssetFilter::Image, "PNG"),
            (AssetFilter::Audio, "OGG"),
        ] {
            u.selectable_value(&mut ed.work.asset_filter, filter, name);
        }
        u.checkbox(&mut ed.work.asset_descending, "Z–A");
        u.checkbox(&mut ed.work.asset_list_view, tr("Список"));
    });
    u.separator();
    let query = ed.work.file_filter.to_lowercase();
    let mut visible: Vec<String> = ed
        .files
        .iter()
        .filter(|f| ed.work.asset_filter.matches(f) && f.to_lowercase().contains(&query))
        .cloned()
        .collect();
    visible.sort_by_key(|name| name.to_lowercase());
    if ed.work.asset_descending {
        visible.reverse();
    }
    u.weak(format!("{} / {}", visible.len(), ed.files.len()));
    let mut add = None;
    if let Some(file) = ed
        .work
        .selected_asset
        .as_ref()
        .filter(|f| visible.contains(f))
        .cloned()
    {
        if ed
            .work
            .asset_details
            .as_ref()
            .is_none_or(|(name, _)| name != &file)
        {
            ed.work.asset_clip = None;
            ed.work.asset_details = Some((file.clone(), asset_info::inspect(&ed.dir, &file)));
        }
        u.horizontal_wrapped(|u| {
            u.strong(&file);
            u.weak(format!(
                "{}: {}",
                tr("Использований"),
                asset_info::usage(&ed.p, &file)
            ));
            if let Some((_, result)) = &ed.work.asset_details {
                match result {
                    Ok(info) => {
                        u.weak(format!("{:.1} KiB", info.bytes as f64 / 1024.));
                        match &info.details {
                            asset_info::Details::Image { width, height } => {
                                u.label(format!("{width} × {height}"));
                            }
                            asset_info::Details::Model { clips } => {
                                let label = format!("{}: {}", tr("Анимация"), clips.len());
                                u.label(label).on_hover_text(clips.join("\n"));
                                if !clips.is_empty() {
                                    e::ComboBox::from_id_salt("asset_initial_clip")
                                        .selected_text(
                                            ed.work
                                                .asset_clip
                                                .and_then(|i| clips.get(i))
                                                .map_or(tr("Нет"), String::as_str),
                                        )
                                        .show_ui(u, |u| {
                                            u.selectable_value(
                                                &mut ed.work.asset_clip,
                                                None,
                                                tr("Нет"),
                                            );
                                            for (i, clip) in clips.iter().enumerate() {
                                                u.selectable_value(
                                                    &mut ed.work.asset_clip,
                                                    Some(i),
                                                    clip,
                                                );
                                            }
                                        });
                                }
                            }
                            asset_info::Details::Audio => {
                                u.label("OGG");
                            }
                        }
                    }
                    Err(message) => {
                        u.weak(message);
                    }
                }
            }
            if u.button(tr("Добавить в сцену")).clicked() {
                add = Some(file.clone());
            }
        });
    }
    e::ScrollArea::vertical()
        .max_height(u.available_height().max(80.))
        .show(u, |u| {
            if ed.work.asset_list_view {
                for file in &visible {
                    let response = u.add(
                        e::Button::image_and_text(ico!(u, "BevyFile"), file)
                            .selected(ed.work.selected_asset.as_deref() == Some(file.as_str())),
                    );
                    if response.clicked() {
                        ed.work.selected_asset = Some(file.clone());
                    }
                    if response.double_clicked() {
                        add = Some(file.clone());
                    }
                }
            } else {
                u.horizontal_wrapped(|u| {
                    for file in &visible {
                        u.vertical(|u| {
                            u.set_width(104.);
                            let pic = ico!(u, "BevyFile");
                            let selected = ed.work.selected_asset.as_deref() == Some(file.as_str());
                            let response = u.add(
                                e::Button::image(pic.fit_to_exact_size(e::vec2(38., 38.)))
                                    .min_size(e::vec2(96., 54.))
                                    .selected(selected),
                            );
                            if response.clicked() {
                                ed.work.selected_asset = Some(file.clone());
                            }
                            if response.double_clicked() {
                                add = Some(file.clone());
                            }
                            response.context_menu(|u| {
                                if u.button(tr("Добавить в сцену")).clicked() {
                                    add = Some(file.clone());
                                    u.close();
                                }
                            });
                            u.add(e::Label::new(file).truncate()).on_hover_text(file);
                        });
                    }
                });
            }
            if visible.is_empty() {
                u.weak(tr("Нет совпадений"));
            }
        });
    if let Some(file) = add {
        let scene = &mut ed.p.scenes[ed.index];
        if file.ends_with(".ogg") {
            scene.music = file;
        } else if scene.actors.len() < 4096 && asset(&file) {
            let mut node = Actor::new(if file.ends_with(".glb") {
                Shape::Model
            } else {
                Shape::Sprite
            });
            if node.shape == Shape::Model
                && ed.work.selected_asset.as_deref() == Some(file.as_str())
                && let Some(clip) = ed.work.asset_clip
                && let Some((name, Ok(info))) = &ed.work.asset_details
                && name == &file
                && let asset_info::Details::Model { clips } = &info.details
                && clip < clips.len()
            {
                node.model_animation = Some(clip);
            }
            node.name = file.clone();
            node.file = file;
            node.pos += ed.target;
            node.tint = [255; 3];
            ed.sel = Some(scene.actors.len());
            scene.actors.push(node);
        }
    }
}

static TREE_SCROLL_SMOKE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
static INSPECTOR_SMOKE: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
static QUIT_SMOKE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

// Instrumentation only: input still enters through the real egui button.
fn trace_quit_pointer(ctx: &e::Context, quit: &e::Response) {
    let hovered = quit.hovered();
    let id = e::Id::new("native-quit-smoke-hover");
    let changed = ctx.data_mut(|data| {
        let changed = data.get_temp::<bool>(id) != Some(hovered);
        data.insert_temp(id, hovered);
        changed
    });
    let edge = ctx.input(|i| i.pointer.any_pressed() || i.pointer.any_released());
    if changed || edge {
        eprintln!(
            "RILL_NATIVE_WINDOW_SMOKE: quit hovered={hovered} down={} clicked={}",
            ctx.input(|i| i.pointer.primary_down()),
            quit.clicked()
        );
    }
}

pub fn draw(ctx: &e::Context, ed: &mut Editor) -> bool {
    locale::ensure_fonts(ctx);
    if !ed.styled {
        ctx.set_visuals(theme::visuals());
        ed.styled = true;
    }
    let mut root = e::Ui::new(
        ctx.clone(),
        "rill".into(),
        e::UiBuilder::new()
            .layer_id(e::LayerId::background())
            .max_rect(ctx.content_rect()),
    );
    let editing_nodes = ed.work.add.is_some()
        || ed.work.palette.open
        || ed.manager
        || ctx.input(|i| i.pointer.secondary_down());
    let key =
        |k| !editing_nodes && !ctx.egui_wants_keyboard_input() && ctx.input(|i| i.key_pressed(k));
    use e::Key;
    if let Some(r) = &mut ed.run {
        let mut stop = key(Key::Escape);
        let mut restart = key(Key::R);
        e::Area::new("hud".into())
            .anchor(e::Align2::CENTER_TOP, [0., 12.])
            .show(ctx, |u| {
                dock(BG).show(u, |u| {
                    u.horizontal(|u| {
                        u.label(&r.scene.name);
                        u.separator();
                        u.colored_label(
                            MINT,
                            format!(
                                "{} / {}",
                                r.score,
                                r.original
                                    .actors
                                    .iter()
                                    .filter(|a| a.visible && a.role == Role::Pickup)
                                    .count()
                            ),
                        );
                        if !ed.standalone {
                            if r.scripts.errors > 0 {
                                u.colored_label(C::LIGHT_RED, tr("Ошибка кода • Пауза"));
                            }
                            u.label(format!("{:.2} с    •    {} событий", r.time, r.events));
                            if r.paused
                                && tool(u, ico!(u, "DebugStep"), tr("Шаг симуляции"), false, true)
                            {
                                r.paused = false;
                                r.tick(&ed.p, Vec3::ZERO);
                                r.paused = true;
                                ed.revision += 1;
                            }
                        }
                        if r.won {
                            u.heading(tr("Готово!"));
                        }
                        if u.add(e::Button::image_and_text(
                            if r.paused {
                                ico!(u, "Play")
                            } else {
                                ico!(u, "Pause")
                            },
                            if r.paused {
                                tr("Продолжить")
                            } else {
                                tr("Пауза")
                            },
                        ))
                        .clicked()
                        {
                            r.paused = !r.paused
                        }
                        restart |= u
                            .add(e::Button::image_and_text(ico!(u, "Reload"), tr("Заново")))
                            .on_hover_text("R")
                            .clicked();
                        let quit = u.add(e::Button::image_and_text(
                            ico!(u, "Stop"),
                            if ed.standalone {
                                tr("Выход")
                            } else {
                                tr("Стоп  Esc")
                            },
                        ));
                        if ed.standalone
                            && *QUIT_SMOKE.get_or_init(|| {
                                std::env::var_os("RILL_NATIVE_WINDOW_SMOKE").is_some()
                            })
                        {
                            trace_quit_pointer(ctx, &quit);
                        }
                        stop |= quit.clicked();
                    });
                });
            });
        if !r.scripts.hint.is_empty() {
            e::Area::new("hint".into())
                .anchor(e::Align2::CENTER_BOTTOM, [0., -38.])
                .show(ctx, |u| {
                    dock(BG).show(u, |u| {
                        u.heading(&r.scripts.hint);
                    });
                });
        }
        if r.paused && !ed.standalone {
            e::Window::new(tr("Состояние симуляции"))
                .default_width(430.)
                .show(ctx, |u| {
                    if r.scene.platform.is_some() {
                        for (i, n) in r
                            .scene
                            .actors
                            .iter()
                            .enumerate()
                            .filter(|(_, n)| n.role == Role::Player)
                            .take(4)
                        {
                            let m = r.motion[i];
                            u.colored_label(
                                MINT,
                                format!(
                                    "{}  ·  {}  ·  Vy {:.2} м/с",
                                    n.name,
                                    if m.grounded {
                                        tr("на земле")
                                    } else {
                                        tr("в воздухе")
                                    },
                                    m.velocity
                                ),
                            );
                            if let Some(v) = m.checkpoint {
                                u.label(format!("Чекпоинт   X {:.1}   Y {:.1}", v.x, v.y));
                            }
                        }
                    }
                    if r.scene.actors.iter().any(|a| !a.script.is_empty()) || r.scripts.errors > 0 {
                        script_ui::debug(u, r, &mut ed.work.debug);
                    }
                    e::ScrollArea::vertical().max_height(160.).show(u, |u| {
                        for (id, a) in r.scene.actors.iter().enumerate() {
                            let v = r.scene.world(id);
                            u.monospace(format!(
                                "{:02}  {:16}   {:6.2} {:6.2} {:6.2}   {}",
                                id + 1,
                                a.name,
                                v.x,
                                v.y,
                                v.z,
                                if a.visible { "ON" } else { "OFF" }
                            ));
                        }
                    });
                });
        }
        if stop {
            if ed.standalone {
                return true;
            }
            ed.run = None;
            ed.revision += 1;
        } else if restart {
            ed.play()
        }
        return false;
    }
    let ctrl = ctx.input(|i| i.modifiers.command);
    use command_palette::Action;
    if !ed.manager
        && ed.work.add.is_none()
        && ctx.input(|i| i.modifiers.command && i.modifiers.shift && i.key_pressed(Key::P))
    {
        ed.work.palette.toggle();
    }
    let action = command_palette::draw(ctx, &mut ed.work.palette);
    if let Some(Action::Workspace(workspace)) = action {
        ed.switch_workspace(workspace);
    }
    if action == Some(Action::ToggleGrid) {
        ed.grid = !ed.grid;
    }
    if action == Some(Action::ToggleSnap) {
        ed.snap = !ed.snap;
    }
    if action == Some(Action::ResetLayout) {
        ed.work.reset_layout();
    }
    if ctrl && !ed.manager && !ctx.input(|i| i.modifiers.shift || i.modifiers.alt) {
        for (workspace, shortcut) in workbench::Workspace::ALL.into_iter().zip([
            Key::Num1,
            Key::Num2,
            Key::Num3,
            Key::Num4,
            Key::Num5,
        ]) {
            if key(shortcut) {
                ed.switch_workspace(workspace);
            }
        }
    }
    if action == Some(Action::AddNode) || (ctrl && !ed.manager && key(Key::A)) {
        ed.work.add = Some(picker::Picker::open(&ed.dir));
    }
    let mut paused_start = false;
    let mut play =
        action == Some(Action::Play) || (!editing_nodes && ctx.input(|i| i.key_pressed(Key::F5)));
    let mut save = action == Some(Action::Save)
        || (!editing_nodes && ctrl && ctx.input(|i| i.key_pressed(Key::S)));
    let mut undo = ctrl && key(Key::Z);
    let mut redo = ctrl && key(Key::Y);
    let shift = ctx.input(|i| i.modifiers.shift);
    let mut copy = ctrl && !shift && key(Key::D);
    let mut copy_subtree = ctrl && shift && key(Key::D);
    let mut remove = key(Key::Delete);
    if action == Some(Action::FocusMode) || key(Key::F11) {
        ed.work.focus_mode = !ed.work.focus_mode;
    }
    let mut focus = action == Some(Action::FocusSelection) || key(Key::F);
    let mut export = false;
    let narrow = ctx.content_rect().width() < 850.;
    let bar = || e::Frame::new().fill(BG).inner_margin(3);
    e::Panel::top("top").frame(bar()).show(&mut root, |u| {
        u.horizontal_wrapped(|u| {
            u.add(logo(u).fit_to_exact_size(e::vec2(24., 24.)))
                .on_hover_text("Bevy Editor · Unofficial edition · Powered by Bevy");
            u.menu_button(tr("Файл"), |u| {
                if u.button(tr("Сохранить    Ctrl+S")).clicked() {
                    save = true;
                    u.close();
                }
                if u.button(tr("Свойства мира")).clicked() {
                    ed.work.compact_panel = 2;
                    ed.work.focus_mode = false;
                    ed.work.hide_inspector = false;
                    ed.work
                        .set_pane_kind(false, workbench::PaneKind::Properties);
                    ed.sel = None;
                    ed.work.code = false;
                    u.close();
                }
                u.separator();
                if u.button(tr("Менеджер проектов")).clicked() {
                    if let Err(msg) = launcher::spawn(None) {
                        ed.info = msg;
                    }
                    u.close();
                }
                if u.button(tr("Импорт Godot")).clicked() {
                    ed.work.code = false;
                    ed.work.tab = 5;
                    ed.work.hide_bottom = false;
                    ed.work.focus_mode = false;
                    u.close();
                }
            });
            u.menu_button(tr("Проект"), |u| {
                if u.add(e::Button::image_and_text(
                    ico!(u, "EditorInspector"),
                    tr("Настройки проекта"),
                ))
                .clicked()
                {
                    ed.manager = true;
                    u.close();
                }
                if u.add(e::Button::image_and_text(
                    ico!(u, "ProjectList"),
                    tr("Менеджер проектов"),
                ))
                .clicked()
                {
                    if let Err(msg) = launcher::spawn(None) {
                        ed.info = msg;
                    }
                    u.close();
                }
                if ed.dir.join(".recovery/project.json").is_file()
                    && u.add(e::Button::image_and_text(
                        ico!(u, "History"),
                        tr("Восстановить резервную копию текущего проекта"),
                    ))
                    .clicked()
                {
                    match Project::load(&ed.dir.join(".recovery")) {
                        Ok(p) => {
                            let old = std::mem::replace(&mut ed.p, p);
                            ed.remember(old, ed.index);
                            ed.sel = None;
                            ed.index = ed.p.start;
                            ed.revision += 1;
                            ed.info = tr("Черновик восстановлен. Ctrl+Z отменяет").into();
                        }
                        Err(msg) => ed.info = msg,
                    }
                    u.close();
                }
            });
            u.menu_button(tr("Правка"), |u| {
                if u.add_enabled(!ed.undo.is_empty(), e::Button::new(tr("Отмена    Ctrl+Z")))
                    .clicked()
                {
                    undo = true;
                    u.close();
                }
                if u.add_enabled(!ed.redo.is_empty(), e::Button::new(tr("Повтор    Ctrl+Y")))
                    .clicked()
                {
                    redo = true;
                    u.close();
                }
            });
            u.menu_button(tr("Сборка"), |u| {
                if u.button(tr("Запустить    F5")).clicked() {
                    play = true;
                    u.close();
                }
                if u.button(tr("Экспорт игры")).clicked() {
                    export = true;
                    u.close();
                }
            });
            u.menu_button(tr("Окно"), |u| {
                if u.button(tr("Палитра команд")).clicked() {
                    ed.work.palette.toggle();
                    u.close();
                }
                super::locale::selector(u);
                let mut stacked = ed.work.stacked();
                if u.checkbox(&mut stacked, tr("Вертикальная раскладка"))
                    .changed()
                {
                    ed.work.set_stacked(stacked);
                }
                u.checkbox(&mut ed.work.hide_tree, tr("Скрыть дерево"));
                u.checkbox(&mut ed.work.hide_inspector, tr("Скрыть инспектор"));
                u.checkbox(&mut ed.work.swap_docks, tr("Поменять панели местами"));
                u.checkbox(&mut ed.work.hide_bottom, tr("Скрыть нижнюю панель"));
                if u.button(tr("Сбросить панели")).clicked() {
                    ed.work.reset_layout();
                    u.close();
                }
                if u.button(tr("Сбросить все рабочие пространства")).clicked()
                {
                    ed.work.reset_all_layouts();
                    u.close();
                }
            });
            u.menu_button(tr("Помощь"), |u| {
                u.label(concat!("Bevy Editor ", env!("CARGO_PKG_VERSION")));
                u.weak("Unofficial edition · Powered by Bevy");
                u.hyperlink_to(
                    "Bevy Editor documentation",
                    "https://github.com/Kuyrkchu/bevy-editor",
                );
                u.hyperlink_to("Bevy Engine", "https://bevy.org");
            });
            if !narrow && !ed.work.focus_mode {
                u.separator();
                workbench::workspaces(u, ed);
            }
            u.with_layout(e::Layout::right_to_left(e::Align::Center), |u| {
                u.add(
                    e::Label::new(if ed.p == ed.saved {
                        ed.p.title.clone()
                    } else {
                        format!("{} *", ed.p.title)
                    })
                    .truncate(),
                );
            });
        });
    });
    e::Panel::top("viewport_toolbar")
        .frame(bar())
        .show(&mut root, |u| {
            u.horizontal_wrapped(|u| {
                for (pic, label, mode) in [
                    (
                        ico!(u, "2D"),
                        if ed.scene().platform.is_some() {
                            "2D · XY"
                        } else {
                            tr("2D · План")
                        },
                        0,
                    ),
                    (ico!(u, "3D"), "3D", 1),
                    (ico!(u, "Script"), tr("Скрипт"), 2),
                ] {
                    let active = if ed.work.code {
                        2
                    } else if ed.plan {
                        0
                    } else {
                        1
                    };
                    let button = if narrow {
                        e::Button::image(pic)
                    } else {
                        e::Button::image_and_text(pic, label)
                    };
                    if u.add(button.selected(active == mode))
                        .on_hover_text(label)
                        .clicked()
                    {
                        ed.work.code = mode == 2;
                        if mode != 2 {
                            ed.plan = mode == 0;
                        }
                        ed.work.animate = false;
                        ed.work.scrub = false;
                    }
                }
                u.with_layout(e::Layout::right_to_left(e::Align::Center), |u| {
                    if tool(
                        u,
                        ico!(u, "DistractionFree"),
                        tr("Скрыть или вернуть панели   F11"),
                        ed.work.focus_mode,
                        true,
                    ) {
                        ed.work.focus_mode = !ed.work.focus_mode;
                    }
                    paused_start = tool(u, ico!(u, "Pause"), tr("Запустить на паузе"), false, true);
                    play |= paused_start;
                    play |= u
                        .add(
                            e::Button::image_and_text(ico!(u, "Play"), "F5")
                                .fill(C::from_rgb(28, 114, 74)),
                        )
                        .on_hover_text(tr("Запустить текущую сцену"))
                        .clicked();
                    save |= u
                        .add(e::Button::image(ico!(u, "Save")))
                        .on_hover_text(tr("Сохранить проект"))
                        .clicked();
                    if !narrow {
                        e::ComboBox::from_id_salt("dock_layout")
                            .selected_text(tr("Раскладка"))
                            .show_ui(u, |u| {
                                for (name, stack, right) in [
                                    ("Bevy", true, true),
                                    ("Классическая", false, false),
                                    ("Слева", true, false),
                                ] {
                                    if u.selectable_label(
                                        ed.work.stacked() == stack && ed.work.swap_docks == right,
                                        tr(name),
                                    )
                                    .clicked()
                                    {
                                        ed.work.set_stacked(stack);
                                        ed.work.swap_docks = right;
                                        ed.work.hide_inspector = false;
                                        ed.work.hide_tree = false;
                                        ed.work.hide_bottom = !stack;
                                        ed.work.set_pane_kind(true, workbench::PaneKind::Hierarchy);
                                        ed.work
                                            .set_pane_kind(false, workbench::PaneKind::Properties);
                                    }
                                }
                            });
                    }
                });
            });
        });
    if narrow && !ed.work.focus_mode {
        e::Panel::top("workspaces")
            .frame(bar())
            .show(&mut root, |u| {
                u.horizontal_wrapped(|u| workbench::workspaces(u, ed));
            });
    }
    if undo || redo {
        ed.history(undo);
        ed.editing = None
    }
    let before = ed.p.clone();
    let idx = ed.index;

    e::Panel::bottom("status")
        .frame(dock(BG))
        .show(&mut root, |u| {
            u.horizontal(|u| {
                u.colored_label(DIM, concat!("Bevy Editor ", env!("CARGO_PKG_VERSION")));
                u.add(bevy_logo(u));
                u.label("Unofficial edition");
                u.separator();
                u.label(&ed.info);
            });
        });
    if narrow && !ed.work.focus_mode {
        e::Panel::top("compact")
            .frame(dock(PANEL))
            .show(&mut root, |u| {
                u.horizontal(|u| {
                    for (id, pic, label) in [
                        (1, ico!(u, "PackedScene"), tr("Сцена")),
                        (2, ico!(u, "EditorInspector"), tr("Инспектор")),
                    ] {
                        if u.add(
                            e::Button::image_and_text(pic, label)
                                .selected(ed.work.compact_panel == id),
                        )
                        .clicked()
                        {
                            ed.work.compact_panel =
                                if ed.work.compact_panel == id { 0 } else { id };
                        }
                    }
                    if tool(u, ico!(u, "Add"), tr("Создать узел   Ctrl+A"), false, true)
                    {
                        ed.work.add = Some(picker::Picker::open(&ed.dir));
                    }
                });
            });
    }
    if !ed.work.focus_mode {
        let show_primary =
            (!narrow || ed.work.compact_panel == 1) && (!ed.work.hide_tree || narrow);
        let show_secondary =
            (!narrow || ed.work.compact_panel == 2) && (!ed.work.hide_inspector || narrow);
        let stacked = ed.work.stacked() && !narrow && show_primary && show_secondary;
        let width = ctx.content_rect().width();
        if show_primary {
            let pane = if ed.work.swap_docks {
                e::Panel::right(e::Id::new(("primary_right", ed.work.workspace)))
            } else {
                e::Panel::left(e::Id::new(("primary_left", ed.work.workspace)))
            };
            let upper = (width * 0.42).max(180.);
            let response = pane
                .default_size(ed.work.primary_width.clamp(180., upper))
                .size_range(180.0..=upper)
                .resizable(true)
                .frame(dock(PANEL))
                .show(&mut root, |u| {
                    if stacked {
                        let height = u.available_height().max(100.);
                        let min_bottom = height * 0.20;
                        // Reserve space for the scene controls and several tree rows,
                        // but keep at least half the dock available for Properties
                        // when the entire window is short.
                        let min_top = if ed.work.pane_kind(true) == workbench::PaneKind::Hierarchy {
                            200.0_f32.min(height * 0.50).max(height * 0.20)
                        } else {
                            height * 0.20
                        };
                        let max_bottom = height - min_top;
                        let bottom =
                            (height * (1. - ed.work.split_ratio())).clamp(min_bottom, max_bottom);
                        let child =
                            e::Panel::bottom(e::Id::new(("secondary_stack", ed.work.workspace)))
                                .default_size(bottom)
                                .size_range(min_bottom..=max_bottom)
                                .resizable(true)
                                .frame(dock(PANEL))
                                .show(u, |u| side_content(u, ed, false));
                        ed.work
                            .set_split_ratio(1. - child.response.rect.height() / height);
                        // The nested panel shrinks the cursor, but not the parent's
                        // paint/input clip. Keep tree rows out of Properties.
                        let mut tree_clip = u.clip_rect();
                        tree_clip.max.y = tree_clip.max.y.min(child.response.rect.top());
                        u.shrink_clip_rect(tree_clip);
                    }
                    if !stacked
                        && !narrow
                        && ed.work.workspace == workbench::Workspace::Scene
                        && ed.work.pane_kind(true) == workbench::PaneKind::Hierarchy
                        && ed.work.pane_kind(false) != workbench::PaneKind::Assets
                        && u.available_height() > 370.
                    {
                        let height = u.available_height();
                        let files = e::Panel::bottom("scene_files")
                            .default_size(height * (1. - ed.work.split_ratio()))
                            .size_range(125.0..=(height - 175.))
                            .resizable(true)
                            .frame(dock(BG))
                            .show(u, |u| asset_list(u, ed));
                        ed.work
                            .set_split_ratio(1. - files.response.rect.height() / height);
                    }
                    side_content(u, ed, true);
                });
            if !narrow {
                ed.work.primary_width = response.response.rect.width().round();
            }
        }
        if show_secondary && !stacked {
            let pane = if ed.work.swap_docks {
                e::Panel::left(e::Id::new(("secondary_left", ed.work.workspace)))
            } else {
                e::Panel::right(e::Id::new(("secondary_right", ed.work.workspace)))
            };
            let upper = (width * 0.42).max(180.);
            let response = pane
                .default_size(ed.work.secondary_width.clamp(180., upper))
                .size_range(180.0..=upper)
                .resizable(true)
                .frame(dock(PANEL))
                .show(&mut root, |u| side_content(u, ed, false));
            if !narrow {
                ed.work.secondary_width = response.response.rect.width().round();
            }
        }
    }
    e::Panel::top("scenes_bar")
        .frame(dock(PANEL))
        .show(&mut root, |u| {
            e::ScrollArea::horizontal()
                .id_salt("scenes")
                .auto_shrink([false, true])
                .show(u, |u| {
                    u.horizontal(|u| {
                        for (i, s) in ed.p.scenes.iter().enumerate() {
                            if u.selectable_label(
                                i == ed.index,
                                format!(
                                    "{}   {}  {}",
                                    i + 1,
                                    s.name,
                                    if i == ed.p.start { " •" } else { "" }
                                ),
                            )
                            .clicked()
                            {
                                ed.index = i;
                                ed.sel = None;
                                ed.revision += 1;
                                ed.target = Vec3::ZERO;
                                ed.zoom = 1.;
                            }
                        }

                        if tool(u, ico!(u, "Add"), tr("Добавить пустую сцену"), false, true)
                        {
                            ed.index = ed.p.scenes.len();
                            ed.p.scenes.push(Scene::blank("Scene"));
                            ed.sel = None;
                        }
                        if tool(
                            u,
                            ico!(u, "Duplicate"),
                            tr("Создать копию сцены"),
                            false,
                            true,
                        ) {
                            let mut s = ed.scene().clone();
                            renew(&mut s.actors, false);
                            s.name.push_str(" copy");
                            ed.index = ed.p.scenes.len();
                            ed.p.scenes.push(s);
                            ed.sel = None;
                        }
                        if tool(
                            u,
                            ico!(u, "Remove"),
                            tr("Удалить текущую сцену"),
                            false,
                            ed.p.scenes.len() > 1,
                        ) {
                            ed.p.scenes.remove(ed.index);
                            if ed.p.start >= ed.index {
                                ed.p.start = ed.p.start.saturating_sub(1)
                            }
                            ed.index = ed.p.start;
                            ed.sel = None;
                        }
                    });
                });
            if idx != ed.index {
                ed.work.stroke = None;
                ed.work.brush = false;
                ed.plan = ed.scene().platform.is_some();
                ed.work.scrub = false;
                ed.work.animate = false;
            }
        });
    if !ed.work.code {
        e::Panel::top("tools")
            .frame(dock(PANEL))
            .show(&mut root, |u| {
                u.horizontal_wrapped(|u| {
                    use workbench::Mode;
                    if ed.plan && ed.work.mode == Mode::Rotate {
                        ed.work.mode = Mode::Move;
                    }
                    for (mode, icon, shortcut, tip) in [
                        (
                            Mode::Select,
                            ico!(u, "ToolSelect"),
                            Key::Q,
                            tr("Выбрать без перемещения   Q"),
                        ),
                        (
                            Mode::Move,
                            ico!(u, "ToolMove"),
                            Key::W,
                            tr("Перемещать   W"),
                        ),
                        (
                            Mode::Rotate,
                            ico!(u, "ToolRotate"),
                            Key::E,
                            tr("Повернуть в 3D · тяните по горизонтали   E"),
                        ),
                        (
                            Mode::Scale,
                            ico!(u, "ToolScale"),
                            Key::R,
                            tr("Масштаб · тяните по горизонтали   R"),
                        ),
                    ] {
                        if ed.plan && mode == Mode::Rotate {
                            continue;
                        }
                        if tool(
                            u,
                            icon,
                            tip,
                            ed.work.mode == mode && !ed.work.brush,
                            ed.drag.is_none(),
                        ) || (ed.drag.is_none() && !ctrl && key(shortcut))
                        {
                            ed.work.mode = mode;
                            ed.work.brush = false;
                        }
                    }
                    u.separator();
                    if ed.plan && ed.scene().platform.is_some() {
                        u.selectable_value(&mut ed.work.brush, true, tr("+ Платформа"))
                            .on_hover_text(tr("Потяните мышью по сетке. Esc завершает рисование"));
                        u.add(ico!(u, "Path3D"));
                        u.checkbox(&mut ed.work.arcs, tr("Дуга прыжка"))
                            .on_hover_text(tr(
                                "Расчёт для прыжка на полной скорости без препятствий",
                            ));
                        if key(Key::Escape) {
                            ed.work.stroke = None;
                            ed.work.brush = false;
                        }
                    }
                    if tool(u, ico!(u, "Grid"), tr("Показать сетку"), ed.grid, true) {
                        ed.grid = !ed.grid;
                    }
                    if tool(
                        u,
                        ico!(u, "SnapGrid"),
                        tr("Привязка перемещения к сетке"),
                        ed.snap,
                        ed.drag.is_none(),
                    ) {
                        ed.snap = !ed.snap;
                    }
                    u.add_enabled_ui(ed.drag.is_none(), |u| {
                        e::ComboBox::from_id_salt("move_snap_step")
                            .selected_text(ed.work.snap_step.label())
                            .width(48.)
                            .show_ui(u, |u| {
                                for step in workbench::SnapStep::ALL {
                                    u.selectable_value(&mut ed.work.snap_step, step, step.label());
                                }
                            });
                        if ed.work.mode == Mode::Move && !ed.work.brush {
                            let vertical = if ed.plan && ed.scene().platform.is_some() {
                                "Y"
                            } else {
                                "Z"
                            };
                            use workbench::MoveAxis;
                            for (axis, label) in [
                                (MoveAxis::Free, tr("Свободно")),
                                (MoveAxis::Horizontal, "X"),
                                (MoveAxis::Vertical, vertical),
                            ] {
                                u.selectable_value(&mut ed.work.move_axis, axis, label)
                                    .on_hover_text(tr("Ограничение оси перемещения"));
                            }
                        }
                    });
                    u.separator();
                    focus |= tool(
                        u,
                        ico!(u, "CenterView"),
                        tr("Фокус на выбранном узле   F"),
                        false,
                        true,
                    );
                    if tool(u, ico!(u, "ZoomLess"), tr("Отдалить"), false, true) {
                        ed.zoom = (ed.zoom * 1.2).min(if ed.plan { 4. } else { 30. });
                    }
                    if tool(u, ico!(u, "ZoomMore"), tr("Приблизить"), false, true) {
                        ed.zoom = (ed.zoom / 1.2).max(if ed.plan { 0.25 } else { 0.025 });
                    }
                    u.separator();
                    let selected = ed.sel.is_some();
                    copy |= tool(
                        u,
                        ico!(u, "Duplicate"),
                        tr("Дублировать   Ctrl+D"),
                        false,
                        selected,
                    );
                    copy_subtree |= tool(
                        u,
                        ico!(u, "Instance"),
                        tr("Дублировать с детьми   Ctrl+Shift+D"),
                        false,
                        selected,
                    );
                    remove |= tool(
                        u,
                        ico!(u, "Remove"),
                        tr("Удалить узел   Delete"),
                        false,
                        selected,
                    );
                    if tool(
                        u,
                        ico!(u, "WorldEnvironment"),
                        tr("Свойства мира и проекта"),
                        ed.sel.is_none(),
                        true,
                    ) {
                        ed.sel = None;
                    }
                    u.separator();
                });
            });
    }
    if key(Key::Home) && !ed.plan && !ed.work.code {
        ed.target = Vec3::ZERO;
        ed.angles = Vec2::new(-0.45, 0.88);
        ed.zoom = 1.;
    }
    if focus {
        ed.target = ed.sel.map_or(Vec3::ZERO, |i| ed.scene().world(i));
        ed.zoom = if ed.sel.is_some() { 0.55 } else { 1. }
    }
    if let Some(i) = ed.sel {
        let s = &mut ed.p.scenes[ed.index];
        if remove {
            s.remove(i);
            ed.sel = None
        } else if copy_subtree {
            match s.duplicate_subtree(i) {
                Ok(copy) => ed.sel = Some(copy),
                Err(msg) => ed.info = msg,
            }
        } else if copy && s.actors.len() < 4096 {
            let mut a = s.actors[i].clone();
            renew(std::slice::from_mut(&mut a), true);
            a.pos.x += 1.;
            for key in &mut a.keys {
                key.pos.x += 1.;
            }
            a.name.push_str(" copy");
            ed.sel = Some(s.actors.len());
            s.actors.push(a);
        }
    }
    if !ed.work.focus_mode
        && !ed.work.code
        && (!narrow || ed.work.compact_panel == 0)
        && ctx.content_rect().height() > 530.
    {
        let max_height = (ctx.content_rect().height() * 0.48).max(100.);
        if ed.work.hide_bottom {
            e::Panel::bottom(e::Id::new(("assets_collapsed", ed.work.workspace)))
                .frame(dock(PANEL))
                .show(&mut root, |u| workbench::tool_strip(u, &mut ed.work));
        } else {
            let response = e::Panel::bottom(e::Id::new(("assets", ed.work.workspace)))
                .frame(dock(PANEL))
                .default_size(ed.work.bottom_height.clamp(90., max_height))
                .size_range(90.0..=max_height)
                .resizable(true)
                .show(&mut root, |u| {
                    workbench::tool_strip(u, &mut ed.work);
                    e::ScrollArea::vertical()
                        .id_salt(("bottom_tools", ed.work.tab))
                        .auto_shrink([false, false])
                        .show(u, |u| workbench::tools(u, ed));
                });
            if !narrow {
                ed.work.bottom_height = response.response.rect.height().round();
            }
        }
    }
    ed.viewport = root.available_rect_before_wrap();
    if ed.work.code {
        script_ui::edit(&mut root, ed)
    } else if ed.plan && !ed.manager && ed.work.add.is_none() {
        plan(&mut root, ed)
    }
    if !ed.plan && !ed.work.code && !ed.manager && !ed.work.palette.open && ed.work.add.is_none() {
        navigation::axes(&mut root, ed);
    }
    picker::dialog(ctx, ed);
    if ed.p != before && ed.drag.is_none() {
        ed.revision += 1;
        if ed.editing.is_none() {
            ed.editing = Some(before)
        }
    }
    if !ctx.input(|i| i.pointer.primary_down())
        && let Some(old) = ed.editing.take()
    {
        ed.remember(old, idx)
    }
    if save {
        ed.save()
    }
    if export {
        let out = ed.dir.join(format!(
            "Build-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs()
        ));
        ed.info = match std::env::current_exe()
            .map_err(err)
            .and_then(|exe| ed.p.export(&ed.dir, &out, &exe))
        {
            Ok(path) => format!("Готово   {}", path.display()),
            Err(msg) => msg,
        };
    }
    if let Err(message) = ed.work.persist_layout(&ed.dir) {
        ed.info = message;
    }
    if !ed.manager && play {
        ed.play();
        if paused_start && let Some(r) = &mut ed.run {
            r.paused = true;
        }
    }
    if !ed.info.is_empty() && ed.work.messages.back() != Some(&ed.info) {
        if ed.work.messages.len() >= 200 {
            ed.work.messages.pop_front();
        }
        ed.work.messages.push_back(ed.info.clone());
    }
    false
}

pub(super) fn create_node(ed: &mut Editor, shape: Shape, role: Role, name: &str) {
    let scene = &mut ed.p.scenes[ed.index];
    if scene.actors.len() >= 4096 {
        ed.info = tr("Лимит объектов").into();
        return;
    }
    let mut a = Actor::new(shape);
    a.parent = ed.sel;
    if a.parent.is_none() {
        a.pos += ed.target;
    }
    if shape == Shape::Sprite {
        a.tint = [255; 3];
        scene.flat = true;
    }
    a.role = role;
    a.name = format!("{} {}", name, scene.actors.len() + 1);
    ed.sel = Some(scene.actors.len());
    scene.actors.push(a);
    ed.search.clear();
    ed.work.code = false;
    ed.work.brush = false;
    ed.work.mode = workbench::Mode::Move;
    let mut parent = scene.actors[ed.sel.unwrap()].parent;
    while let Some(i) = parent {
        ed.work.collapsed.remove(&scene.actors[i].id);
        parent = scene.actors[i].parent;
    }
}
