//! View-only camera controls. Never change authored camera data.
use super::*;
use std::f32::consts::{FRAC_PI_2, PI};

pub fn rotation(a: Vec2) -> Quat {
    Quat::from_euler(EulerRot::YXZ, a.x, -a.y, 0.)
}
pub fn rotate(a: &mut Vec2, delta: Vec2) {
    a.x = (a.x - delta.x * 0.005 + PI).rem_euclid(2. * PI) - PI;
    a.y = (a.y + delta.y * 0.005).clamp(-FRAC_PI_2, FRAC_PI_2);
}
pub fn fly(ed: &mut Editor, keys: &ButtonInput<KeyCode>, motion: Vec2, dt: f32, fast: bool) {
    use KeyCode::*;
    let radius = ed.scene().distance * ed.zoom;
    let eye = ed.target + rotation(ed.angles) * Vec3::Z * radius;
    rotate(&mut ed.angles, motion);
    let r = rotation(ed.angles);
    let axis = |a, b| keys.pressed(a) as i32 as f32 - keys.pressed(b) as i32 as f32;
    let movement =
        r * Vec3::new(axis(KeyD, KeyA), 0., axis(KeyS, KeyW)) + Vec3::Y * axis(KeyE, KeyQ);
    let speed = if fast { 20. } else { 5. };
    ed.target = eye - r * Vec3::Z * radius + movement.normalize_or_zero() * speed * dt.min(0.1);
}

pub fn area(view: e::Rect) -> e::Rect {
    if view.width() < 145. || view.height() < 125. {
        return e::Rect::NOTHING;
    }
    e::Rect::from_center_size(view.right_top() + e::vec2(-62., 62.), e::Vec2::splat(108.))
}
const VIEWS: [(Vec3, Vec2, &str); 6] = [
    (Vec3::X, Vec2::new(FRAC_PI_2, 0.), "X"),
    (Vec3::Y, Vec2::new(0., FRAC_PI_2), "Y"),
    (Vec3::Z, Vec2::ZERO, "Z"),
    (Vec3::NEG_X, Vec2::new(-FRAC_PI_2, 0.), "−X"),
    (Vec3::NEG_Y, Vec2::new(0., -FRAC_PI_2), "−Y"),
    (Vec3::NEG_Z, Vec2::new(PI, 0.), "−Z"),
];

pub fn axes(u: &mut e::Ui, ed: &mut Editor) {
    use e::Color32 as C;
    let rect = area(ed.viewport);
    if !rect.is_positive() {
        return;
    }
    let center = rect.center();
    let response = u.interact(rect, u.id().with("view_axes"), e::Sense::click_and_drag());
    let painter = u.painter();
    painter.circle_filled(
        center,
        51.,
        C::from_black_alpha(if response.hovered() { 120 } else { 52 }),
    );
    let inv = rotation(ed.angles).inverse();
    let mut order = [0, 1, 2, 3, 4, 5];
    order.sort_by(|&a, &b| (inv * VIEWS[a].0).z.total_cmp(&(inv * VIEWS[b].0).z));
    let mut hit = None;
    for id in order {
        let (axis, view, label) = VIEWS[id];
        let d = inv * axis;
        let pos = center + e::vec2(d.x, -d.y) * 38.;
        let color = [
            C::from_rgb(255, 104, 121),
            C::from_rgb(142, 222, 102),
            C::from_rgb(99, 165, 255),
        ][id % 3];
        let hover = response.hover_pos().is_some_and(|p| p.distance(pos) < 12.);
        if hover {
            hit = Some(if d.z > 0.999 {
                VIEWS[(id + 3) % 6].1
            } else {
                view
            });
        }
        if id < 3 {
            painter.line_segment([center, pos], (2., color));
        }
        painter.circle_filled(
            pos,
            if hover {
                12.
            } else if id < 3 {
                10.
            } else {
                7.
            },
            if hover {
                C::WHITE
            } else if id < 3 {
                color
            } else {
                color.gamma_multiply(0.65)
            },
        );
        if id < 3 || hover {
            painter.text(
                pos,
                e::Align2::CENTER_CENTER,
                label,
                e::FontId::proportional(12.),
                C::BLACK,
            );
        }
    }
    if response.dragged() {
        let d = response.drag_delta();
        rotate(&mut ed.angles, Vec2::new(d.x, d.y));
    } else if response.clicked()
        && let Some(view) = hit
    {
        ed.angles = view;
    }
    response.on_hover_text(tr(
        "Нажмите на ось для смены вида или потяните для вращения",
    ));
    if ed.viewport.width() > 500. {
        painter.text(
            ed.viewport.left_bottom() + e::vec2(12., -10.),
            e::Align2::LEFT_BOTTOM,
            tr("СКМ  Орбита    Shift + СКМ  Панорама    ПКМ + WASD  Полёт    F  Фокус"),
            e::FontId::proportional(12.),
            C::from_gray(200),
        );
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_axes_align() {
        for (axis, a, _) in VIEWS {
            assert!((rotation(a) * Vec3::Z).distance(axis) < 1e-5)
        }
    }
    #[test]
    fn free_look_preserves_eye() {
        let mut ed = Editor::new(Project::template("Camera", false), PathBuf::new(), false);
        let eye =
            |e: &Editor| e.target + rotation(e.angles) * Vec3::Z * e.scene().distance * e.zoom;
        let before = eye(&ed);
        let mut keys = ButtonInput::default();
        fly(&mut ed, &keys, Vec2::new(35., -350.), 0.05, false);
        assert!(ed.angles.y < 0. && before.distance(eye(&ed)) < 1e-4);
        keys.press(KeyCode::KeyW);
        fly(&mut ed, &keys, Vec2::ZERO, 0.05, false);
        assert!((before.distance(eye(&ed)) - 0.25).abs() < 1e-4);
    }
}
