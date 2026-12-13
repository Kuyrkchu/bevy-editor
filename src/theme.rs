//! Feathers-inspired theme for the independent egui editor.
//! Palette reference: bevy_editor_prototypes, EditorColors (MIT/Apache-2.0).
use bevy_egui::egui as e;
use e::Color32 as C;

pub const BACKGROUND: C = C::from_rgb(31, 31, 36);
pub const PANEL: C = C::from_rgb(42, 42, 46);
pub const BUTTON: C = C::from_rgb(54, 55, 59);
pub const HOVER: C = C::from_rgb(65, 66, 71);
pub const BLUE: C = C::from_rgb(32, 110, 201);
pub const BLUE_HOVER: C = C::from_rgb(37, 120, 211);
pub const TEXT: C = C::from_rgb(236, 236, 236);
pub const MUTED: C = C::from_rgb(170, 170, 175);
pub const BORDER: C = C::from_rgb(48, 48, 49);

pub fn visuals() -> e::Visuals {
    let mut v = e::Visuals::dark();
    v.panel_fill = PANEL;
    v.window_fill = PANEL;
    v.extreme_bg_color = BACKGROUND;
    v.override_text_color = Some(TEXT);
    v.selection.bg_fill = BLUE;
    v.selection.stroke = e::Stroke::new(1., TEXT);
    v.widgets.inactive.weak_bg_fill = BUTTON;
    v.widgets.inactive.bg_fill = BUTTON;
    v.widgets.hovered.weak_bg_fill = HOVER;
    v.widgets.hovered.bg_fill = HOVER;
    v.widgets.active.weak_bg_fill = BLUE_HOVER;
    v.widgets.active.bg_fill = BLUE_HOVER;
    v.widgets.noninteractive.bg_stroke = e::Stroke::new(1., BORDER);
    for widget in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        widget.corner_radius = e::CornerRadius::same(5);
    }
    v
}

pub fn panel(fill: C) -> e::Frame {
    e::Frame::new()
        .fill(fill)
        .inner_margin(7)
        .corner_radius(6)
        .stroke((1., BORDER))
}
