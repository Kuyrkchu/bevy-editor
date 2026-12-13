use super::*;
use e::{Color32 as C, RichText as R};
const PANEL: C = C::from_rgb(35, 38, 44);
const BG: C = C::from_rgb(21, 23, 27);
const MINT: C = C::from_rgb(97, 219, 182);
const DIM: C = C::from_rgb(162, 171, 186);
fn dock(c: C) -> e::Frame {
    e::Frame::new()
        .fill(c)
        .inner_margin(10)
        .stroke((1., C::from_gray(15)))
}
fn title(u: &mut e::Ui, t: &str) {
    u.add_space(6.);
    u.label(R::new(t).size(12.).color(DIM).strong());
    u.separator();
}
fn xyz(u: &mut e::Ui, label: &str, v: &mut Vec3, min: f32) {
    u.label(label);
    u.horizontal(|u| {
        for (i, key) in ["X ", "Y ", "Z "].iter().enumerate() {
            u.add_sized(
                [77., 23.],
                e::DragValue::new(&mut v[i])
                    .range(min..=999.)
                    .speed(0.05)
                    .prefix(*key),
            );
        }
    });
}
fn files(u: &mut e::Ui, list: &[String], file: &mut String, ext: &str) {
    e::ComboBox::from_id_salt(ext)
        .width(212.)
        .selected_text(if file.is_empty() {
            "Нет"
        } else {
            file.as_str()
        })
        .show_ui(u, |u| {
            u.selectable_value(file, String::new(), "Нет");
            for f in list.iter().filter(|f| f.ends_with(ext)) {
                u.selectable_value(file, f.clone(), f);
            }
        });
}
fn manager(ctx: &e::Context, ed: &mut Editor) {
    e::Window::new("Проекты")
        .anchor(e::Align2::CENTER_CENTER, [0., 0.])
        .collapsible(false)
        .resizable(false)
        .show(ctx, |u| {
            u.set_width(425.);
            if u.button("Создать или открыть проект в новом окне")
                .clicked()
            {
                match launcher::spawn(None) {
                    Ok(()) => ed.manager = false,
                    Err(msg) => ed.info = msg,
                }
            }
            if ed.dir.join(".recovery/project.json").is_file()
                && u.button("Восстановить резервную копию текущего проекта")
                    .clicked()
            {
                match Project::load(&ed.dir.join(".recovery")) {
                    Ok(p) => {
                        let old = std::mem::replace(&mut ed.p, p);
                        ed.remember(old, ed.index);
                        ed.sel = None;
                        ed.index = ed.p.start;
                        ed.manager = false;
                        ed.revision += 1;
                        ed.info = "Черновик восстановлен. Ctrl+Z отменяет".into()
                    }
                    Err(e) => ed.info = e,
                }
            }
            u.separator();
            u.label(&ed.info);
            if u.button("Закрыть").clicked() {
                ed.manager = false;
            }
        });
}
fn inspector(u: &mut e::Ui, ed: &mut Editor) {
    title(u, "ИНСПЕКТОР");
    let s = &mut ed.p.scenes[ed.index];
    if let Some(i) = ed.sel {
        let mut parent = s.actors[i].parent;
        u.text_edit_singleline(&mut s.actors[i].name);
        e::ComboBox::from_label("Родитель")
            .selected_text(parent.map_or("Корень", |p| s.actors[p].name.as_str()))
            .show_ui(u, |u| {
                u.selectable_value(&mut parent, None, "Корень");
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
        u.checkbox(&mut a.visible, "Активен");
        u.collapsing("Идентификатор", |u| {
            u.monospace(a.id.to_string());
        });
        title(u, "ТРАНСФОРМАЦИЯ");
        xyz(u, "Позиция", &mut a.pos, -999.);
        xyz(u, "Размер", &mut a.size, 0.01);
        u.add(e::Slider::new(&mut a.yaw, -180.0..=180.).text("Угол Y"));
        title(u, "ОТОБРАЖЕНИЕ");
        u.horizontal(|u| {
            u.color_edit_button_srgb(&mut a.tint);
            u.label(format!("{:?}", a.shape));
        });
        if a.shape == Shape::Model {
            files(u, &ed.files, &mut a.file, ".glb")
        } else if !matches!(a.shape, Shape::Group | Shape::Light) {
            files(u, &ed.files, &mut a.file, ".png");
            u.add(e::Slider::new(&mut a.roughness, 0.0..=1.).text("Шероховатость"));
            u.add(e::Slider::new(&mut a.metallic, 0.0..=1.).text("Металл"));
        }
        title(u, "ПОВЕДЕНИЕ");
        e::ComboBox::from_id_salt("role")
            .selected_text(format!("{:?}", a.role))
            .show_ui(u, |u| {
                for (v, t) in [
                    (Role::Decoration, "Декорация"),
                    (Role::Solid, "Преграда"),
                    (Role::Player, "Игрок • WASD"),
                    (Role::Pickup, "Предмет"),
                    (Role::Exit, "Переход"),
                    (Role::Reset, "Перезапуск"),
                ] {
                    u.selectable_value(&mut a.role, v, t);
                }
            });
        if a.role == Role::Player {
            u.add(e::Slider::new(&mut a.speed, 0.0..=16.).text("Скорость"));
        }
        u.collapsing("Слои столкновений", |u| {
            for (name, bits) in [("Слой", &mut a.layer), ("Маска", &mut a.mask)] {
                u.label(name);
                u.horizontal_wrapped(|u| {
                    for n in 0..8 {
                        let bit = 1 << n;
                        if u.selectable_label(*bits & bit != 0, (n + 1).to_string())
                            .clicked()
                        {
                            *bits ^= bit;
                        }
                    }
                });
            }
        });
        title(u, "АНИМАЦИЯ");
        u.add(e::Slider::new(&mut a.spin, -360.0..=360.).text("Градусы / с"));
        if a.role != Role::Player {
            xyz(u, "Амплитуда", &mut a.travel, -999.);
            u.add(e::Slider::new(&mut a.period, 0.1..=16.).text("Период, с"));
        }
    } else {
        title(u, "ПРОЕКТ");
        u.text_edit_singleline(&mut ed.p.title);
        u.label(ed.dir.display().to_string());
        title(u, "СЦЕНА");
        u.text_edit_singleline(&mut s.name);
        if u.selectable_label(ed.index == ed.p.start, "Стартовая сцена")
            .clicked()
        {
            ed.p.start = ed.index
        }
        u.horizontal(|u| {
            u.color_edit_button_srgb(&mut s.background);
            u.label("Фон");
        });
        u.checkbox(&mut s.flat, "Ортографическая камера");
        u.add(e::Slider::new(&mut s.distance, 2.0..=100.).text("Дистанция"));
        title(u, "МУЗЫКА");
        files(u, &ed.files, &mut s.music, ".ogg");
        title(u, "УПРАВЛЕНИЕ");
        u.label("ЛКМ    Выбор и перемещение\nПКМ    Орбита\nСКМ    Панорама\nF          Фокус\nF5        Запуск сцены\nEsc      Возврат");
    }
}
pub(super) fn library(u: &mut e::Ui, ed: &mut Editor) {
    u.horizontal(|u| {
        u.label(R::new("БИБЛИОТЕКА").strong());
        u.separator();
        u.label("Добавить в сцену");
        u.separator();
        u.label("assets /");
        if u.button("Обновить").clicked() {
            ed.refresh()
        }
    });
    e::ScrollArea::horizontal().show(u, |u| {
        u.horizontal(|u| {
            let mut items = vec![
                ("Куб", Shape::Box, ""),
                ("Спрайт", Shape::Sprite, ""),
                ("Сфера", Shape::Sphere, ""),
                ("Цилиндр", Shape::Cylinder, ""),
                ("Свет", Shape::Light, ""),
                ("Группа", Shape::Group, ""),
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
                        ed.info = "Лимит объектов".into();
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
    let scale = (r.width() / 21.).min(r.height() / 14.) / ed.zoom;
    let xy = |v: Vec3| e::vec2(v.x, v.z) * scale;
    let pt = |v: Vec3| c + xy(v - ed.target);
    p.rect_filled(r, 0., BG);
    for i in -80..=80 {
        let w = i as f32;
        let col = if i % 5 == 0 {
            C::from_gray(55)
        } else {
            C::from_gray(34)
        };
        let pos = pt(Vec3::new(w, 0., w));
        p.vline(pos.x, r.y_range(), (1., col));
        p.hline(r.x_range(), pos.y, (1., col));
    }
    let mouse = u.ctx().pointer_hover_pos().filter(|v| r.contains(*v));
    let mut hit = None;
    let mut order: Vec<_> = (0..s.actors.len()).collect();
    order.sort_by(|&a, &b| s.world(a).y.total_cmp(&s.world(b).y));
    for i in order {
        let a = &s.actors[i];
        if !a.visible {
            continue;
        }
        let mid = pt(s.world(i));
        let size = xy(a.size).max(e::vec2(6., 6.));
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
        let world = ed.target + Vec3::new(m.x - c.x, 0., m.y - c.y) / scale;
        let (click, held, moved, scroll) = u.input(|i| {
            (
                i.pointer.primary_pressed(),
                i.pointer.primary_down(),
                i.pointer.delta(),
                i.smooth_scroll_delta.y,
            )
        });
        ed.zoom = (ed.zoom * (-scroll * 0.002).exp()).clamp(0.25, 4.);
        if click {
            ed.sel = hit;
            if let Some(i) = hit {
                ed.drag = Some((ed.p.clone(), s.actors[i].pos - world));
            }
        }
        if held
            && moved != e::Vec2::ZERO
            && let (Some(i), Some((_, delta))) = (ed.sel, &ed.drag)
        {
            let mut v = world + *delta;
            if ed.snap {
                v.x = (v.x * 2.).round() * 0.5;
                v.z = (v.z * 2.).round() * 0.5;
            }
            ed.p.scenes[ed.index].actors[i].pos = v;
        }
    }
    if !u.input(|i| i.pointer.primary_down())
        && let Some((old, _)) = ed.drag.take()
    {
        ed.remember(old, ed.index)
    }
    p.text(
        r.left_top() + e::vec2(16., 13.),
        e::Align2::LEFT_TOP,
        "ПЛАН   /   XZ     •     1 м",
        e::FontId::monospace(12.),
        DIM,
    );
}
pub fn draw(ctx: &e::Context, ed: &mut Editor) -> bool {
    if !ed.styled {
        let mut v = e::Visuals::dark();
        v.panel_fill = PANEL;
        v.window_fill = PANEL;
        v.extreme_bg_color = BG;
        v.selection.bg_fill = C::from_rgb(41, 105, 125);
        v.widgets.inactive.weak_bg_fill = C::from_rgb(51, 55, 64);
        ctx.set_visuals(v);
        ed.styled = true;
    }
    let mut root = e::Ui::new(
        ctx.clone(),
        "rill".into(),
        e::UiBuilder::new()
            .layer_id(e::LayerId::background())
            .max_rect(ctx.content_rect()),
    );
    let key = |k| !ctx.egui_wants_keyboard_input() && ctx.input(|i| i.key_pressed(k));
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
                            u.label(format!("{:.2} с    •    {} событий", r.time, r.events));
                            if r.paused && u.button("Шаг").clicked() {
                                r.paused = false;
                                r.tick(&ed.p, Vec3::ZERO);
                                r.paused = true;
                                ed.revision += 1;
                            }
                        }
                        if r.won {
                            u.heading("Готово!");
                        }
                        if u.button(if r.paused {
                            "Продолжить"
                        } else {
                            "Пауза"
                        })
                        .clicked()
                        {
                            r.paused = !r.paused
                        }
                        restart |= u.button("Заново").clicked();
                        stop |= u
                            .button(if ed.standalone {
                                "Выход"
                            } else {
                                "Стоп  Esc"
                            })
                            .clicked();
                    });
                });
            });
        if r.paused && !ed.standalone {
            e::Window::new("Состояние симуляции")
                .default_width(430.)
                .show(ctx, |u| {
                    e::ScrollArea::vertical().max_height(330.).show(u, |u| {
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
    let mut play = key(Key::F5);
    let mut save = ctrl && key(Key::S);
    let mut undo = ctrl && key(Key::Z);
    let mut redo = ctrl && key(Key::Y);
    let shift = ctx.input(|i| i.modifiers.shift);
    let mut copy = ctrl && !shift && key(Key::D);
    let mut copy_subtree = ctrl && shift && key(Key::D);
    let mut remove = key(Key::Delete);
    let mut focus = key(Key::F);
    let mut export = false;
    e::Panel::top("top").frame(dock(BG)).show(&mut root, |u| {
        u.horizontal_wrapped(|u| {
            u.label(R::new(" R I L L ").strong().size(19.).color(MINT));
            u.label(R::new("BEVY  /  0.3").monospace().color(DIM));
            u.separator();
            if u.button("Проекты").clicked() {
                ed.manager = true;
            }
            save |= u.button("Сохранить").clicked();
            export |= u.button("Экспорт").clicked();
            u.separator();
            undo |= u
                .add_enabled(!ed.undo.is_empty(), e::Button::new("Отмена"))
                .clicked();
            redo |= u
                .add_enabled(!ed.redo.is_empty(), e::Button::new("Повтор"))
                .clicked();
            u.separator();
            u.strong(format!(
                "{}  {}",
                ed.p.title,
                if ed.p != ed.saved { "*" } else { "" }
            ));
            u.with_layout(e::Layout::right_to_left(e::Align::Center), |u| {
                play |= u
                    .button(R::new("  ▶   Запуск    F5  ").strong().color(MINT))
                    .clicked();
            });
        });
    });
    if undo || redo {
        ed.history(undo);
        ed.editing = None
    }
    let before = ed.p.clone();
    let idx = ed.index;
    if ed.manager && ctx.input(|i| i.key_pressed(Key::Escape)) {
        ed.manager = false;
    }

    e::Panel::top("tools")
        .frame(dock(PANEL))
        .show(&mut root, |u| {
            u.horizontal_wrapped(|u| {
                u.selectable_value(&mut ed.plan, false, "3D");
                u.selectable_value(&mut ed.plan, true, "План");
                u.separator();
                u.checkbox(&mut ed.grid, "Сетка");
                u.checkbox(&mut ed.snap, "Шаг 0,5 м");
                focus |= u.button("Фокус   F").clicked();
                copy |= u.button("Дубликат").clicked();
                copy_subtree |= u
                    .add_enabled(ed.sel.is_some(), e::Button::new("Копировать с детьми"))
                    .on_hover_text("Ctrl+Shift+D")
                    .clicked();
                remove |= u.button("Удалить").clicked();
                u.separator();
                u.label(&ed.p.scenes[ed.index].name);
            });
        });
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
    e::Panel::bottom("status")
        .frame(dock(BG))
        .show(&mut root, |u| {
            u.horizontal(|u| {
                u.colored_label(MINT, "RILL");
                u.separator();
                u.label(&ed.info);
            });
        });
    e::Panel::bottom("assets")
        .frame(dock(BG))
        .show(&mut root, |u| workbench::tools(u, ed));
    e::Panel::left("tree")
        .default_size(224.)
        .resizable(true)
        .frame(dock(PANEL))
        .show(&mut root, |u| {
            title(u, "СЦЕНЫ");
            e::ScrollArea::vertical()
                .id_salt("scenes")
                .max_height(122.)
                .show(u, |u| {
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
                });
            u.horizontal_wrapped(|u| {
                if u.button("+ Сцена").clicked() {
                    ed.index = ed.p.scenes.len();
                    ed.p.scenes.push(Scene::blank("Scene"));
                    ed.sel = None;
                }
                if u.button("Копия").clicked() {
                    let mut s = ed.scene().clone();
                    renew(&mut s.actors, false);
                    s.name.push_str(" copy");
                    ed.index = ed.p.scenes.len();
                    ed.p.scenes.push(s);
                    ed.sel = None;
                }
                if ed.p.scenes.len() > 1 && u.button("Убрать").clicked() {
                    ed.p.scenes.remove(ed.index);
                    if ed.p.start >= ed.index {
                        ed.p.start = ed.p.start.saturating_sub(1)
                    }
                    ed.index = ed.p.start;
                    ed.sel = None;
                }
            });
            title(u, "ДЕРЕВО ОБЪЕКТОВ");
            u.add(e::TextEdit::singleline(&mut ed.search).hint_text("Фильтр по имени"));
            if u.selectable_label(ed.sel.is_none(), "Мир и проект")
                .clicked()
            {
                ed.sel = None
            }
            let s = &ed.p.scenes[ed.index];
            let mut order = vec![vec![]; s.actors.len() + 1];
            for (i, a) in s.actors.iter().enumerate() {
                order[a.parent.map_or(0, |p| p + 1)].push(i)
            }
            let mut stack: Vec<_> = order[0].iter().rev().map(|&i| (i, 0)).collect();
            e::ScrollArea::vertical().id_salt("tree").show(u, |u| {
                while let Some((i, depth)) = stack.pop() {
                    stack.extend(order[i + 1].iter().rev().map(|&j| (j, depth + 1)));
                    let a = &s.actors[i];
                    if !a.name.to_lowercase().contains(&ed.search.to_lowercase()) {
                        continue;
                    }
                    let label =
                        format!("{}{:02}    {}", "   ".repeat(depth.min(10)), i + 1, a.name);
                    let r = u.selectable_label(ed.sel == Some(i), label);
                    if r.clicked() {
                        ed.sel = Some(i)
                    }
                    if r.double_clicked() {
                        ed.target = s.world(i)
                    }
                }
            });
        });
    e::Panel::right("inspect")
        .default_size(290.)
        .size_range(275.0..=425.)
        .resizable(true)
        .frame(dock(PANEL))
        .show(&mut root, |u| {
            e::ScrollArea::vertical()
                .id_salt("props")
                .show(u, |u| inspector(u, ed));
        });
    ed.viewport = root.available_rect_before_wrap();
    if ed.plan && !ed.manager {
        plan(&mut root, ed)
    }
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
    if ed.manager {
        manager(ctx, ed)
    } else if play {
        ed.play()
    }
    false
}
