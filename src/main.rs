use bevy::{
    camera::ScalingMode,
    input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll},
    prelude::*,
};
use bevy_egui::{EguiContexts, EguiPlugin, EguiPrimaryContextPass, egui as e};
use rill::{Node as Actor, Scene, *};
use std::path::PathBuf;
mod ui;
#[derive(Resource)]
struct Editor {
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
    path: String,
    new_name: String,
    plan: bool,
    manager: bool,
    files: Vec<String>,
    styled: bool,
    editing: Option<Project>,
}
impl Editor {
    fn new(p: Project, dir: PathBuf, standalone: bool) -> Self {
        let index = p.start;
        let run = standalone.then(|| Run::start(&p, index));
        let mut ed = Self {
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
            info: "Готово".into(),
            search: String::new(),
            path: String::new(),
            new_name: "MyGame".into(),
            plan: false,
            manager: false,
            files: vec![],
            styled: false,
            editing: None,
        };
        ed.refresh();
        ed
    }
    fn refresh(&mut self) {
        self.files = std::fs::read_dir(self.dir.join("assets"))
            .into_iter()
            .flatten()
            .flatten()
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
        match self.p.validate() {
            Ok(()) => {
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
                "Сохранено".into()
            }
            Err(s) => s,
        }
    }
}
fn main() -> std::result::Result<(), String> {
    let exe = std::env::current_exe().map_err(err)?;
    let home = exe.parent().unwrap();
    let mut args = std::env::args().skip(1);
    let cmd = args.next().unwrap_or_default();
    let packaged = home.join("run.rill").is_file();
    let dir = if packaged {
        home.to_owned()
    } else {
        PathBuf::from(args.next().unwrap_or_else(|| "Projects/FirstLight".into()))
    };
    if !packaged {
        match cmd.as_str() {
            "--new" | "--demo" => {
                let name = dir
                    .file_name()
                    .ok_or("Missing directory name")?
                    .to_string_lossy();
                std::fs::create_dir_all(dir.parent().ok_or("Missing parent")?).map_err(err)?;
                std::fs::create_dir(&dir).map_err(err)?;
                return Project::template(&name, cmd == "--demo").save(&dir);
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
            "" if !dir.exists() => Project::template("First Light", true).save(&dir)?,
            "--edit" | "--play" | "--check" | "" => {}
            _ => {
                return Err(
                    "rill [--new|--demo|--edit|--play|--check|--export] PROJECT [OUTPUT]".into(),
                );
            }
        }
    }
    let dir = dir.canonicalize().map_err(err)?;
    let p = Project::load(&dir)?;
    if cmd == "--check" {
        println!("OK {} • {} scenes", p.title, p.scenes.len());
        return Ok(());
    }
    let standalone = packaged || cmd == "--play";
    let title = if standalone {
        p.title.clone()
    } else {
        format!("Rill  /  {}    ·    Bevy", p.title)
    };
    App::new()
        .add_plugins((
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
        ))
        .insert_resource(Editor::new(p, dir, standalone))
        .insert_resource(Time::<Fixed>::from_hz(60.))
        .insert_resource(GlobalAmbientLight {
            brightness: 550.,
            ..default()
        })
        .add_systems(Startup, setup)
        .add_systems(FixedUpdate, simulate)
        .add_systems(Update, (maintenance, camera, render).chain())
        .add_systems(EguiPrimaryContextPass, panels)
        .run();
    Ok(())
}
fn panels(
    mut contexts: EguiContexts,
    mut ed: ResMut<Editor>,
    mut exit: MessageWriter<AppExit>,
) -> bevy::prelude::Result {
    if ui::draw(contexts.ctx_mut()?, &mut ed) {
        exit.write(AppExit::Success);
    }
    Ok(())
}
fn maintenance(
    mut events: MessageReader<FileDragAndDrop>,
    mut ed: ResMut<Editor>,
    time: Res<Time>,
    mut last: Local<f32>,
    mut snapshot: Local<Option<Project>>,
) {
    if ed.standalone || ed.run.is_some() {
        events.clear();
        return;
    }
    for event in events.read() {
        if let FileDragAndDrop::DroppedFile { path_buf, .. } = event {
            ed.info = match rill::import_asset(path_buf, &ed.dir) {
                Ok(name) => {
                    ed.refresh();
                    format!("Добавлен  /  {name}")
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
                    ed.info = "Резервная копия   /   .recovery".into()
                }
                Err(e) => ed.info = e,
            }
        }
    }
}
fn simulate(mut ed: ResMut<Editor>, keys: Res<ButtonInput<KeyCode>>) {
    let ed = &mut *ed;
    if let Some(r) = &mut ed.run {
        let held = |k| keys.pressed(k) as i32 as f32;
        let i = r.index;
        r.tick(
            &ed.p,
            Vec3::new(
                held(KeyCode::KeyD) - held(KeyCode::KeyA),
                0.,
                held(KeyCode::KeyS) - held(KeyCode::KeyW),
            ),
        );
        if r.index != i {
            ed.revision += 1
        }
    }
}
fn setup(mut c: Commands) {
    c.spawn((Camera3d::default(), Transform::default(), Msaa::Off));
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
fn pose(a: &Actor, pos: Vec3) -> Transform {
    Transform::from_translation(pos)
        .with_scale(a.size)
        .with_rotation(Quat::from_rotation_y(a.yaw.to_radians()))
}
fn rgb([r, g, b]: [u8; 3]) -> Color {
    Color::srgb_u8(r, g, b)
}
fn render(
    mut c: Commands,
    ed: Res<Editor>,
    mut rev: Local<u64>,
    mut old: Query<(Entity, &Item, &mut Transform, &mut Visibility)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    assets: Res<AssetServer>,
    mut clear: ResMut<ClearColor>,
    music: Query<Entity, With<Music>>,
) {
    let s = ed.scene();
    if *rev == ed.revision {
        for (_, id, mut xf, mut visible) in &mut old {
            if let Some(a) = s.actors.get(id.0) {
                *xf = pose(a, s.world(id.0));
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
    for (i, a) in s.actors.iter().enumerate() {
        let mut entity = c.spawn((
            Item(i),
            pose(a, s.world(i)),
            if a.visible {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            },
        ));
        match a.shape {
            Shape::Model if !a.file.is_empty() => {
                entity.insert(WorldAssetRoot(
                    assets.load(GltfAssetLabel::Scene(0).from_asset(a.file.clone())),
                ));
            }
            Shape::Light => {
                entity.insert(PointLight {
                    color: rgb(a.tint),
                    intensity: 400000.,
                    range: 24.,
                    ..default()
                });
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
fn camera(
    mut q: Single<(&Camera, &GlobalTransform, &mut Transform, &mut Projection), With<Camera3d>>,
    mut ed: ResMut<Editor>,
    window: Single<&Window>,
    buttons: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    scroll: Res<AccumulatedMouseScroll>,
    mut g: Gizmos,
) {
    let (cam, global, xf, projection) = &mut *q;
    let ed = &mut *ed;
    let play = ed.run.is_some();
    let flat = ed.scene().flat;
    let target = if play { Vec3::ZERO } else { ed.target };
    let distance = ed.scene().distance * if play { 1. } else { ed.zoom };
    let rot = if flat {
        Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)
    } else if play {
        Quat::from_rotation_x(-0.85)
    } else {
        Quat::from_euler(EulerRot::YXZ, ed.angles.x, -ed.angles.y, 0.)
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
    if play || ed.plan || ed.manager {
        return;
    }
    if ed.grid {
        for j in -40..=40 {
            let n = j as f32;
            let col = Color::srgba(0.56, 0.64, 0.72, if j % 5 == 0 { 0.38 } else { 0.12 });
            g.line(Vec3::new(n, 0., -40.), Vec3::new(n, 0., 40.), col);
            g.line(Vec3::new(-40., 0., n), Vec3::new(40., 0., n), col);
        }
    }
    if let Some(i) = ed.sel {
        let s = ed.scene();
        g.cube(pose(&s.actors[i], s.world(i)), Color::srgb(1., 0.62, 0.1));
    }
    if !buttons.pressed(MouseButton::Left)
        && let Some((p, _)) = ed.drag.take()
    {
        ed.remember(p, ed.index)
    }
    let Some(point) = window
        .cursor_position()
        .filter(|v| ed.viewport.contains(e::pos2(v.x, v.y)))
    else {
        return;
    };
    if buttons.pressed(MouseButton::Right) && !flat {
        ed.angles.x -= motion.delta.x * 0.008;
        ed.angles.y = (ed.angles.y + motion.delta.y * 0.008).clamp(0.05, 1.57)
    }
    if buttons.pressed(MouseButton::Middle) {
        ed.target -= Quat::from_rotation_y(if flat { 0. } else { ed.angles.x })
            * Vec3::new(motion.delta.x, 0., motion.delta.y)
            * distance
            * 0.001;
    }
    ed.zoom = (ed.zoom * (-scroll.delta.y * 0.09).exp()).clamp(0.12, 8.);
    let Ok(ray) = cam.viewport_to_world(global, point) else {
        return;
    };
    let s = &mut ed.p.scenes[ed.index];
    if buttons.just_pressed(MouseButton::Left) {
        ed.sel = (0..s.actors.len())
            .filter(|&i| s.actors[i].visible && s.actors[i].shape != Shape::Group)
            .filter_map(|i| {
                let a = &s.actors[i];
                let inv = Quat::from_rotation_y(-a.yaw.to_radians());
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
    if let Some(i) = ed.sel
        && buttons.pressed(MouseButton::Left)
        && let Some(v) = ray.plane_intersection_point(s.world(i), InfinitePlane3d::new(Dir3::Y))
    {
        if buttons.just_pressed(MouseButton::Left) {
            let offset = s.actors[i].pos - v;
            ed.drag = Some((ed.p.clone(), offset))
        } else if let Some((_, offset)) = &ed.drag
            && motion.delta != Vec2::ZERO
        {
            let mut p = v + *offset;
            if ed.snap {
                p.x = (p.x * 2.).round() * 0.5;
                p.z = (p.z * 2.).round() * 0.5;
            }
            s.actors[i].pos = p;
        }
    }
}
#[cfg(test)]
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
