use super::*;
use e::{Color32 as C, RichText};
use rill::Button as Bind;
#[derive(Clone, Copy, PartialEq, Default)]
pub enum Mode {
    Select,
    #[default]
    Move,
    Rotate,
    Scale,
}
impl Mode {
    pub fn drag(self, node: &mut Actor, initial: &Actor, pixels: f32, snap: bool) {
        match self {
            Mode::Rotate => {
                let angle = initial.yaw + pixels * 0.6;
                let angle = if snap {
                    (angle / 15.).round() * 15.
                } else {
                    angle
                };
                node.yaw = (angle + 180.).rem_euclid(360.) - 180.;
            }
            Mode::Scale => {
                let factor = (pixels * 0.008).exp().clamp(0.01, 100.);
                node.size = (initial.size * factor).clamp(Vec3::splat(0.01), Vec3::splat(999.));
            }
            _ => {}
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum MoveAxis {
    #[default]
    Free,
    Horizontal,
    Vertical,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SnapStep {
    Tenth,
    Quarter,
    #[default]
    Half,
    One,
    Two,
}

impl SnapStep {
    pub const ALL: [Self; 5] = [Self::Tenth, Self::Quarter, Self::Half, Self::One, Self::Two];

    pub fn units(self) -> f32 {
        match self {
            Self::Tenth => 0.1,
            Self::Quarter => 0.25,
            Self::Half => 0.5,
            Self::One => 1.,
            Self::Two => 2.,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Tenth => "0.1",
            Self::Quarter => "0.25",
            Self::Half => "0.5",
            Self::One => "1",
            Self::Two => "2",
        }
    }
}

/// Constrain the candidate local position to the active editing plane.
/// Preserve the original value on every locked axis, even when snapping.
pub fn move_position(
    initial: Vec3,
    candidate: Vec3,
    side: bool,
    axis: MoveAxis,
    snap: Option<SnapStep>,
) -> Vec3 {
    let second = if side { 1 } else { 2 };
    let mut result = initial;
    for i in [0, second] {
        let allowed = match axis {
            MoveAxis::Free => true,
            MoveAxis::Horizontal => i == 0,
            MoveAxis::Vertical => i == second,
        };
        if allowed && candidate[i].is_finite() {
            result[i] = if let Some(step) = snap {
                let step = step.units();
                (candidate[i] / step).round() * step
            } else {
                candidate[i]
            };
        }
    }
    result
}

#[derive(
    Clone, Copy, Debug, Hash, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize,
)]
pub enum Workspace {
    #[default]
    Scene,
    Modeling,
    Animation,
    Scripting,
    Debug,
}

impl Workspace {
    pub const ALL: [Self; 5] = [
        Self::Scene,
        Self::Modeling,
        Self::Animation,
        Self::Scripting,
        Self::Debug,
    ];

    fn index(self) -> usize {
        match self {
            Self::Scene => 0,
            Self::Modeling => 1,
            Self::Animation => 2,
            Self::Scripting => 3,
            Self::Debug => 4,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum PaneKind {
    Hierarchy,
    Properties,
    Assets,
}
impl PaneKind {
    pub const ALL: [Self; 3] = [Self::Hierarchy, Self::Properties, Self::Assets];
    pub fn label(self) -> &'static str {
        match self {
            Self::Hierarchy => tr("Дерево сцены"),
            Self::Properties => tr("Свойства"),
            Self::Assets => tr("Браузер ресурсов"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct PaneLayout {
    primary: Option<PaneKind>,
    secondary: Option<PaneKind>,
    stacked: Option<bool>,
    move_axis: MoveAxis,
    snap_step: SnapStep,
    primary_width: u16,
    secondary_width: u16,
    bottom_height: u16,
    split_percent: u8,
    hide_tree: bool,
    hide_inspector: bool,
    swap_docks: bool,
    files_pane: bool,
    hide_bottom: bool,
    tab: usize,
}

impl Default for PaneLayout {
    fn default() -> Self {
        Self {
            primary: None,
            secondary: None,
            stacked: None,
            move_axis: MoveAxis::default(),
            snap_step: SnapStep::default(),
            primary_width: 288,
            secondary_width: 290,
            bottom_height: 245,
            split_percent: 40,
            hide_tree: false,
            hide_inspector: false,
            swap_docks: false,
            files_pane: false,
            hide_bottom: false,
            tab: 8,
        }
    }
}

impl PaneLayout {
    fn preset(workspace: Workspace) -> Self {
        Self {
            files_pane: workspace == Workspace::Modeling,
            stacked: (workspace == Workspace::Scene).then_some(true),
            swap_docks: workspace == Workspace::Scene,
            split_percent: if workspace == Workspace::Scene {
                37
            } else {
                40
            },
            primary_width: if workspace == Workspace::Scene {
                320
            } else {
                288
            },
            bottom_height: if workspace == Workspace::Scene {
                190
            } else {
                245
            },
            tab: match workspace {
                Workspace::Scene => 8,
                Workspace::Scripting => 0,
                Workspace::Modeling => 7,
                Workspace::Animation => 2,
                Workspace::Debug => 6,
            },
            ..Self::default()
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct LayoutFile {
    active: Workspace,
    presets: [Option<PaneLayout>; 5],
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AssetFilter {
    #[default]
    All,
    Model,
    Image,
    Audio,
}

impl AssetFilter {
    pub fn matches(self, name: &str) -> bool {
        match self {
            Self::All => true,
            Self::Model => name.ends_with(".glb"),
            Self::Image => name.ends_with(".png"),
            Self::Audio => name.ends_with(".ogg"),
        }
    }
}

#[derive(Default)]
pub struct Workbench {
    layouts: [Option<PaneLayout>; 5],
    saved_layout: Option<LayoutFile>,
    pub workspace: Workspace,
    pub move_axis: MoveAxis,
    pub snap_step: SnapStep,
    pub palette: super::command_palette::Palette,
    primary: Option<PaneKind>,
    secondary: Option<PaneKind>,
    stacked_layout: Option<bool>,
    pub primary_width: f32,
    pub secondary_width: f32,
    pub bottom_height: f32,
    split_percent: u8,
    pub selected_asset: Option<String>,
    pub asset_source: String,
    pub asset_clip: Option<usize>,
    pub asset_details: Option<(String, rill::Result<rill::asset_info::AssetInfo>)>,
    pub asset_filter: AssetFilter,
    pub asset_descending: bool,
    pub asset_list_view: bool,
    pub hide_tree: bool,
    pub hide_inspector: bool,
    pub swap_docks: bool,
    pub files_pane: bool,
    pub brush: bool,
    pub mode: Mode,
    pub focus_mode: bool,
    pub compact_panel: usize,
    pub hide_bottom: bool,
    pub component_filter: String,
    pub pinned: [bool; 6],
    pub folded: [bool; 6],
    pub messages: std::collections::VecDeque<String>,
    pub choose_tool: bool,
    last_tool: [Option<usize>; 4],
    pub stroke: Option<Vec3>,
    pub arcs: bool,
    pub add: Option<ui::picker::Picker>,
    pub code: bool,
    pub debug: super::script_ui::Panel,
    pub file_filter: String,
    pub collapsed: std::collections::HashSet<uuid::Uuid>,
    pub tab: usize,
    pub time: f32,
    pub scrub: bool,
    pub animate: bool,
    pub import: String,
    pub report: Vec<String>,
    pub forma: super::forma_ui::Panel,
    pub ai: super::ai_studio::Panel,
    pub studio: super::studio_ui::Panel,
    pub graph: super::graph_ui::Panel,
    pub ecs: Option<super::studio_ui::EcsSnapshot>,
}
impl Editor {
    pub fn preview(&self) -> Option<Scene> {
        if self.run.is_some() || self.work.tab != 2 || !self.work.scrub {
            return None;
        }
        let mut s = self.p.scenes[self.index].clone();
        for n in &mut s.actors {
            if let Some(k) = n.sample(self.work.time) {
                n.apply_frame(&k);
            }
        }
        Some(s)
    }
}
pub fn movement(bindings: &[Bind; 4], keys: &ButtonInput<KeyCode>) -> Vec3 {
    let [up, left, down, right] = bindings.map(|b| {
        keys.pressed(match b {
            Bind::W => KeyCode::KeyW,
            Bind::A => KeyCode::KeyA,
            Bind::S => KeyCode::KeyS,
            Bind::D => KeyCode::KeyD,
            Bind::Up => KeyCode::ArrowUp,
            Bind::Left => KeyCode::ArrowLeft,
            Bind::Down => KeyCode::ArrowDown,
            Bind::Right => KeyCode::ArrowRight,
            Bind::I => KeyCode::KeyI,
            Bind::J => KeyCode::KeyJ,
            Bind::K => KeyCode::KeyK,
            Bind::L => KeyCode::KeyL,
        }) as i32 as f32
    });
    Vec3::new(right - left, 0., down - up)
}
impl Workbench {
    pub fn pane_kind(&self, primary: bool) -> PaneKind {
        if primary {
            self.primary.unwrap_or(if self.files_pane {
                PaneKind::Assets
            } else {
                PaneKind::Hierarchy
            })
        } else {
            self.secondary.unwrap_or(PaneKind::Properties)
        }
    }

    pub fn set_pane_kind(&mut self, primary: bool, kind: PaneKind) {
        if primary {
            self.primary = Some(kind);
            self.files_pane = kind == PaneKind::Assets;
        } else {
            self.secondary = Some(kind);
        }
    }

    pub fn swap_panes(&mut self) {
        let primary = self.pane_kind(true);
        let secondary = self.pane_kind(false);
        self.set_pane_kind(true, secondary);
        self.set_pane_kind(false, primary);
    }

    pub fn stacked(&self) -> bool {
        self.stacked_layout.unwrap_or(true)
    }

    pub fn set_stacked(&mut self, stacked: bool) {
        self.stacked_layout = Some(stacked);
    }

    pub fn split_ratio(&self) -> f32 {
        if self.split_percent == 0 {
            0.4
        } else {
            self.split_percent.clamp(20, 80) as f32 / 100.
        }
    }

    pub fn set_split_ratio(&mut self, ratio: f32) {
        self.split_percent = (ratio.clamp(0.2, 0.8) * 100.).round() as u8;
    }

    fn pane_layout(&self) -> PaneLayout {
        PaneLayout {
            primary: self.primary,
            secondary: self.secondary,
            stacked: self.stacked_layout,
            move_axis: self.move_axis,
            snap_step: self.snap_step,
            primary_width: self.primary_width.clamp(180., 900.).round() as u16,
            secondary_width: self.secondary_width.clamp(180., 900.).round() as u16,
            bottom_height: self.bottom_height.clamp(90., 600.).round() as u16,
            split_percent: (self.split_ratio() * 100.).round() as u8,
            hide_tree: self.hide_tree,
            hide_inspector: self.hide_inspector,
            swap_docks: self.swap_docks,
            files_pane: self.files_pane,
            hide_bottom: self.hide_bottom,
            tab: self.tab.min(super::ai_studio::TAB),
        }
    }

    fn apply_layout(&mut self, layout: PaneLayout) {
        self.primary = layout.primary;
        self.secondary = layout.secondary;
        self.stacked_layout = layout.stacked;
        self.move_axis = layout.move_axis;
        self.snap_step = layout.snap_step;
        self.primary_width = layout.primary_width.clamp(180, 900) as f32;
        self.secondary_width = layout.secondary_width.clamp(180, 900) as f32;
        self.bottom_height = layout.bottom_height.clamp(90, 600) as f32;
        self.split_percent = layout.split_percent.clamp(20, 80);
        self.hide_tree = layout.hide_tree;
        self.hide_inspector = layout.hide_inspector;
        self.swap_docks = layout.swap_docks;
        self.files_pane = layout.files_pane;
        self.hide_bottom = layout.hide_bottom;
        self.tab = layout.tab.min(super::ai_studio::TAB);
        self.choose_tool = false;
    }

    fn snapshot(&self) -> LayoutFile {
        let mut presets = self.layouts;
        presets[self.workspace.index()] = Some(self.pane_layout());
        LayoutFile {
            active: self.workspace,
            presets,
        }
    }

    pub fn select_workspace(&mut self, workspace: Workspace) {
        if self.workspace != workspace {
            self.layouts[self.workspace.index()] = Some(self.pane_layout());
            self.workspace = workspace;
        }
        let layout =
            self.layouts[workspace.index()].unwrap_or_else(|| PaneLayout::preset(workspace));
        self.apply_layout(layout);
        self.focus_mode = false;
        self.compact_panel = 0;
        self.code = workspace == Workspace::Scripting;
        self.animate = false;
        self.scrub = false;
        self.brush = false;
    }

    pub fn reset_layout(&mut self) {
        self.layouts[self.workspace.index()] = None;
        self.apply_layout(PaneLayout::preset(self.workspace));
    }

    pub fn reset_all_layouts(&mut self) {
        self.layouts = [None; 5];
        self.apply_layout(PaneLayout::preset(self.workspace));
    }

    pub fn restore_layout(&mut self, project: &std::path::Path) {
        if project.as_os_str().is_empty() {
            return;
        }
        let saved: Option<LayoutFile> = std::fs::read(project.join(".rill/layout.json"))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok());
        if let Some(saved) = saved {
            self.workspace = saved.active;
            self.layouts = saved.presets;
            self.select_workspace(saved.active);
        }
        self.saved_layout = Some(self.snapshot());
    }

    pub fn persist_layout(&mut self, project: &std::path::Path) -> rill::Result<()> {
        if project.as_os_str().is_empty() {
            return Ok(());
        }
        let snapshot = self.snapshot();
        if self.saved_layout.as_ref() == Some(&snapshot) {
            return Ok(());
        }
        let directory = project.join(".rill");
        std::fs::create_dir_all(&directory).map_err(err)?;
        let tmp = directory.join(format!("layout-{}.tmp", uuid::Uuid::new_v4()));
        let bytes = serde_json::to_vec_pretty(&snapshot).map_err(err)?;
        if let Err(error) = std::fs::write(&tmp, bytes)
            .and_then(|_| std::fs::rename(&tmp, directory.join("layout.json")))
        {
            let _ = std::fs::remove_file(&tmp);
            return Err(err(error));
        }
        self.saved_layout = Some(snapshot);
        Ok(())
    }
}

pub fn workspaces(u: &mut e::Ui, ed: &mut Editor) {
    let small = u.available_width() < 600.;
    for (workspace, label, icon) in [
        (Workspace::Scene, tr("Сцена"), 1),
        (Workspace::Modeling, tr("Моделирование"), 7),
        (Workspace::Animation, tr("Анимация"), 2),
        (Workspace::Scripting, tr("Скрипт"), 3),
        (Workspace::Debug, tr("Отладка"), 6),
    ] {
        if u.add(
            (if small && ed.work.workspace != workspace {
                e::Button::image(ui::tab_icon(u, icon))
            } else {
                e::Button::image_and_text(ui::tab_icon(u, icon), label)
            })
            .selected(ed.work.workspace == workspace)
            .frame_when_inactive(ed.work.workspace == workspace),
        )
        .on_hover_text(format!("{label}   Ctrl+{}", workspace.index() + 1))
        .clicked()
        {
            ed.switch_workspace(workspace);
        }
    }
}

// IDs are persisted in existing pane layouts. Do not renumber.
const GROUPS: [(&str, &[usize]); 4] = [
    ("Сцена", &[8, 0, 1, 5]),
    ("Моделирование", &[7, 9, 11, 15, super::ai_studio::TAB]),
    ("Поведение", &[2, 13, 12, 3, 4]),
    ("Отладка", &[6, 10, 14, 16]),
];

fn group_of(id: usize) -> usize {
    GROUPS
        .iter()
        .position(|(_, ids)| ids.contains(&id))
        .unwrap_or(0)
}

fn group_tool(work: &Workbench, group: usize) -> usize {
    let ids = GROUPS[group].1;
    work.last_tool[group]
        .filter(|id| ids.contains(id))
        .unwrap_or(ids[0])
}

fn show_tab(work: &mut Workbench, id: usize, toggle: bool) {
    work.choose_tool = false;
    work.hide_bottom = toggle && work.tab == id && !work.hide_bottom;
    work.tab = id;
    work.animate = false;
    work.scrub = false;
}

fn tool_labels() -> [&'static str; 18] {
    [
        tr("Модели"),
        tr("Сборки"),
        tr("Анимация"),
        tr("Сигналы"),
        tr("Ввод"),
        tr("Импорт Godot"),
        tr("Проверка"),
        "Forma",
        tr("Браузер ресурсов"),
        tr("Материалы"),
        "ECS",
        tr("Ландшафт"),
        tr("Граф логики"),
        tr("Граф анимаций"),
        tr("Физика 3D"),
        tr("Частицы"),
        tr("Вывод"),
        tr("Студия ИИ"),
    ]
}
fn visible_tools(active: usize) -> Vec<usize> {
    let mut visible = vec![8, 16, 6, 2, super::ai_studio::TAB];
    if !visible.contains(&active) {
        visible.push(active);
    }
    visible
}
pub fn tool_strip(u: &mut e::Ui, work: &mut Workbench) {
    let tabs = tool_labels();
    let active = group_of(work.tab);
    work.last_tool[active] = Some(work.tab);
    let compact = u.available_width() < 700.;
    u.horizontal_wrapped(|u| {
        ui::toggle_dock(u, &mut work.hide_bottom);
        for id in visible_tools(work.tab) {
            let on = id == work.tab && !work.hide_bottom;
            let icon = ui::tab_icon(u, id);
            let b = if compact && !on {
                e::Button::image(icon)
            } else {
                e::Button::image_and_text(icon, tabs[id])
            };
            if u.add(b.selected(on).frame_when_inactive(on))
                .on_hover_text(tabs[id])
                .clicked()
            {
                show_tab(work, id, true);
            }
        }
        if u.selectable_label(work.choose_tool, " + ")
            .on_hover_text(tr("Добавить вкладку"))
            .clicked()
        {
            work.choose_tool = !work.choose_tool;
            if work.choose_tool {
                work.hide_bottom = false;
            }
        }
    });
}

pub fn tools(u: &mut e::Ui, ed: &mut Editor) {
    if ed.work.hide_bottom {
        return;
    }
    u.separator();
    if ed.work.choose_tool {
        let labels = tool_labels();
        for (i, (title, ids)) in GROUPS.iter().enumerate() {
            u.horizontal_wrapped(|u| {
                u.add_sized([128., 20.], e::Label::new(tr(title)));
                for &id in *ids {
                    if u.add(
                        e::Button::image_and_text(ui::tab_icon(u, id), labels[id])
                            .selected(group_tool(&ed.work, i) == id),
                    )
                    .clicked()
                    {
                        show_tab(&mut ed.work, id, false);
                    }
                }
            });
        }
        return;
    }
    match ed.work.tab {
        0 => super::ui::library(u, ed),
        1 => prefabs(u, ed),
        2 => timeline(u, ed),
        3 => signals(u, ed),
        4 => input(u, &mut ed.p),
        5 => import(u, ed),
        7 => super::forma_ui::draw(u, ed),
        8 => super::ui::asset_browser(u, ed),
        9 => super::studio_ui::materials(u, ed),
        10 => super::studio_ui::components(u, ed),
        11 => super::studio_ui::terrain(u, ed),
        12 => super::graph_ui::logic(u, ed),
        13 => super::graph_ui::animation(u, ed),
        14 => super::physics_ui::draw(u, ed),
        15 => super::particle_ui::draw(u, ed),
        16 => {
            u.horizontal(|u| {
                if u.button(tr("Очистить")).clicked() {
                    ed.work.messages.clear();
                }
                if u.button(tr("Копировать")).clicked() {
                    u.ctx().copy_text(
                        ed.work
                            .messages
                            .iter()
                            .cloned()
                            .collect::<Vec<_>>()
                            .join("\n"),
                    );
                }
            });
            for msg in ed.work.messages.iter().rev() {
                u.monospace(msg);
            }
            if !ed.rust_tools.output.is_empty() {
                u.separator();
                u.monospace(&ed.rust_tools.output);
            }
        }
        super::ai_studio::TAB => super::ai_studio::draw(u, ed),
        _ => diagnose(u, ed),
    }
}
fn prefabs(u: &mut e::Ui, ed: &mut Editor) {
    u.horizontal_wrapped(|u| {
        if u.add_enabled(ed.sel.is_some(), e::Button::new(tr("Сохранить ветку")))
            .clicked()
        {
            match ed.scene().pack(ed.sel.unwrap()) {
                Ok(mut p) => {
                    p.name = format!("{} · {}", p.name, ed.p.prefabs.len() + 1);
                    ed.p.prefabs.push(p);
                }
                Err(m) => ed.info = m,
            }
        }
        u.label(tr(
            "Независимые копии с дочерними узлами и внутренними связями",
        ));
    });
    e::ScrollArea::horizontal().show(u, |u| {
        u.horizontal(|u| {
            let mut remove = None;
            for (i, p) in ed.p.prefabs.iter_mut().enumerate() {
                u.push_id(i, |u| {
                    u.group(|u| {
                        u.set_width(180.);
                        u.text_edit_singleline(&mut p.name);
                        u.horizontal(|u| {
                            if u.button(tr("+ В сцену")).clicked() {
                                match ed.p.scenes[ed.index].instantiate(p, Vec3::X) {
                                    Ok(id) => ed.sel = Some(id),
                                    Err(m) => ed.info = m,
                                }
                            }
                            if u.button(tr("Убрать")).clicked() {
                                remove = Some(i)
                            }
                            u.label(p.actors.len().to_string());
                        });
                    });
                });
            }
            if let Some(i) = remove {
                ed.p.prefabs.remove(i);
            }
        });
    });
}
fn timeline(u: &mut e::Ui, ed: &mut Editor) {
    let Some(i) = ed.sel else {
        u.label(tr("Выберите объект и запишите его первую позу."));
        return;
    };
    let n = &mut ed.p.scenes[ed.index].actors[i];
    let w = &mut ed.work;
    let end = n.keys.last().map_or(5., |k| k.time.max(5.));
    if w.animate {
        let last = n.keys.last().map_or(end, |k| k.time.max(0.1));
        w.time += u.input(|i| i.stable_dt);
        if w.time >= last {
            if n.looping {
                w.time %= last
            } else {
                w.animate = false;
                w.time = last
            }
        }
        u.ctx().request_repaint();
    }
    u.horizontal_wrapped(|u| {
        u.strong(&n.name);
        if u.button(if w.animate {
            tr("Пауза")
        } else {
            tr("Смотреть")
        })
        .clicked()
        {
            w.animate = !w.animate;
            w.scrub = true;
        }
        if u.button(tr("К правке")).clicked() {
            w.animate = false;
            w.scrub = false;
        }
        u.checkbox(&mut n.looping, tr("Цикл"));
        u.checkbox(&mut n.playing, tr("Автостарт"));
        if u.add(
            e::DragValue::new(&mut w.time)
                .range(0.0..=600.)
                .speed(0.02)
                .suffix(" с"),
        )
        .changed()
        {
            w.animate = false;
        }
        if u.add_enabled(!w.scrub, e::Button::new(tr("Записать позу")))
            .clicked()
        {
            n.key(w.time);
        }
        if u.button(tr("Удалить ключ")).clicked() {
            n.keys.retain(|k| (k.time - w.time).abs() > 0.001);
        }
    });
    let (r, response) = u.allocate_exact_size(
        e::vec2(u.available_width(), 45.),
        e::Sense::click_and_drag(),
    );
    let painter = u.painter_at(r);
    painter.rect_filled(r, 3., C::from_rgb(35, 40, 49));
    let range = end.max(w.time.ceil());
    let x = |t: f32| r.left() + 10. + (r.width() - 20.) * t / range;
    for j in 0..=10 {
        let t = j as f32 * range / 10.;
        painter.line_segment(
            [e::pos2(x(t), r.top()), e::pos2(x(t), r.bottom())],
            (1., C::from_gray(68)),
        );
        painter.text(
            e::pos2(x(t), r.top() + 3.),
            e::Align2::CENTER_TOP,
            format!("{t:.1}"),
            e::FontId::monospace(11.),
            C::LIGHT_GRAY,
        );
    }
    for k in &n.keys {
        let p = e::pos2(x(k.time), r.bottom() - 13.);
        let d = 6.;
        painter.add(e::Shape::convex_polygon(
            vec![
                p + e::vec2(-d, 0.),
                p + e::vec2(0., -d),
                p + e::vec2(d, 0.),
                p + e::vec2(0., d),
            ],
            C::GOLD,
            e::Stroke::NONE,
        ));
    }
    painter.vline(x(w.time), r.y_range(), (2., C::LIGHT_GREEN));
    if let Some(m) = response.interact_pointer_pos() {
        w.time =
            (((m.x - r.left() - 10.) / (r.width() - 20.).max(1.)).clamp(0., 1.) * range * 100.)
                .round()
                / 100.;
        if let Some(k) = n.keys.iter().find(|k| (x(k.time) - m.x).abs() < 6.) {
            w.time = k.time;
        }
        w.scrub = true;
        w.animate = false;
    }
    if w.scrub {
        u.horizontal(|u| {
            u.label(tr("Просмотр без изменения сцены"));
            if u.button(tr("Применить позу")).clicked() {
                if let Some(k) = n.sample(w.time) {
                    n.apply_frame(&k)
                }
                w.animate = false;
                w.scrub = false;
            }
        });
    } else {
        u.label(tr("Укажите секунду, измените трансформацию и запишите позу. Нажмите на шкалу для просмотра."));
    }
}
fn signals(u: &mut e::Ui, ed: &mut Editor) {
    let Some(i) = ed.sel else {
        u.label(tr("Выберите объект, в зону которого войдёт игрок."));
        return;
    };
    let s = &mut ed.p.scenes[ed.index];
    u.horizontal_wrapped(|u| {
        u.strong(&s.actors[i].name);
        u.label(tr("Когда игрок входит в габариты объекта"));
        u.menu_button(tr("+ Получатель"), |u| {
            e::ScrollArea::vertical().max_height(240.).show(u, |u| {
                for j in 0..s.actors.len() {
                    if i != j
                        && u.button(format!("{}   {}", j + 1, s.actors[j].name))
                            .clicked()
                    {
                        let _ = s.connect(i, j, Effect::Hide);
                        u.close();
                    }
                }
            });
        });
    });
    let list: Vec<_> = s.actors.iter().map(|n| (n.id, n.name.clone())).collect();
    e::ScrollArea::vertical().max_height(108.).show(u, |u| {
        let mut remove = None;
        for (k, c) in s.actors[i].links.iter_mut().enumerate() {
            u.horizontal(|u| {
                if let Some((j, (_, name))) = list.iter().enumerate().find(|(_, a)| a.0 == c.target)
                {
                    u.label(format!("{}   {}", j + 1, name));
                }
                for (ef, t) in [
                    (Effect::Hide, tr("Скрыть")),
                    (Effect::Show, tr("Показать")),
                    (Effect::Toggle, tr("Переключить")),
                    (Effect::Start, tr("Запустить движение")),
                    (Effect::Stop, tr("Остановить")),
                ] {
                    u.selectable_value(&mut c.effect, ef, t);
                }
                if u.button(tr("Отвязать")).clicked() {
                    remove = Some(k);
                }
            });
        }
        if let Some(k) = remove {
            s.actors[i].links.remove(k);
        }
    });
}
pub fn input(u: &mut e::Ui, project: &mut Project) {
    u.label(tr(
        "Назначения клавиш проекта. Занятые клавиши меняются местами.",
    ));
    u.horizontal_wrapped(|u| {
        for (i, label) in [tr("Вперёд"), tr("Влево"), tr("Назад"), tr("Вправо")]
            .iter()
            .enumerate()
        {
            u.label(*label);
            let mut key = project.bindings[i];
            e::ComboBox::from_id_salt(("bind", i))
                .width(75.)
                .selected_text(format!("{key:?}"))
                .show_ui(u, |u| {
                    for b in BUTTONS {
                        u.selectable_value(&mut key, b, format!("{b:?}"));
                    }
                });
            if key != project.bindings[i] {
                if let Some(j) = project.bindings.iter().position(|v| *v == key) {
                    project.bindings.swap(i, j)
                } else {
                    project.bindings[i] = key
                }
            }
        }
        if u.button(tr("Сбросить")).clicked() {
            project.bindings = defaults()
        }
    });
}
fn import(u: &mut e::Ui, ed: &mut Editor) {
    u.label(
        tr("Перетащите сцену .tscn или материал .tres или укажите её путь. Оригинал останется без изменений."),
    );
    u.horizontal(|u| {
        u.add(e::TextEdit::singleline(&mut ed.work.import).desired_width(460.));
        if u.button(tr("Импортировать в новую сцену")).clicked() {
            match rill::godot::read(std::path::Path::new(ed.work.import.trim())) {
                Ok((s, report)) => {
                    ed.index = ed.p.scenes.len();
                    ed.p.scenes.push(s);
                    ed.sel = None;
                    ed.work.report = report;
                    ed.target = Vec3::ZERO;
                    ed.zoom = 1.;
                }
                Err(m) => ed.work.report = vec![m],
            }
        }
    });
    e::ScrollArea::vertical().max_height(110.).show(u, |u| {
        for m in &ed.work.report {
            u.label(m);
        }
    });
}
fn diagnose(u: &mut e::Ui, ed: &mut Editor) {
    if u.button(tr("Проверить все сцены и файлы")).clicked() {
        ed.work.report = ed.p.diagnostics(&ed.dir);
    }
    e::ScrollArea::vertical().max_height(120.).show(u, |u| {
        for msg in &ed.work.report {
            u.label(RichText::new(msg).monospace());
        }
    });
}

#[cfg(test)]
mod layout_tests {
    use super::*;

    #[test]
    fn workspace_layouts_are_independent() {
        let mut work = Workbench::default();
        work.hide_tree = true;
        work.swap_docks = true;
        work.select_workspace(Workspace::Modeling);
        assert!(work.files_pane);
        assert_eq!(work.tab, 7);
        assert!(!work.hide_tree);
        assert!(!work.swap_docks);
        work.hide_inspector = true;
        work.select_workspace(Workspace::Scene);
        assert!(work.hide_tree);
        assert!(work.swap_docks);
        assert!(!work.hide_inspector);
        work.select_workspace(Workspace::Modeling);
        assert!(work.hide_inspector);
        work.reset_layout();
        assert!(!work.hide_inspector);
        work.reset_all_layouts();
        work.select_workspace(Workspace::Scene);
        assert!(!work.hide_tree);
        assert!(work.swap_docks);
    }

    #[test]
    fn layout_roundtrip_and_invalid_file() {
        let dir = std::env::temp_dir().join(format!("rill-layout-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut work = Workbench::default();
        work.restore_layout(&dir);
        work.persist_layout(&dir).unwrap();
        assert!(!dir.join(".rill/layout.json").exists());
        work.select_workspace(Workspace::Animation);
        work.hide_inspector = true;
        work.persist_layout(&dir).unwrap();

        let mut restored = Workbench::default();
        restored.restore_layout(&dir);
        assert_eq!(restored.workspace, Workspace::Animation);
        assert_eq!(restored.tab, 2);
        assert!(restored.hide_inspector);

        std::fs::write(dir.join(".rill/layout.json"), b"invalid").unwrap();
        let mut fallback = Workbench::default();
        fallback.restore_layout(&dir);
        assert_eq!(fallback.workspace, Workspace::Scene);
        std::fs::remove_dir_all(dir).unwrap();
    }
}

#[cfg(test)]
mod tiled_layout_tests {
    use super::*;
    #[test]
    fn pane_types_and_sizes_survive_workspace_switch() {
        let mut work = Workbench::default();
        work.select_workspace(Workspace::Scene);
        assert!(work.stacked() && work.swap_docks && !work.hide_bottom);
        assert_eq!(work.pane_kind(true), PaneKind::Hierarchy);
        assert_eq!(work.pane_kind(false), PaneKind::Properties);
        work.set_pane_kind(true, PaneKind::Assets);
        work.swap_panes();
        work.set_stacked(false);
        work.primary_width = 330.;
        work.set_split_ratio(0.62);
        work.select_workspace(Workspace::Modeling);
        work.select_workspace(Workspace::Scene);
        assert!(!work.stacked());
        assert_eq!(work.pane_kind(false), PaneKind::Assets);
        assert_eq!(work.primary_width, 330.);
        assert!((work.split_ratio() - 0.62).abs() < 0.01);
        work.reset_layout();
        assert!(work.stacked() && work.swap_docks && !work.hide_bottom);
        assert_eq!(work.pane_kind(true), PaneKind::Hierarchy);
    }
}

#[cfg(test)]
mod asset_filter_tests {
    use super::*;
    #[test]
    fn supported_asset_types() {
        assert!(AssetFilter::All.matches("Scout.glb"));
        assert!(AssetFilter::Model.matches("Scout.glb"));
        assert!(!AssetFilter::Model.matches("texture.png"));
        assert!(AssetFilter::Image.matches("texture.png"));
        assert!(AssetFilter::Audio.matches("music.ogg"));
    }
}

#[cfg(test)]
mod transform_constraint_tests {
    use super::*;

    #[test]
    fn move_axes_preserve_locked_coordinates() {
        let initial = Vec3::new(0.13, 1.17, 2.26);
        let candidate = Vec3::new(2.38, 4.3, -1.38);
        assert_eq!(
            move_position(
                initial,
                candidate,
                false,
                MoveAxis::Horizontal,
                Some(SnapStep::Quarter)
            ),
            Vec3::new(2.5, 1.17, 2.26)
        );
        assert_eq!(
            move_position(
                initial,
                candidate,
                true,
                MoveAxis::Vertical,
                Some(SnapStep::Half)
            ),
            Vec3::new(0.13, 4.5, 2.26)
        );
        assert_eq!(
            move_position(initial, candidate, false, MoveAxis::Free, None),
            Vec3::new(2.38, 1.17, -1.38)
        );
        assert_eq!(
            move_position(initial, Vec3::splat(f32::NAN), false, MoveAxis::Free, None),
            initial
        );
    }

    #[test]
    fn old_layouts_default_and_new_layouts_roundtrip() {
        let mut layout: PaneLayout = serde_json::from_str("{}").unwrap();
        assert_eq!(layout.move_axis, MoveAxis::Free);
        assert_eq!(layout.snap_step, SnapStep::Half);
        layout.move_axis = MoveAxis::Vertical;
        layout.snap_step = SnapStep::Quarter;
        let json = serde_json::to_string(&layout).unwrap();
        assert_eq!(serde_json::from_str::<PaneLayout>(&json).unwrap(), layout);
    }
}

#[cfg(test)]
mod toolbar_tests {
    use super::*;
    #[test]
    fn tools_reachable_once_and_active_always_visible() {
        let mut ids = GROUPS
            .iter()
            .flat_map(|(_, items)| items.iter().copied())
            .collect::<Vec<_>>();
        ids.sort();
        let count = tool_labels().len();
        assert_eq!(ids, (0..count).collect::<Vec<_>>());
        let mut work = Workbench::default();
        for id in 0..count {
            let visible = visible_tools(id);
            assert_eq!(visible.iter().filter(|&&tab| tab == id).count(), 1);
            assert!(visible.iter().all(|&tab| tab < count));
            let group = group_of(id);
            assert!(GROUPS[group].1.contains(&id));
            work.last_tool[group] = Some(id);
            assert_eq!(group_tool(&work, group), id);
        }
    }
    #[test]
    fn menu_reopens_current_tool_and_stops_scrubbing() {
        let mut work = Workbench::default();
        show_tab(&mut work, 2, false);
        work.scrub = true;
        work.animate = true;
        show_tab(&mut work, 2, true);
        assert!(work.hide_bottom && !work.scrub && !work.animate);
        show_tab(&mut work, 2, false);
        assert!(!work.hide_bottom);
        show_tab(&mut work, 15, false);
        assert_eq!(work.tab, 15);
    }
}
