use bevy::{
    camera::ScalingMode,
    input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll},
    prelude::*,
};
use bevy_egui::{EguiContexts, EguiPlugin, EguiPrimaryContextPass, egui as e};
use rill::{Node as Actor, Scene, *};
use std::path::PathBuf;
#[path = "command_palette.rs"]
mod command_palette;
#[path = "forma_ui.rs"]
mod forma_ui;
#[path = "graph_ui.rs"]
mod graph_ui;
#[path = "graphics_ui.rs"]
mod graphics_ui;
#[path = "launcher.rs"]
mod launcher;
#[path = "locale.rs"]
mod locale;
#[path = "navigation.rs"]
mod navigation;
#[path = "particle_ui.rs"]
mod particle_ui;
#[path = "physics_ui.rs"]
mod physics_ui;
#[path = "project_settings.rs"]
mod project_settings;
#[path = "studio_ui.rs"]
mod studio_ui;
#[path = "temporal.rs"]
mod temporal;
#[path = "theme.rs"]
mod theme;
use locale::tr;
#[path = "ecs_authoring.rs"]
mod ecs_authoring;
#[path = "ecs_authoring_ui.rs"]
mod ecs_authoring_ui;
#[path = "native_workspace.rs"]
mod native_workspace;
#[path = "rust_lsp.rs"]
mod rust_lsp;
#[path = "rust_queries.rs"]
mod rust_queries;
#[path = "rust_source.rs"]
mod rust_source;
#[path = "rust_source_ui.rs"]
mod rust_source_ui;
#[path = "rust_tools.rs"]
mod rust_tools;
#[path = "script_ui.rs"]
mod script_ui;
#[path = "ui.rs"]
mod ui;
#[path = "workbench.rs"]
mod workbench;
#[derive(Resource)]
struct Editor {
    work: workbench::Workbench,
    rust_tools: rust_tools::Panel,
    p: Project,
    dir: PathBuf,
    index: usize,
    sel: Option<usize>,
    run: Option<Run>,
    standalone: bool,
    revision: u64,
    undo: Vec<(Project, usize)>,
    redo: Vec<(Project, usize)>,
    saved: Project,
    drag: Option<(Project, Vec3)>,
    viewport: e::Rect,
    target: Vec3,
    angles: Vec2,
    zoom: f32,
    grid: bool,
    snap: bool,
    info: String,
    search: String,

    plan: bool,
    manager: bool,
    settings: Option<project_settings::Draft>,
    files: Vec<String>,
    styled: bool,
    editing: Option<Project>,
}
impl Editor {
    fn new(p: Project, dir: PathBuf, standalone: bool) -> Self {
        let index = p.start;
        let run = standalone.then(|| Run::start(&p, index));
        let plan = p.scenes[index].platform.is_some() || p.scenes[index].flat;
        let mut ed = Self {
            work: default(),
            rust_tools: default(),
            saved: p.clone(),
            p,
            dir,
            index,
            sel: None,
            run,
            standalone,
            revision: 1,
            undo: vec![],
            redo: vec![],
            drag: None,
            viewport: e::Rect::NOTHING,
            target: Vec3::ZERO,
            angles: Vec2::new(-0.45, 0.88),
            zoom: 1.,
            grid: true,
            snap: true,
            info: tr("Готово").into(),
            search: String::new(),

            plan,
            manager: false,
            settings: None,
            files: vec![],
            styled: false,
            editing: None,
        };
        if !standalone {
            ed.work.select_workspace(workbench::Workspace::Scene);
            ed.work.restore_layout(&ed.dir);
            if ed.work.workspace == workbench::Workspace::Modeling {
                ed.plan = false;
            }
        }
        ed.refresh();
        ed
    }
    fn switch_workspace(&mut self, workspace: workbench::Workspace) {
        if self.work.workspace == workspace {
            return;
        }
        self.work.select_workspace(workspace);
        if workspace == workbench::Workspace::Modeling {
            self.plan = false;
        } else if workspace == workbench::Workspace::Scene {
            self.plan = self.scene().platform.is_some();
        }
    }
    fn refresh(&mut self) {
        self.work.asset_details = None;
        self.work.asset_clip = None;
        self.files = std::fs::read_dir(self.dir.join("assets"))
            .into_iter()
            .flatten()
            .flatten()
            .filter(|f| f.file_type().is_ok_and(|kind| kind.is_file()))
            .filter_map(|f| f.file_name().into_string().ok())
            .filter(|f| asset(f))
            .collect();
        self.files.sort()
    }
    fn remember(&mut self, old: Project, index: usize) {
        if old == self.p {
            return;
        }
        if self.undo.len() >= 64 {
            self.undo.remove(0);
        }
        self.undo.push((old, index));
        self.redo.clear();
    }
    fn history(&mut self, undo: bool) {
        let (a, b) = if undo {
            (&mut self.undo, &mut self.redo)
        } else {
            (&mut self.redo, &mut self.undo)
        };
        if let Some((p, i)) = a.pop() {
            b.push((std::mem::replace(&mut self.p, p), self.index));
            self.index = i;
            self.sel = None;
            self.revision += 1;
        }
    }
    fn scene(&self) -> &Scene {
        self.run
            .as_ref()
            .map_or(&self.p.scenes[self.index], |r| &r.scene)
    }
    fn play(&mut self) {
        match self.p.validate().and_then(|_| self.p.check_scripts()) {
            Ok(()) => {
                self.work.debug = default();
                self.run = Some(Run::start(&self.p, self.index));
                self.revision += 1
            }
            Err(s) => self.info = s,
        }
    }
    fn save(&mut self) {
        self.info = match self.p.save(&self.dir) {
            Ok(()) => {
                self.saved = self.p.clone();
                tr("Сохранено").into()
            }
            Err(s) => s,
        }
    }
}
fn main() -> std::result::Result<(), String> {
    locale::init();
    let exe = std::env::current_exe().map_err(err)?;
    let home = exe.parent().unwrap();
    let mut args = std::env::args().skip(1);
    let cmd = args.next().unwrap_or_default();
    let packaged = home.join("run.rill").is_file();
    if !packaged && cmd.is_empty() {
        return launcher::run();
    }
    let dir = if packaged {
        home.to_owned()
    } else {
        PathBuf::from(args.next().ok_or("Missing project path")?)
    };
    if !packaged {
        match cmd.as_str() {
            "--forma" => {
                let script = PathBuf::from(args.next().ok_or("Missing Forma script")?);
                let name = args.next().ok_or("Missing output GLB name")?;
                let program = args.next().unwrap_or_else(|| "forma".into());
                Project::load(&dir)?;
                let code = std::fs::read_to_string(script).map_err(err)?;
                println!("{}", forma::generate(&dir, &program, &name, &code)?);
                return Ok(());
            }
            "--import-godot" => {
                let out = PathBuf::from(args.next().ok_or("Missing destination")?);
                let (s, notes) = rill::godot::read(&dir)?;
                let mut p = Project::template(&s.name, false);
                p.scenes[0] = s;
                std::fs::create_dir(&out).map_err(err)?;
                p.save(&out)?;
                let report = notes.join("\n");
                std::fs::write(out.join("import-report.txt"), &report).map_err(err)?;
                println!("{report}");
                return Ok(());
            }
            "--platform" | "--new" | "--demo" | "--gate" | "--delay" => {
                let name = dir
                    .file_name()
                    .ok_or("Missing directory name")?
                    .to_string_lossy();
                std::fs::create_dir_all(dir.parent().ok_or("Missing parent")?).map_err(err)?;
                std::fs::create_dir(&dir).map_err(err)?;
                return if cmd == "--platform" {
                    platform::example(&name)
                } else if cmd == "--delay" {
                    scripts::example(&name)
                } else if cmd == "--gate" {
                    gate_example(&name)
                } else {
                    Project::template(&name, cmd == "--demo")
                }
                .save(&dir);
            }
            "--export" => {
                return Project::load(&dir)?
                    .export(
                        &dir,
                        &PathBuf::from(args.next().ok_or("Missing destination")?),
                        &exe,
                    )
                    .map(|_| ());
            }

            "--edit" | "--play" | "--check" | "--simulate" => {}
            _ => {
                return Err(
                    "rill [--new|--platform|--demo|--delay|--gate|--import-godot|--edit|--play|--check|--simulate|--export|--forma] PROJECT [OUTPUT]".into(),
                );
            }
        }
    }
    let dir = dir.canonicalize().map_err(err)?;
    let p = Project::load(&dir)?;
    if cmd == "--simulate" {
        p.check_scripts()?;
        let mut r = Run::start(&p, p.start);
        let mut total = 0;
        for part in args.next().unwrap_or_else(|| "idle=60".into()).split(',') {
            let (action, duration) = part
                .split_once('=')
                .ok_or("Expected right=36,idle=125,right=180")?;
            let ticks = duration.parse::<u32>().map_err(err)?;
            if ticks == 0 || ticks > 36000 - total {
                return Err("Expected 1..36000 ticks total".into());
            }
            let (walk, jump) = action
                .strip_suffix("+space")
                .map_or((action, action == "space"), |d| (d, true));
            let movement = match walk {
                "left" => Vec3::NEG_X,
                "right" => Vec3::X,
                "up" => Vec3::NEG_Z,
                "down" => Vec3::Z,
                "idle" | "space" => Vec3::ZERO,
                _ => return Err(format!("Unknown action {action}")),
            };
            for _ in 0..ticks {
                if r.won {
                    break;
                }
                r.tick_action(&p, movement, jump);
                total += 1;
                if r.scripts.errors > 0 {
                    return Err(r.scripts.console.back().cloned().unwrap_or_default());
                }
            }
        }
        for line in &r.scripts.console {
            println!("{line}");
        }
        println!(
            "ticks={total} score={} events={} won={}",
            r.score, r.events, r.won
        );
        return Ok(());
    }
    if cmd == "--check" || cmd == "--play" || packaged {
        p.check_scripts()?;
    }
    if cmd == "--check" {
        println!("OK {} • {} scenes", p.title, p.scenes.len());
        return Ok(());
    }
    let standalone = packaged || cmd == "--play";
    let mut app = build_app(p, dir, standalone);
    let trace_shutdown =
        standalone && cfg!(windows) && std::env::var("GITHUB_ACTIONS").as_deref() == Ok("true");
    if trace_shutdown {
        app.add_systems(Last, trace_portable_exit_at_last);
        use bevy::render::renderer::{RenderGraph, RenderGraphSystems};
        use bevy::render::{Render, RenderApp, RenderSystems};
        if let Some(render_app) = app.get_sub_app_mut(RenderApp) {
            render_app.add_systems(
                Render,
                (
                    trace_portable_render_submit.before(RenderSystems::Render),
                    trace_portable_render_tail
                        .after(RenderSystems::Render)
                        .before(RenderSystems::Cleanup),
                    trace_portable_render_done.after(RenderSystems::PostCleanup),
                ),
            );
            render_app.add_systems(
                RenderGraph,
                (
                    trace_portable_graph_begin.before(RenderGraphSystems::Begin),
                    trace_portable_graph_end.after(RenderGraphSystems::Finish),
                ),
            );
        }
        app.insert_resource(PortableShutdownProbe("main_world_drop"));
    }
    let result = app.run();
    if trace_shutdown {
        eprintln!(
            "PORTABLE_UI_TRACE runner_return result={result:?} utc_ms={}",
            trace_utc_ms()
        );
        drop(app);
        eprintln!(
            "PORTABLE_UI_TRACE app_drop_complete utc_ms={}",
            trace_utc_ms()
        );
    }
    Ok(())
}

fn trace_utc_ms() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
}

static TRACE_PORTABLE_EXIT: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

#[derive(Resource)]
struct PortableShutdownProbe(&'static str);

impl Drop for PortableShutdownProbe {
    fn drop(&mut self) {
        eprintln!("PORTABLE_UI_TRACE {} utc_ms={}", self.0, trace_utc_ms());
    }
}

fn trace_portable_render_submit(cache: Res<bevy::render::render_resource::PipelineCache>) {
    if TRACE_PORTABLE_EXIT.load(std::sync::atomic::Ordering::Relaxed) {
        // This public counter covers retained waiting entries, not the private
        // new-pipeline queue. Zero is not evidence that no pipeline work ran.
        eprintln!(
            "PORTABLE_UI_TRACE render_submit utc_ms={} waiting_pipelines={}",
            trace_utc_ms(),
            cache.waiting_pipelines().count()
        );
    }
}

fn trace_portable_graph_begin(
    cameras: Query<&bevy::render::camera::ExtractedCamera>,
    cache: Res<bevy::render::render_resource::PipelineCache>,
) {
    if TRACE_PORTABLE_EXIT.load(std::sync::atomic::Ordering::Relaxed) {
        eprintln!(
            "PORTABLE_UI_TRACE graph_begin cameras={} utc_ms={} waiting_pipelines={}",
            cameras.iter().count(),
            trace_utc_ms(),
            cache.waiting_pipelines().count()
        );
    }
}

fn trace_portable_graph_end() {
    if TRACE_PORTABLE_EXIT.load(std::sync::atomic::Ordering::Relaxed) {
        eprintln!("PORTABLE_UI_TRACE graph_end utc_ms={}", trace_utc_ms());
    }
}

fn trace_portable_render_tail() {
    if TRACE_PORTABLE_EXIT.load(std::sync::atomic::Ordering::Relaxed) {
        eprintln!("PORTABLE_UI_TRACE render_tail utc_ms={}", trace_utc_ms());
    }
}

fn trace_portable_render_done() {
    if TRACE_PORTABLE_EXIT.load(std::sync::atomic::Ordering::Relaxed) {
        eprintln!("PORTABLE_UI_TRACE render_done utc_ms={}", trace_utc_ms());
    }
}

fn trace_portable_exit_at_last(mut messages: MessageReader<AppExit>) {
    for exit in messages.read() {
        TRACE_PORTABLE_EXIT.store(true, std::sync::atomic::Ordering::Relaxed);
        eprintln!(
            "PORTABLE_UI_TRACE last_observed_exit result={exit:?} utc_ms={}",
            trace_utc_ms()
        );
    }
}

pub(crate) fn build_app(p: Project, dir: PathBuf, standalone: bool) -> App {
    locale::init();
    let title = if standalone {
        p.title.clone()
    } else {
        format!("Bevy Editor · {} · Unofficial edition", p.title)
    };
    let mut app = App::new();
    app.add_plugins((
        DefaultPlugins
            .set(AssetPlugin {
                file_path: dir.join("assets").to_string_lossy().into(),
                ..default()
            })
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title,
                    resolution: (1440, 900).into(),
                    ..default()
                }),
                ..default()
            }),
        EguiPlugin::default(),
        avian3d::prelude::PhysicsPlugins::default(),
        bevy_hanabi::HanabiPlugin,
    ))
    .register_type::<Actor>()
    .insert_resource(graphics_ui::Graphics::new(&dir, standalone))
    .insert_resource(Editor::new(p, dir, standalone))
    .insert_resource(Time::<Fixed>::from_hz(60.))
    .insert_resource(GlobalAmbientLight {
        brightness: 550.,
        ..default()
    })
    .add_systems(Startup, setup)
    .add_systems(FixedUpdate, (simulate, physics_ui::clock).chain())
    .add_systems(PreUpdate, particle_ui::clock)
    .add_systems(
        Update,
        (maintenance, camera, render, animate_locomotion).chain(),
    )
    .add_systems(
        Update,
        (graphics_ui::apply, temporal::update).chain().after(camera),
    )
    .add_systems(EguiPrimaryContextPass, (panels, graphics_ui::draw).chain());
    if !standalone {
        app.add_systems(Startup, launcher::window_icon);
    }
    app
}
fn panels(
    mut contexts: EguiContexts,
    mut ed: ResMut<Editor>,
    mut exit: MessageWriter<AppExit>,
    mut smoke_trace: Local<PortableUiTrace>,
    mut views: Query<&mut Camera, With<temporal::GameView>>,
    nodes: Query<(
        Entity,
        &StableNode,
        &Transform,
        &Visibility,
        Option<&Mesh3d>,
        Option<&MeshMaterial3d<StandardMaterial>>,
        Option<&PointLight>,
        Option<&WorldAssetRoot>,
        Option<&ModelAnimation>,
        Option<&avian3d::prelude::RigidBody>,
        Option<&avian3d::prelude::Collider>,
    )>,
) -> bevy::prelude::Result {
    let selected = ed.sel.and_then(|i| ed.scene().actors.get(i)).map(|a| a.id);
    ed.work.ecs = selected.and_then(|id| {
        nodes.iter().find(|(_, stable, ..)| stable.0 == id).map(
            |(entity, _, xf, visible, mesh, material, light, root, animation, body, collider)| {
                studio_ui::EcsSnapshot {
                    id,
                    entity: format!("{entity:?}"),
                    translation: xf.translation,
                    scale: xf.scale,
                    visibility: format!("{visible:?}"),
                    mesh: mesh.is_some(),
                    material: material.is_some(),
                    light: light.is_some(),
                    world_root: root.is_some(),
                    animation: animation.is_some(),
                    rigid_body: body.map(|b| format!("{b:?}")),
                    collider: collider.is_some(),
                }
            },
        )
    });
    let ctx = contexts.ctx_mut()?;
    if ed.standalone && smoke_trace.enabled {
        smoke_trace.sample(ctx);
    }
    if ui::draw(ctx, &mut ed) {
        // AppExit is observed after this update. Do not extract another game
        // view while the window is already closing; in-flight work still drains.
        for mut camera in &mut views {
            camera.is_active = false;
        }
        if ed.standalone && smoke_trace.enabled {
            eprintln!(
                "PORTABLE_UI_TRACE app_exit frame={} utc_ms={}",
                smoke_trace.frame,
                trace_utc_ms()
            );
        }
        exit.write(AppExit::Success);
    }
    Ok(())
}
// Bounded diagnostics for the interactive Windows CI smoke, not normal exports.
struct PortableUiTrace {
    enabled: bool,
    frame: u64,
    last_heartbeat: Option<std::time::Instant>,
}

impl Default for PortableUiTrace {
    fn default() -> Self {
        Self {
            enabled: cfg!(windows) && std::env::var("GITHUB_ACTIONS").as_deref() == Ok("true"),
            frame: 0,
            last_heartbeat: None,
        }
    }
}

impl PortableUiTrace {
    fn sample(&mut self, ctx: &bevy_egui::egui::Context) {
        use bevy_egui::egui::{Event, Key};
        use std::time::{Duration, Instant};
        self.frame += 1;
        let now = Instant::now();
        let heartbeat = self
            .last_heartbeat
            .is_none_or(|last| now.duration_since(last) >= Duration::from_secs(2));
        if heartbeat {
            self.last_heartbeat = Some(now);
        }
        let (button_events, escape_events) = ctx.input(|input| {
            (
                input
                    .events
                    .iter()
                    .filter(|e| matches!(e, Event::PointerButton { .. }))
                    .count(),
                input
                    .events
                    .iter()
                    .filter(|e| {
                        matches!(
                            e,
                            Event::Key {
                                key: Key::Escape,
                                ..
                            }
                        )
                    })
                    .count(),
            )
        });
        if heartbeat || button_events > 0 || escape_events > 0 {
            eprintln!(
                "PORTABLE_UI_TRACE frame={} heartbeat={heartbeat} button_events={button_events} escape_events={escape_events} wants_keyboard={}",
                self.frame,
                ctx.egui_wants_keyboard_input(),
            );
        }
    }
}

fn maintenance(
    mut events: MessageReader<FileDragAndDrop>,
    mut ed: ResMut<Editor>,
    time: Res<Time>,
    mut last: Local<f32>,
    mut snapshot: Local<Option<Project>>,
) {
    if ed.standalone || ed.run.is_some() || ed.manager {
        events.clear();
        return;
    }
    for event in events.read() {
        if let FileDragAndDrop::DroppedFile { path_buf, .. } = event {
            if path_buf
                .extension()
                .is_some_and(|x| x == "tscn" || x == "tres")
            {
                ed.work.tab = 5;
                ed.work.hide_bottom = false;
                ed.work.focus_mode = false;
                ed.work.code = false;
                ed.work.import = path_buf.display().to_string();
                ed.work.report.clear();
                continue;
            }
            ed.info = match rill::import_asset(path_buf, &ed.dir) {
                Ok(name) => {
                    ed.refresh();
                    ed.work.selected_asset = Some(name.clone());
                    ed.work.file_filter.clear();
                    ed.work.asset_filter = workbench::AssetFilter::All;
                    ed.work.tab = 8;
                    ed.work.hide_bottom = false;
                    ed.work.focus_mode = false;
                    ed.work.code = false;
                    format!("{}: {name}", tr("Импортировано"))
                }
                Err(e) => e,
            };
        }
    }
    if time.elapsed_secs() - *last >= 30. {
        *last = time.elapsed_secs();
        if ed.p != ed.saved && snapshot.as_ref() != Some(&ed.p) {
            match ed.p.save(&ed.dir.join(".recovery")) {
                Ok(()) => {
                    *snapshot = Some(ed.p.clone());
                    ed.info = tr("Резервная копия   /   .recovery").into()
                }
                Err(e) => ed.info = e,
            }
        }
    }
}
fn simulate(mut ed: ResMut<Editor>, keys: Res<ButtonInput<KeyCode>>) {
    let ed = &mut *ed;
    if let Some(r) = &mut ed.run {
        let i = r.index;
        r.tick_action(
            &ed.p,
            workbench::movement(&ed.p.bindings, &keys),
            keys.pressed(KeyCode::Space),
        );
        if r.index != i {
            ed.revision += 1
        }
    }
}
fn setup(mut c: Commands) {
    c.spawn((
        temporal::GameView,
        Camera3d::default(),
        Transform::default(),
        Msaa::Off,
    ));
    c.spawn((
        DirectionalLight {
            illuminance: 11500.,
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_xyz(6., 12., 8.).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}
#[derive(Component)]
struct Item(usize);
#[derive(Component)]
struct Music;
#[derive(Component)]
pub struct StableNode(pub uuid::Uuid);
fn pose(a: &Actor, pos: Vec3, side: bool) -> Transform {
    Transform::from_translation(pos)
        .with_scale(a.size)
        .with_rotation(if side && a.shape == Shape::Sprite {
            Quat::from_rotation_z(a.yaw.to_radians())
        } else {
            Quat::from_rotation_y(a.yaw.to_radians())
        })
}
fn rgb([r, g, b]: [u8; 3]) -> Color {
    Color::srgb_u8(r, g, b)
}
fn render(
    mut c: Commands,
    ed: Res<Editor>,
    mut rev: Local<u64>,
    mut old: Query<(
        Entity,
        &Item,
        &StableNode,
        &mut Transform,
        &mut Visibility,
        Option<&avian3d::prelude::RigidBody>,
    )>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
    mut effects: ResMut<Assets<bevy_hanabi::EffectAsset>>,
    assets: Res<AssetServer>,
    mut clear: ResMut<ClearColor>,
    music: Query<Entity, With<Music>>,
) {
    let preview = ed.preview();
    let s = preview.as_ref().unwrap_or_else(|| ed.scene());
    if *rev == ed.revision {
        for (_, id, stable, mut xf, mut visible, body) in &mut old {
            if let Some(a) = s.actors.get(id.0).filter(|a| a.id == stable.0) {
                if body != Some(&avian3d::prelude::RigidBody::Dynamic) {
                    *xf = pose(a, s.world(id.0), s.platform.is_some());
                }
                *visible = if a.visible {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                };
            }
        }
        return;
    }
    *rev = ed.revision;
    for (e, ..) in &old {
        c.entity(e).despawn();
    }
    for e in &music {
        c.entity(e).despawn();
    }
    if ed.run.is_some() && !s.music.is_empty() {
        c.spawn((
            Music,
            AudioPlayer::new(assets.load(s.music.clone())),
            PlaybackSettings::LOOP,
        ));
    }
    clear.0 = rgb(s.background);
    let mut emitter_count = 0;
    for (i, a) in s.actors.iter().enumerate() {
        let mut entity = c.spawn((
            Item(i),
            StableNode(a.id),
            pose(a, s.world(i), s.platform.is_some()),
            if a.visible {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            },
        ));
        if ed.run.is_some()
            && emitter_count < 64
            && let Some(settings) = a.particles.as_ref().filter(|p| p.valid())
        {
            let handle = effects.add(particle_ui::effect(settings));
            entity.with_children(|parent| {
                parent.spawn((
                    bevy_hanabi::ParticleEffect::new(handle),
                    Transform::default(),
                ));
            });
            emitter_count += 1;
        }
        if ed.run.is_some() && a.visible && physics_config::supported(s, i, a.physics.body) {
            physics_ui::attach(&mut entity, a);
        }
        match a.shape {
            Shape::Model if !a.file.is_empty() => {
                entity.insert(WorldAssetRoot(
                    assets.load(GltfAssetLabel::Scene(0).from_asset(a.file.clone())),
                ));
                if let Some(clip) = a.model_animation
                    && let Ok(names) = forma::animation_names(&ed.dir.join("assets").join(&a.file))
                    && clip < names.len()
                {
                    let mut clips = vec![clip];
                    if let Some(moving) = a
                        .model_move_animation
                        .filter(|m| *m != clip && *m < names.len())
                    {
                        clips.push(moving);
                    }
                    let (graph, indices) =
                        AnimationGraph::from_clips(clips.into_iter().map(|clip| {
                            assets.load(GltfAssetLabel::Animation(clip).from_asset(a.file.clone()))
                        }));
                    entity
                        .insert(ModelAnimation {
                            graph: graphs.add(graph),
                            index: indices[0],
                            moving: indices.get(1).copied(),
                            repeat: a.model_animation_loop,
                            motion: logic_graph::MotionState::default(),
                            previous: s.world(i),
                        })
                        .observe(start_model_animation);
                }
            }
            Shape::Light => {
                entity.insert(PointLight {
                    color: rgb(a.tint),
                    intensity: 400000.,
                    range: 24.,
                    ..default()
                });
            }
            Shape::Sprite => {
                let mat = mats.add(StandardMaterial {
                    base_color: rgb(a.tint),
                    unlit: true,
                    alpha_mode: AlphaMode::Blend,
                    cull_mode: None,
                    base_color_texture: (!a.file.is_empty()).then(|| assets.load(a.file.clone())),
                    ..default()
                });
                entity.insert((
                    Mesh3d(if s.platform.is_some() {
                        meshes.add(Rectangle::new(1., 1.))
                    } else {
                        meshes.add(Plane3d::default().mesh().size(1., 1.))
                    }),
                    MeshMaterial3d(mat),
                ));
            }
            Shape::Group => {}
            _ => {
                let mesh = match a.shape {
                    Shape::Sphere => meshes.add(Sphere::new(0.5)),
                    Shape::Cylinder => meshes.add(Cylinder::new(0.5, 1.)),
                    _ => meshes.add(Cuboid::default()),
                };
                let mat = mats.add(StandardMaterial {
                    base_color: rgb(a.tint),
                    metallic: a.metallic,
                    perceptual_roughness: a.roughness,
                    base_color_texture: (!a.file.is_empty()).then(|| assets.load(a.file.clone())),
                    ..default()
                });
                entity.insert((Mesh3d(mesh), MeshMaterial3d(mat)));
            }
        }
    }
}
#[derive(Component)]
struct ModelAnimation {
    graph: Handle<AnimationGraph>,
    index: AnimationNodeIndex,
    moving: Option<AnimationNodeIndex>,
    repeat: bool,
    motion: logic_graph::MotionState,
    previous: Vec3,
}
fn start_model_animation(
    ready: On<bevy::world_serialization::WorldInstanceReady>,
    mut commands: Commands,
    children: Query<&Children>,
    animations: Query<&ModelAnimation>,
    mut players: Query<&mut AnimationPlayer>,
) {
    if let Ok(animation) = animations.get(ready.entity) {
        for child in children.iter_descendants(ready.entity) {
            if let Ok(mut player) = players.get_mut(child) {
                let mut transitions = AnimationTransitions::new();
                let active = transitions.play(
                    &mut player,
                    animation.index,
                    std::time::Duration::from_millis(150),
                );
                if animation.repeat {
                    active.repeat();
                }
                commands
                    .entity(child)
                    .insert((AnimationGraphHandle(animation.graph.clone()), transitions));
            }
        }
    }
}
/// Choose idle/move from actual displacement, with a grace interval between simulation ticks.
fn animate_locomotion(
    time: Res<Time>,
    ed: Res<Editor>,
    mut roots: Query<(Entity, &Transform, &mut ModelAnimation)>,
    children: Query<&Children>,
    mut players: Query<(&mut AnimationPlayer, &mut AnimationTransitions)>,
) {
    for (root, xf, mut animation) in &mut roots {
        let Some(moving) = animation.moving else {
            continue;
        };
        let distance = xf.translation.distance(animation.previous);
        animation.previous = xf.translation;
        let active = ed.run.as_ref().is_some_and(|run| !run.paused && !run.won);
        let is_moving = animation.motion.update(active, distance, time.delta_secs());
        let target = if is_moving { moving } else { animation.index };
        for child in children.iter_descendants(root) {
            if let Ok((mut player, mut transitions)) = players.get_mut(child)
                && transitions.get_main_animation() != Some(target)
            {
                let clip =
                    transitions.play(&mut player, target, std::time::Duration::from_millis(150));
                if is_moving || animation.repeat {
                    clip.repeat();
                }
            }
        }
    }
}

fn camera(
    mut q: Single<
        (&Camera, &GlobalTransform, &mut Transform, &mut Projection),
        With<temporal::GameView>,
    >,
    mut ed: ResMut<Editor>,
    window: Single<&Window>,
    mut cursor: Single<&mut bevy::window::CursorOptions>,
    mut flying: Local<bool>,
    buttons: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    scroll: Res<AccumulatedMouseScroll>,
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    mut g: Gizmos,
) {
    let (cam, global, xf, projection) = &mut *q;
    let ed = &mut *ed;
    let play = ed.run.is_some();
    let side = play && ed.scene().platform.is_some();
    let flat = play && (side || ed.scene().flat);
    let target = if side && ed.scene().platform.unwrap().follow {
        let s = ed.scene();
        s.actors
            .iter()
            .position(|a| a.visible && a.role == Role::Player)
            .map_or(Vec3::ZERO, |i| {
                platform::camera_target(s.world(i), s.distance)
            })
    } else if play {
        Vec3::ZERO
    } else {
        ed.target
    };
    let distance = ed.scene().distance * if play { 1. } else { ed.zoom };
    let rot = if side {
        Quat::IDENTITY
    } else if flat {
        Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)
    } else if play {
        Quat::from_rotation_x(-0.85)
    } else {
        navigation::rotation(ed.angles)
    };
    **xf = Transform::from_translation(target + rot * Vec3::Z * distance).with_rotation(rot);
    **projection = if flat {
        Projection::Orthographic(OrthographicProjection {
            scaling_mode: ScalingMode::FixedVertical {
                viewport_height: distance * 0.75,
            },
            ..OrthographicProjection::default_3d()
        })
    } else {
        Projection::Perspective(default())
    };
    let blocked = play
        || !window.focused
        || ed.work.add.is_some()
        || ed.work.palette.open
        || ed.work.code
        || ed.plan
        || ed.manager
        || (ed.work.tab == 2 && ed.work.scrub);
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    if *flying {
        if blocked || !buttons.pressed(MouseButton::Right) || keys.just_pressed(KeyCode::Escape) {
            cursor.grab_mode = bevy::window::CursorGrabMode::None;
            cursor.visible = true;
            *flying = false;
        } else {
            navigation::fly(ed, &keys, motion.delta, time.delta_secs(), shift);
        }
    }
    if blocked {
        return;
    }
    if ed.grid {
        for j in -40..=40 {
            let n = j as f32;
            let col = if j % 5 == 0 {
                Color::srgba(0.42, 0.42, 0.43, 0.55)
            } else {
                Color::srgba(0.28, 0.28, 0.29, 0.32)
            };
            g.line(Vec3::new(n, 0., -40.), Vec3::new(n, 0., 40.), col);
            g.line(Vec3::new(-40., 0., n), Vec3::new(40., 0., n), col);
        }
    }
    if let Some(i) = ed.sel {
        let s = ed.scene();
        g.cube(
            pose(&s.actors[i], s.world(i), s.platform.is_some()),
            Color::srgb(1., 0.62, 0.1),
        );
    }
    if !buttons.pressed(MouseButton::Left)
        && let Some((p, _)) = ed.drag.take()
    {
        ed.remember(p, ed.index)
    }
    if *flying {
        return;
    }
    let Some(point) = window
        .cursor_position()
        .filter(|v| ed.viewport.contains(e::pos2(v.x, v.y)))
    else {
        return;
    };
    if !flat && navigation::area(ed.viewport).contains(e::pos2(point.x, point.y)) {
        return;
    }
    let middle = buttons.pressed(MouseButton::Middle);
    let orbit = middle
        || buttons.pressed(MouseButton::Left)
            && keys.any_pressed([KeyCode::AltLeft, KeyCode::AltRight]);
    if buttons.just_pressed(MouseButton::Right) {
        *flying = true;
        cursor.visible = false;
        cursor.grab_mode = bevy::window::CursorGrabMode::Locked;
        return;
    }
    if orbit {
        if shift {
            let scale =
                distance * 2. * (std::f32::consts::FRAC_PI_8).tan() / window.height().max(1.);
            ed.target += rot * Vec3::new(-motion.delta.x, motion.delta.y, 0.) * scale;
        } else {
            navigation::rotate(&mut ed.angles, motion.delta);
        }
        return;
    }
    let lines = match scroll.unit {
        bevy::input::mouse::MouseScrollUnit::Line => scroll.delta.y,
        _ => scroll.delta.y / 40.,
    };
    ed.zoom = (ed.zoom * (-lines * 0.12).exp()).clamp(0.025, 30.);
    let Ok(ray) = cam.viewport_to_world(global, point) else {
        return;
    };
    let s = &mut ed.p.scenes[ed.index];
    if buttons.just_pressed(MouseButton::Left) {
        ed.sel = (0..s.actors.len())
            .filter(|&i| s.actors[i].visible && s.actors[i].shape != Shape::Group)
            .filter_map(|i| {
                let a = &s.actors[i];
                let inv = pose(a, Vec3::ZERO, s.platform.is_some()).rotation.inverse();
                let o = inv * (ray.origin - s.world(i));
                let d = inv * ray.direction.as_vec3();
                let lo = (-a.size * 0.5 - o) / d;
                let hi = (a.size * 0.5 - o) / d;
                let t = lo.min(hi).max_element().max(0.);
                (lo.max(hi).min_element() >= t).then_some((i, t))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|a| a.0);
    }
    use workbench::Mode;
    if ed.work.mode == Mode::Select {
        return;
    }
    if matches!(ed.work.mode, Mode::Scale | Mode::Rotate) {
        if let Some(i) = ed.sel
            && buttons.pressed(MouseButton::Left)
        {
            if buttons.just_pressed(MouseButton::Left) {
                ed.drag = Some((ed.p.clone(), Vec3::X * point.x));
            } else if let Some((initial, start)) = &ed.drag {
                ed.work.mode.drag(
                    &mut s.actors[i],
                    &initial.scenes[ed.index].actors[i],
                    point.x - start.x,
                    ed.snap,
                );
            }
        }
        return;
    }
    if let Some(i) = ed.sel
        && buttons.pressed(MouseButton::Left)
        && let Some(v) = ray.plane_intersection_point(s.world(i), InfinitePlane3d::new(Dir3::Y))
    {
        if buttons.just_pressed(MouseButton::Left) {
            let offset = s.actors[i].pos - v;
            ed.drag = Some((ed.p.clone(), offset))
        } else if let Some((initial, offset)) = &ed.drag
            && motion.delta != Vec2::ZERO
        {
            s.actors[i].pos = workbench::move_position(
                initial.scenes[ed.index].actors[i].pos,
                v + *offset,
                false,
                ed.work.move_axis,
                ed.snap.then_some(ed.work.snap_step),
            );
        }
    }
}
#[cfg(test)]
#[path = "preview_test.rs"]
mod preview_test;
#[test]
fn layout() {
    let mut ed = Editor::new(
        Project::template("First Light", true),
        PathBuf::new(),
        false,
    );
    ed.sel = Some(7);
    ed.plan = true;
    preview_test::capture("Rill", |ctx| {
        ui::draw(ctx, &mut ed);
    });
    assert!(ed.viewport.width() > 700.);
}
#[test]
fn isolated_play() {
    let mut ed = Editor::new(Project::template("New", true), PathBuf::new(), false);
    ed.play();
    for _ in 0..30 {
        ed.run.as_mut().unwrap().tick(&ed.p, Vec3::X);
    }
    assert_ne!(ed.scene().actors, ed.p.scenes[0].actors);
    ed.run = None;
    assert_eq!(ed.p, ed.saved)
}
#[test]
fn editor_panels_and_undo() {
    let mut ed = Editor::new(gate_example("Switchyard"), PathBuf::new(), false);
    ed.sel = Some(2);
    ed.plan = true;
    for tab in [2, 3, 1, 4, 5, 6] {
        ed.work.hide_bottom = false;
        ed.work.tab = tab;
        if tab == 2 {
            ed.work.scrub = true;
            ed.work.time = 0.5;
            assert_eq!(ed.preview().unwrap().actors[2].pos.z, -2.);
        }
        preview_test::capture(
            [
                "Rill",
                "Prefabs",
                "Timeline",
                "Signals",
                "Input",
                "Import",
                "Diagnostics",
            ][tab],
            |ctx| {
                ui::draw(ctx, &mut ed);
            },
        );
        assert_eq!(ed.saved, ed.p);
    }
    let original = ed.p.clone();
    ed.p.scenes[0].duplicate_subtree(2).unwrap();
    ed.remember(original.clone(), 0);
    let copied = ed.p.clone();
    ed.history(true);
    assert_eq!(ed.p, original);
    ed.history(false);
    assert_eq!(ed.p, copied)
}
#[test]
fn rebind_controls() {
    let mut keys = ButtonInput::default();
    keys.press(KeyCode::ArrowRight);
    assert_eq!(workbench::movement(&defaults(), &keys), Vec3::ZERO);
    let mut map = defaults();
    map[3] = rill::Button::Right;
    assert_eq!(workbench::movement(&map, &keys), Vec3::X)
}
#[test]
fn script_layout() {
    let mut ed = Editor::new(scripts::example("Delay"), PathBuf::new(), false);
    ed.plan = true;
    ed.sel = Some(1);
    ed.work.code = true;
    preview_test::capture("Scripts", |ctx| {
        ui::draw(ctx, &mut ed);
    });
    assert!(ed.viewport.width() > 700. && ed.viewport.height() > 420.);
    ed.play();
    ed.run.as_mut().unwrap().paused = true;
    preview_test::capture("Console", |ctx| {
        ui::draw(ctx, &mut ed);
    });
    assert_eq!(ed.saved, ed.p);
}
#[test]
fn node_picker() {
    let mut ed = Editor::new(Project::template("Test", false), PathBuf::new(), false);
    ed.work.add = Some(default());
    preview_test::capture("Nodes", |ctx| {
        ui::draw(ctx, &mut ed);
    });
    assert!(ed.scene().actors.is_empty());
    ui::create_node(&mut ed, Shape::Group, Role::Decoration, "Root");
    ui::create_node(&mut ed, Shape::Sphere, Role::Player, "Player");
    assert_eq!(ed.scene().actors[1].parent, Some(0));
    ed.p.validate().unwrap();
}

#[test]
fn platform_layout() {
    let mut ed = Editor::new(platform::example("Skyline"), PathBuf::new(), false);
    assert!(ed.plan);
    ed.work.arcs = true;
    ed.work.brush = true;
    ed.zoom = 0.86;
    preview_test::capture("Skyline", |ctx| {
        ui::draw(ctx, &mut ed);
    });
    assert_eq!(ed.saved, ed.p);
}

#[test]
fn paint_and_undo_platform() {
    let mut ed = Editor::new(platform::example("Paint"), PathBuf::new(), false);
    ed.work.brush = true;
    let original = ed.p.clone();
    let ctx = e::Context::default();
    let draw = |ed: &mut Editor, events: Vec<e::Event>| {
        let mut output = ctx.run_ui(
            e::RawInput {
                screen_rect: Some(e::Rect::from_min_size(e::Pos2::ZERO, e::vec2(1440., 900.))),
                events,
                ..default()
            },
            |u| {
                ui::draw(u.ctx(), ed);
            },
        );
        output.textures_delta.clear();
    };
    for _ in 0..3 {
        draw(&mut ed, vec![]);
    }
    let a = ed.viewport.center() + e::vec2(0., 120.);
    let b = a + e::vec2(150., 0.);
    for (pos, pressed) in [(a, true), (b, false)] {
        draw(
            &mut ed,
            vec![
                e::Event::PointerMoved(pos),
                e::Event::PointerButton {
                    pos,
                    button: e::PointerButton::Primary,
                    pressed,
                    modifiers: default(),
                },
            ],
        );
    }
    assert_eq!(ed.scene().actors.len(), original.scenes[0].actors.len() + 1);
    let tile = ed.scene().actors.last().unwrap();
    assert_eq!(tile.role, Role::Solid);
    assert!(tile.size.x > 2.);
    ed.history(true);
    assert_eq!(ed.p, original);
}
#[test]
fn transform_modes() {
    let original = Actor::new(Shape::Box);
    let mut n = original.clone();
    workbench::Mode::Rotate.drag(&mut n, &original, 32., true);
    assert_eq!(n.yaw, 15.);
    workbench::Mode::Scale.drag(&mut n, &original, 100., false);
    assert!(n.size.x > 2.);
    let last = n.size;
    workbench::Mode::Scale.drag(&mut n, &original, 100., false);
    assert_eq!(n.size, last);
}

#[test]
fn forma_panel_preview() {
    let mut ed = Editor::new(
        Project::template("Forma Studio", false),
        PathBuf::new(),
        false,
    );
    ed.plan = true;
    ed.work.hide_bottom = false;
    ed.work.tab = 7;
    preview_test::capture("Forma", |ctx| {
        ui::draw(ctx, &mut ed);
    });
    assert_eq!(ed.saved, ed.p);
}

#[test]
fn localized_editor_previews() {
    for (code, snapshot) in [("en", "English"), ("de", "German"), ("ja", "Japanese")] {
        locale::preview_language(code);
        let mut ed = Editor::new(gate_example("Rill Studio"), PathBuf::new(), false);
        ed.sel = Some(2);
        ed.plan = true;
        ed.work.add = Some(default());
        preview_test::capture(snapshot, |ctx| {
            ui::draw(ctx, &mut ed);
        });
    }
    locale::preview_language("ru");
}

#[test]
fn workspace_switches_preserve_project() {
    use workbench::Workspace;
    let mut ed = Editor::new(gate_example("Workspace"), PathBuf::new(), false);
    let original = ed.p.clone();
    for (workspace, tab) in [
        (Workspace::Modeling, 7),
        (Workspace::Animation, 2),
        (Workspace::Debug, 6),
        (Workspace::Scene, 8),
    ] {
        ed.work.select_workspace(workspace);
        assert_eq!(ed.work.tab, tab);
        assert_eq!(ed.p, original);
    }
    ed.work.select_workspace(Workspace::Scripting);
    assert!(ed.work.code);
}

#[test]
fn bevy_style_previews() {
    use workbench::Workspace;
    locale::preview_language("en");
    let dir = std::env::temp_dir().join(format!("rill-preview-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(dir.join("assets")).unwrap();
    for (name, bytes) in [
        (
            "Folder.png",
            include_bytes!("../icons/BevyDirectory.png").as_slice(),
        ),
        (
            "File.png",
            include_bytes!("../icons/BevyFile.png").as_slice(),
        ),
        (
            "Source.png",
            include_bytes!("../icons/BevySource.png").as_slice(),
        ),
    ] {
        std::fs::write(dir.join("assets").join(name), bytes).unwrap();
    }
    let mut ed = Editor::new(gate_example("Bevy workspace"), dir.clone(), false);
    ed.sel = Some(2);
    ed.plan = true;
    for (workspace, name) in [
        (Workspace::Scene, "BevyScene"),
        (Workspace::Modeling, "BevyForma"),
        (Workspace::Animation, "BevyAnimation"),
        (Workspace::Scripting, "BevyScript"),
    ] {
        ed.work.select_workspace(workspace);
        preview_test::capture(name, |ctx| {
            ui::draw(ctx, &mut ed);
        });
    }
    assert_eq!(ed.p, ed.saved);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn command_palette_preview() {
    locale::preview_language("en");
    let mut ed = Editor::new(gate_example("Commands"), PathBuf::new(), false);
    ed.plan = true;
    ed.work.palette.toggle();
    preview_test::capture("BevyCommands", |ctx| {
        ui::draw(ctx, &mut ed);
    });
    assert_eq!(ed.p, ed.saved);
}

#[test]
fn bevy_split_preview() {
    locale::preview_language("en");
    let mut ed = Editor::new(gate_example("Tiled workspace"), PathBuf::new(), false);
    ed.sel = Some(2);
    ed.plan = true;
    ed.work.set_stacked(false);
    ed.work.set_pane_kind(true, workbench::PaneKind::Assets);
    preview_test::capture("BevySplit", |ctx| {
        ui::draw(ctx, &mut ed);
    });
    assert_eq!(ed.p, ed.saved);
}

#[test]
fn bevy_asset_preview() {
    locale::preview_language("en");
    let dir = std::env::temp_dir().join(format!("rill-assets-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(dir.join("assets")).unwrap();
    image::RgbaImage::new(64, 32)
        .save(dir.join("assets/Texture.png"))
        .unwrap();
    let mut ed = Editor::new(
        Project::template("Asset Browser", false),
        dir.clone(),
        false,
    );
    ed.work.hide_bottom = false;
    ed.work.selected_asset = Some("Texture.png".into());
    ed.plan = true;
    preview_test::capture("BevyAssets", |ctx| {
        ui::draw(ctx, &mut ed);
    });
    assert!(matches!(ed.work.asset_details, Some((_, Ok(_)))));
    assert_eq!(ed.p, ed.saved);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn studio_previews() {
    locale::preview_language("en");
    let mut ed = Editor::new(gate_example("Studio tools"), PathBuf::new(), false);
    ed.sel = Some(2);
    ed.plan = true;
    for (tab, name) in [(9, "Materials"), (10, "ECS"), (11, "Terrain")] {
        ed.work.hide_bottom = false;
        ed.work.tab = tab;
        preview_test::capture(name, |ctx| {
            ui::draw(ctx, &mut ed);
        });
    }
    assert_eq!(ed.p, ed.saved);
}

#[test]
fn graph_preview() {
    locale::preview_language("en");
    let mut ed = Editor::new(gate_example("Visual logic"), PathBuf::new(), false);
    ed.sel = Some(2);
    ed.plan = true;
    ed.work.hide_bottom = false;
    ed.work.tab = 12;
    preview_test::capture("LogicGraph", |ctx| {
        ui::draw(ctx, &mut ed);
    });
    assert_eq!(ed.p, ed.saved);
}

#[test]
fn physics_effect_previews() {
    locale::preview_language("en");
    let mut project = Project::template("Physics and particles", false);
    project.scenes[0].flat = false;
    let mut node = Actor::new(Shape::Box);
    node.physics.body = physics_config::Body::Dynamic;
    node.particles = Some(particle_config::Settings::default());
    project.scenes[0].actors.push(node);
    let mut ed = Editor::new(project, PathBuf::new(), false);
    ed.sel = Some(0);
    for (tab, name) in [(14, "Physics"), (15, "Particles")] {
        ed.work.hide_bottom = false;
        ed.work.tab = tab;
        preview_test::capture(name, |ctx| {
            ui::draw(ctx, &mut ed);
        });
    }
    assert_eq!(ed.p, ed.saved);
}
