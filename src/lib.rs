//! Portable project data and deterministic fixed-step game logic.
#[cfg(feature = "native-runtime")]
extern crate self as rill;
pub mod asset_info;
mod authoring;
#[cfg(feature = "native-runtime")]
#[path = "main.rs"]
mod desktop;
pub mod forma;
pub mod godot;
pub mod graphics_config;
pub mod logic_graph;
#[cfg(feature = "native-runtime")]
pub mod native;
pub mod particle_config;
pub mod physics_config;
pub mod platform;
pub mod scripts;
pub mod studio;
pub use authoring::*;
use glam::Vec3;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
pub type Result<T> = std::result::Result<T, String>;
const MAX_SCENE_ACTORS: usize = 4096;
#[derive(bevy::prelude::Reflect, Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Shape {
    Sprite,
    Box,
    Sphere,
    Cylinder,
    Model,
    Light,
    Group,
}
#[derive(bevy::prelude::Reflect, Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Role {
    Decoration,
    Solid,
    OneWay,
    Checkpoint,
    Player,
    Pickup,
    Reset,
    Exit,
}
#[derive(bevy::prelude::Reflect, Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Node {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub script: String,
    #[serde(default = "first_layer")]
    pub layer: u8,
    #[serde(default = "all_layers")]
    pub mask: u8,
    #[serde(default = "uuid::Uuid::new_v4")]
    #[reflect(ignore)]
    pub id: uuid::Uuid,
    #[serde(default)]
    #[reflect(ignore)]
    pub links: Vec<Connection>,
    #[serde(default)]
    #[reflect(ignore)]
    pub keys: Vec<Keyframe>,
    #[serde(default = "enabled")]
    pub playing: bool,
    #[serde(default = "enabled")]
    pub looping: bool,
    pub name: String,
    pub shape: Shape,
    pub role: Role,
    pub parent: Option<usize>,
    pub pos: Vec3,
    pub size: Vec3,
    pub yaw: f32,
    pub tint: [u8; 3],
    pub file: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_animation: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_move_animation: Option<usize>,
    #[serde(default = "enabled")]
    pub model_animation_loop: bool,
    #[serde(default, skip_serializing_if = "physics_config::Settings::is_disabled")]
    #[reflect(ignore)]
    pub physics: physics_config::Settings,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[reflect(ignore)]
    pub particles: Option<particle_config::Settings>,
    pub speed: f32,
    pub spin: f32,
    pub travel: Vec3,
    pub period: f32,
    pub visible: bool,
    pub roughness: f32,
    pub metallic: f32,
}
fn first_layer() -> u8 {
    1
}
fn all_layers() -> u8 {
    255
}
impl Node {
    pub fn new(shape: Shape) -> Self {
        Self {
            id: uuid::Uuid::new_v4(),
            script: String::new(),
            layer: first_layer(),
            mask: all_layers(),
            links: vec![],
            keys: vec![],
            playing: true,
            looping: true,
            name: format!("{shape:?}"),
            shape,
            role: Role::Decoration,
            parent: None,
            pos: Vec3::Y * 0.5,
            size: Vec3::ONE,
            yaw: 0.,
            tint: [160, 182, 214],
            file: String::new(),
            model_animation: None,
            model_move_animation: None,
            model_animation_loop: true,
            physics: physics_config::Settings::default(),
            particles: None,
            speed: 5.,
            spin: 0.,
            travel: Vec3::ZERO,
            period: 3.,
            visible: true,
            roughness: 0.68,
            metallic: 0.,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Scene {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub platform: Option<platform::Settings>,
    pub name: String,
    pub background: [u8; 3],
    pub flat: bool,
    pub distance: f32,
    pub actors: Vec<Node>,
    pub music: String,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Project {
    #[serde(default)]
    pub prefabs: Vec<Scene>,
    #[serde(default = "defaults")]
    pub bindings: [Button; 4],
    pub version: u32,
    pub title: String,
    pub start: usize,
    pub scenes: Vec<Scene>,
}
impl Scene {
    pub fn blank(name: &str) -> Self {
        Self {
            name: name.into(),
            platform: None,
            background: [32, 37, 46],
            flat: false,
            distance: 18.,
            actors: vec![],
            music: String::new(),
        }
    }
    pub fn world(&self, mut i: usize) -> Vec3 {
        let mut pos = self.actors[i].pos;
        while let Some(parent) = self.actors[i].parent {
            pos += self.actors[parent].pos;
            i = parent
        }
        pos
    }
    pub fn reparent(&mut self, i: usize, parent: Option<usize>) -> Result<()> {
        if i >= self.actors.len() || parent.is_some_and(|p| p >= self.actors.len()) {
            return Err("Unknown node".into());
        }
        let mut cur = parent;
        while let Some(p) = cur {
            if p == i {
                return Err("Hierarchy cycle".into());
            }
            cur = self.actors[p].parent
        }
        let local = self.world(i) - parent.map_or(Vec3::ZERO, |p| self.world(p));
        let delta = local - self.actors[i].pos;
        for k in &mut self.actors[i].keys {
            k.pos += delta;
        }
        self.actors[i].pos = local;
        self.actors[i].parent = parent;
        Ok(())
    }
    /// Copy a node and its descendants, shifting the whole copy one unit on X.
    /// The new root keeps its original parent; children point to copied parents.
    pub fn duplicate_subtree(&mut self, root: usize) -> Result<usize> {
        let start = self.actors.len();
        if root >= start {
            return Err("Unknown node".into());
        }
        let mut children = vec![Vec::new(); start];
        for (i, actor) in self.actors.iter().enumerate() {
            if let Some(parent) = actor.parent {
                children.get_mut(parent).ok_or("Invalid parent")?.push(i);
            }
        }

        let mut queue = vec![root];
        let mut copies = vec![None; start];
        copies[root] = Some(start);
        let mut cursor = 0;
        while cursor < queue.len() {
            for &child in &children[queue[cursor]] {
                if copies[child].is_some() {
                    return Err("Hierarchy cycle".into());
                }
                copies[child] = Some(start + queue.len());
                queue.push(child);
            }
            cursor += 1;
        }
        if start + queue.len() > MAX_SCENE_ACTORS {
            return Err("Scene node limit exceeded".into());
        }

        let mut nodes = Vec::with_capacity(queue.len());
        for i in queue {
            let mut actor = self.actors[i].clone();
            if i == root {
                actor.name.push_str(" copy");
                actor.pos += Vec3::X;
            } else {
                actor.parent = actor.parent.and_then(|parent| copies[parent]);
            }
            nodes.push(actor);
        }
        renew(&mut nodes, true);
        self.actors.extend(nodes);
        Ok(start)
    }
    pub fn remove(&mut self, i: usize) {
        let parent = self.actors[i].parent;
        for k in 0..self.actors.len() {
            if self.actors[k].parent == Some(i) {
                self.reparent(k, parent).unwrap();
            }
        }
        let removed = self.actors.remove(i);
        for n in &mut self.actors {
            n.links.retain(|l| l.target != removed.id);
        }
        for a in &mut self.actors {
            if let Some(p) = &mut a.parent
                && *p > i
            {
                *p -= 1
            }
        }
    }
}
pub fn asset(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('.')
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || "_.- ".contains(c))
        && matches!(name.rsplit('.').next(), Some("png" | "glb" | "ogg"))
}
struct ExportInputs {
    files: std::collections::BTreeSet<String>,
    graphics: Option<graphics_config::Settings>,
}

impl Project {
    pub fn template(title: &str, demo: bool) -> Self {
        let mut s = Scene::blank(if demo { "Courtyard" } else { "Scene" });
        let mut add = |name: &str, shape, role, x, y, z, w, h, d, color| {
            let mut a = Node::new(shape);
            a.role = role;
            a.name = name.into();
            a.pos = Vec3::new(x, y, z);
            a.size = Vec3::new(w, h, d);
            a.tint = color;
            s.actors.push(a)
        };
        if demo {
            add(
                "Slate",
                Shape::Box,
                Role::Decoration,
                0.,
                -0.24,
                0.,
                16.,
                0.46,
                10.,
                [58, 79, 103],
            );
            for (x, z, w, d) in [
                (0., 5., 16., 0.3),
                (0., -5., 16., 0.3),
                (-8., 0., 0.3, 10.),
                (8., 0., 0.3, 10.),
                (-2., -2., 0.65, 5.),
                (2., 2., 0.65, 5.),
            ] {
                add(
                    "Wall",
                    Shape::Box,
                    Role::Solid,
                    x,
                    0.5,
                    z,
                    w,
                    1.,
                    d,
                    [104, 141, 166],
                );
            }
            add(
                "Pilot",
                Shape::Sphere,
                Role::Player,
                -6.,
                0.5,
                0.,
                0.9,
                0.9,
                0.9,
                [64, 236, 206],
            );
            add(
                "Portal",
                Shape::Cylinder,
                Role::Exit,
                6.,
                0.2,
                0.,
                1.4,
                0.4,
                1.4,
                [126, 113, 238],
            );
            for (x, z) in [(-5., 3.), (0., -3.), (5., 2.)] {
                add(
                    "Star",
                    Shape::Box,
                    Role::Pickup,
                    x,
                    0.65,
                    z,
                    0.6,
                    0.6,
                    0.6,
                    [255, 180, 51],
                );
            }
            for a in s.actors.iter_mut().filter(|a| a.role == Role::Pickup) {
                a.spin = 70.;
                a.travel.y = 0.25;
            }
        }
        Self {
            version: 1,
            prefabs: vec![],
            bindings: defaults(),
            title: title.into(),
            scenes: vec![s],
            start: 0,
        }
    }
    pub fn validate(&self) -> Result<()> {
        if self.version != 1 || self.start >= self.scenes.len() || self.title.trim().is_empty() {
            return Err("Invalid project header".into());
        }
        for s in self.scenes.iter().chain(&self.prefabs) {
            s.validate_links()?;
            let n = s.actors.len();
            if s.platform.is_some_and(|cfg| !cfg.valid())
                || n > MAX_SCENE_ACTORS
                || !(2.0..=200.).contains(&s.distance)
                || (!s.music.is_empty() && (!asset(&s.music) || !s.music.ends_with(".ogg")))
            {
                return Err("Invalid scene".into());
            }
            for (i, a) in s.actors.iter().enumerate() {
                if !a.pos.is_finite()
                    || !a.size.is_finite()
                    || a.size.min_element() <= 0.
                    || !a.travel.is_finite()
                    || a.period < 0.05
                    || !a.period.is_finite()
                    || !a.yaw.is_finite()
                    || !a.speed.is_finite()
                    || !a.spin.is_finite()
                    || !a.physics.valid()
                    || a.particles.as_ref().is_some_and(|p| !p.valid())
                    || (!a.file.is_empty()
                        && (!asset(&a.file)
                            || !a.file.ends_with(if a.shape == Shape::Model {
                                ".glb"
                            } else {
                                ".png"
                            })))
                {
                    return Err(format!("Invalid node {}", a.name));
                }
                let mut p = a.parent;
                for _ in 0..=n {
                    let Some(k) = p else { break };
                    if k >= n || k == i {
                        return Err("Invalid parent".into());
                    }
                    p = s.actors[k].parent;
                }
                if p.is_some() {
                    return Err("Invalid tree".into());
                }
            }
        }
        Ok(())
    }
    pub fn load(dir: &Path) -> Result<Self> {
        let p: Self = serde_json::from_slice(&fs::read(dir.join("project.json")).map_err(err)?)
            .map_err(err)?;
        p.validate()?;
        Ok(p)
    }
    pub fn save(&self, dir: &Path) -> Result<()> {
        self.validate()?;
        fs::create_dir_all(dir.join("assets")).map_err(err)?;
        let tmp = dir.join(format!(".rill-{}.tmp", uuid::Uuid::new_v4()));
        let bytes = serde_json::to_vec_pretty(self).map_err(err)?;
        fs::File::create_new(&tmp)
            .and_then(|mut f| {
                use std::io::Write;
                f.write_all(&bytes)?;
                f.sync_all()
            })
            .map_err(err)?;
        fs::rename(&tmp, dir.join("project.json"))
            .inspect_err(|_| {
                let _ = fs::remove_file(&tmp);
            })
            .map_err(err)
    }
    fn export_inputs(&self, src: &Path) -> Result<ExportInputs> {
        self.validate()?;
        self.check_scripts()?;
        let mut files = std::collections::BTreeSet::new();
        for s in self.scenes.iter().chain(&self.prefabs) {
            for file in s
                .actors
                .iter()
                .map(|a| &a.file)
                .chain([&s.music])
                .filter(|f| !f.is_empty())
            {
                if !src
                    .join("assets")
                    .join(file)
                    .symlink_metadata()
                    .is_ok_and(|m| m.is_file())
                {
                    return Err(format!("Missing asset {file}"));
                }
                files.insert(file.clone());
            }
        }
        let graphics_path = src.join(graphics_config::DEFAULTS_FILE);
        let graphics = if graphics_path.is_file() {
            Some(
                graphics_config::load(&graphics_path)
                    .map_err(|why| format!("Invalid {}: {why}", graphics_config::DEFAULTS_FILE))?,
            )
        } else {
            None
        };
        Ok(ExportInputs { files, graphics })
    }

    /// Check the same project dependencies required by standalone export.
    pub fn check_export_inputs(&self, src: &Path) -> Result<()> {
        self.export_inputs(src).map(|_| ())
    }

    pub fn export(&self, src: &Path, out: &Path, exe: &Path) -> Result<PathBuf> {
        let inputs = self.export_inputs(src)?;
        fs::create_dir(out).map_err(err)?;
        self.save(out)?;
        if let Some(settings) = inputs.graphics {
            graphics_config::save(&out.join(graphics_config::DEFAULTS_FILE), &settings)?;
        }
        for file in inputs.files {
            fs::copy(
                src.join("assets").join(&file),
                out.join("assets").join(&file),
            )
            .map_err(err)?;
        }
        let dest = out.join(format!("Game{}", std::env::consts::EXE_SUFFIX));
        fs::copy(exe, &dest).map_err(err)?;
        fs::write(
            out.join("Godot-LICENSE.txt"),
            include_str!("../docs/Godot-LICENSE.txt"),
        )
        .map_err(err)?;
        fs::write(out.join("run.rill"), b"1").map_err(err)?;
        Ok(dest)
    }
}
pub fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}
#[derive(Clone)]
pub struct Run {
    pub motion: Vec<platform::Motion>,
    pub scripts: scripts::Runtime,
    pub events: usize,
    inside: std::collections::HashSet<usize>,
    clocks: Vec<f32>,
    pub scene: Scene,
    pub original: Scene,
    pub index: usize,
    pub time: f32,
    pub won: bool,
    pub paused: bool,
    pub score: usize,
}
impl Run {
    pub fn start(p: &Project, index: usize) -> Self {
        let original = p.scenes[index].clone();
        let mut run = Self {
            scripts: scripts::Runtime::new(&original),
            motion: vec![platform::Motion::default(); original.actors.len()],
            events: 0,
            inside: Default::default(),
            clocks: vec![0.; original.actors.len()],
            scene: original.clone(),
            original,
            index,
            time: 0.,
            won: false,
            paused: false,
            score: 0,
        };
        run.initial_support();
        run
    }
    pub fn tick(&mut self, p: &Project, input: Vec3) {
        self.tick_action(p, input, false)
    }
    pub fn tick_action(&mut self, p: &Project, input: Vec3, held: bool) {
        if self.won || self.paused {
            return;
        }
        let dt = 1. / 60.;
        self.time += dt;
        for (i, (a, start)) in self
            .scene
            .actors
            .iter_mut()
            .zip(&self.original.actors)
            .enumerate()
        {
            if a.playing {
                self.clocks[i] += dt;
                a.play_at(start, self.clocks[i]);
            }
        }
        for i in 0..self.scene.actors.len() {
            if self.scene.actors[i].role != Role::Player || !self.scene.actors[i].visible {
                continue;
            }
            if let Some(cfg) = self.scene.platform {
                if self.platform_step(i, input.x, held && !self.scripts.held, cfg) {
                    *self = Self::start(p, self.index);
                    return;
                }
                continue;
            }
            let speed = self.scene.actors[i].speed;
            let delta = input.normalize_or_zero() * speed * dt;
            for k in [0, 2] {
                let old = self.scene.actors[i].pos[k];
                self.scene.actors[i].pos[k] += delta[k];
                if self
                    .scene
                    .actors
                    .iter()
                    .enumerate()
                    .any(|(j, a)| a.role == Role::Solid && self.hit(i, j))
                {
                    self.scene.actors[i].pos[k] = old
                }
            }
        }
        self.contacts(held);
        for i in 0..self.scene.actors.len() {
            if self.scene.actors[i].role != Role::Player || !self.scene.actors[i].visible {
                continue;
            }
            for j in 0..self.scene.actors.len() {
                if !self.hit(i, j) {
                    continue;
                }
                match self.scene.actors[j].role {
                    Role::Checkpoint
                        if self.scene.platform.is_some() && self.motion[i].grounded =>
                    {
                        self.motion[i].checkpoint = Some(self.scene.world(i));
                    }
                    Role::Pickup => {
                        self.scene.actors[j].visible = false;
                        self.score += 1;
                    }
                    Role::Reset => {
                        *self = Self::start(p, self.index);
                        return;
                    }
                    Role::Exit
                        if !self
                            .scene
                            .actors
                            .iter()
                            .any(|a| a.visible && a.role == Role::Pickup) =>
                    {
                        if self.index + 1 == p.scenes.len() {
                            self.won = true
                        } else {
                            *self = Self::start(p, self.index + 1)
                        }
                        return;
                    }
                    _ => {}
                }
            }
        }
    }
    fn hit(&self, i: usize, j: usize) -> bool {
        let a = &self.scene.actors[i];
        let b = &self.scene.actors[j];
        let mut d = (self.scene.world(i) - self.scene.world(j)).abs();
        if self.scene.platform.is_some() {
            d.z = 0.;
        }
        b.visible
            && a.mask & b.layer != 0
            && b.mask & a.layer != 0
            && d.cmplt((a.size + b.size) * 0.5).all()
    }
}
/// Copy dropped files without replacing another asset with the same name.
pub fn import_asset(src: &Path, project: &Path) -> Result<String> {
    let file = src
        .file_name()
        .and_then(|f| f.to_str())
        .filter(|f| asset(f))
        .ok_or("Нужен файл .glb, .png или .ogg")?;
    if !src.symlink_metadata().is_ok_and(|m| m.is_file()) {
        return Err("Expected regular file".into());
    }
    let dir = project.join("assets");
    fs::create_dir_all(&dir).map_err(err)?;
    let dest = dir.join(file);
    let mut input = fs::File::open(src).map_err(err)?;
    let mut output = fs::File::create_new(&dest).map_err(err)?;
    if let Err(e) = std::io::copy(&mut input, &mut output) {
        drop(output);
        let _ = fs::remove_file(dest);
        return Err(err(e));
    }
    Ok(file.into())
}

/// Optional tutorial scene. Nothing is instantiated by the launcher until requested.
pub fn gate_example(title: &str) -> Project {
    let mut p = Project::template(title, false);
    let s = &mut p.scenes[0];
    s.name = "Switchyard".into();
    s.flat = true;
    s.distance = 16.;
    let mut add = |name: &str, role, shape, x, z, w, d, tint| {
        let mut a = Node::new(shape);
        a.name = name.into();
        a.pos = Vec3::new(x, 0.5, z);
        a.size = Vec3::new(w, 1., d);
        a.tint = tint;
        a.role = role;
        s.actors.push(a);
    };
    add(
        "Pilot",
        Role::Player,
        Shape::Sphere,
        -6.,
        0.,
        0.9,
        0.9,
        [84, 230, 187],
    );
    add(
        "Switch",
        Role::Decoration,
        Shape::Cylinder,
        -3.,
        0.,
        1.4,
        1.4,
        [247, 177, 73],
    );
    add(
        "Gate",
        Role::Solid,
        Shape::Box,
        0.,
        0.,
        0.55,
        3.8,
        [237, 105, 90],
    );
    add(
        "Exit",
        Role::Exit,
        Shape::Cylinder,
        6.,
        0.,
        1.5,
        1.5,
        [135, 122, 246],
    );
    for z in [3.4, -3.4] {
        add(
            "Wall",
            Role::Solid,
            Shape::Box,
            0.,
            z,
            0.55,
            3.,
            [100, 130, 162],
        );
    }
    for x in [-8., 8.] {
        add(
            "Wall",
            Role::Solid,
            Shape::Box,
            x,
            0.,
            0.3,
            10.,
            [100, 130, 162],
        );
    }
    for z in [-5., 5.] {
        add(
            "Wall",
            Role::Solid,
            Shape::Box,
            0.,
            z,
            16.,
            0.3,
            [100, 130, 162],
        );
    }
    for x in [-4.6, 3.8] {
        add(
            "Star",
            Role::Pickup,
            Shape::Box,
            x,
            0.,
            0.52,
            0.52,
            [255, 212, 87],
        );
    }
    s.actors[1].size.y = 0.16;
    s.actors[1].pos.y = 0.1;
    let gate = &mut s.actors[2];
    gate.playing = false;
    gate.looping = false;
    gate.key(0.);
    gate.pos.z = -2.;
    gate.key(0.5);
    gate.pos.z = -3.9;
    gate.key(1.);
    gate.pos.z = 0.;
    s.connect(1, 2, Effect::Start).unwrap();
    p
}
