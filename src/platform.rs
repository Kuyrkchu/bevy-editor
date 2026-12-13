//! Side-view character movement. Z is draw depth only in this mode.
use crate::{Node, Project, Role, Run, Shape};
use glam::Vec3;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Settings {
    pub gravity: f32,
    pub jump: f32,
    pub fall_limit: f32,
    pub follow: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            gravity: 24.,
            jump: 10.,
            fall_limit: -10.,
            follow: true,
        }
    }
}
impl Settings {
    pub fn valid(self) -> bool {
        (1.0..=100.).contains(&self.gravity)
            && (0.1..=50.).contains(&self.jump)
            && self.fall_limit.is_finite()
    }
}
#[derive(Clone, Copy, Default, Debug)]
pub struct Motion {
    pub grounded: bool,
    pub landed: bool,
    pub velocity: f32,
    support: Option<(usize, Vec3, Vec3)>,
    pub checkpoint: Option<Vec3>,
    grace: u8,
    buffer: u8,
}
const DT: f32 = 1. / 60.;
const EPS: f32 = 0.00001;
impl Run {
    // Establish support before the first animation update, including on scene resets.
    pub(super) fn initial_support(&mut self) {
        if self.scene.platform.is_none() {
            return;
        }
        for i in 0..self.scene.actors.len() {
            let n = &self.scene.actors[i];
            if n.role != Role::Player || !n.visible {
                continue;
            }
            if let Some(j) = self.sweep(i, 1, -EPS, None) {
                self.motion[i].grounded = true;
                self.motion[i].support = Some(self.surface(i, j));
            }
        }
    }
    fn surface(&self, i: usize, j: usize) -> (usize, Vec3, Vec3) {
        (
            j,
            self.scene.world(j) + Vec3::Y * self.scene.actors[j].size.y * 0.5,
            self.scene.world(i) - self.scene.actors[i].pos,
        )
    }
    // Limit displacement to the nearest blocking face on this axis.
    fn sweep(&mut self, i: usize, k: usize, delta: f32, skip: Option<usize>) -> Option<usize> {
        if delta == 0. {
            return None;
        }
        let a = &self.scene.actors[i];
        let pos = self.scene.world(i);
        let mut allowed = delta.abs();
        let mut contact = None;
        for (j, b) in self.scene.actors.iter().enumerate() {
            if skip == Some(j)
                || !(b.role == Role::Solid || (b.role == Role::OneWay && k == 1 && delta < 0.))
                || !b.visible
                || a.mask & b.layer == 0
                || b.mask & a.layer == 0
            {
                continue;
            }
            let d = self.scene.world(j) - pos;
            let extent = (a.size + b.size) * 0.5;
            if d[1 - k].abs() >= extent[1 - k] - EPS {
                continue;
            }
            let gap = d[k] * delta.signum() - extent[k];
            if gap >= -EPS && gap <= allowed + EPS {
                allowed = allowed.min(gap.max(0.));
                contact = Some(j);
            }
        }
        self.scene.actors[i].pos[k] += allowed * delta.signum();
        contact
    }
    pub(super) fn platform_step(
        &mut self,
        i: usize,
        axis: f32,
        pressed: bool,
        cfg: Settings,
    ) -> bool {
        let mut m = self.motion[i];
        let parent = self.scene.world(i) - self.scene.actors[i].pos;
        // Subtract motion already inherited from the character’s parent.
        if let Some((j, previous, old_parent)) = m.support.take()
            && self.scene.actors[j].visible
        {
            let surface = self.scene.world(j) + Vec3::Y * self.scene.actors[j].size.y * 0.5;
            let delta = surface - previous - (parent - old_parent);
            self.sweep(i, 0, delta.x, Some(j));
            self.sweep(i, 1, delta.y, Some(j));
        }
        if pressed {
            m.buffer = 7;
        }
        if m.grounded {
            m.grace = 6;
        }
        if m.grace > 0 && m.buffer > 0 {
            m.velocity = cfg.jump;
            m.buffer = 0;
            m.grace = 0;
        }
        m.buffer = m.buffer.saturating_sub(1);
        m.grace = m.grace.saturating_sub(1);
        let dx = self.scene.actors[i].speed * axis.clamp(-1., 1.) * DT;
        self.sweep(i, 0, dx, None);
        m.velocity = (m.velocity - cfg.gravity * DT).max(-60.);
        let support = self.sweep(i, 1, m.velocity * DT, None);
        let blocked = support.is_some();
        if let Some(j) = support
            && m.velocity < 0.
        {
            m.support = Some(self.surface(i, j));
        }
        m.landed = !m.grounded && blocked && m.velocity < 0.;
        m.grounded = blocked && m.velocity < 0.;
        if blocked {
            m.velocity = 0.;
        }
        self.motion[i] = m;
        if self.scene.world(i).y < cfg.fall_limit {
            if let Some(spawn) = m.checkpoint.filter(|v| v.y >= cfg.fall_limit) {
                let offset = spawn - self.scene.world(i);
                self.scene.actors[i].pos += offset;
                self.motion[i] = Motion {
                    checkpoint: Some(spawn),
                    ..Default::default()
                };
                return false;
            }
            return true;
        }
        false
    }
}
pub fn example(name: &str) -> Project {
    let mut p = Project::template(name, false);
    let s = &mut p.scenes[0];
    s.name = "Skyline".into();
    s.platform = Some(Settings::default());
    s.distance = 14.;
    s.background = [29, 41, 70];
    let mut add = |name: &str, role, shape, x, y, w, h, tint| {
        let mut n = Node::new(shape);
        n.role = role;
        n.name = name.into();
        n.tint = tint;
        n.pos = Vec3::new(x, y, 0.);
        n.size = Vec3::new(w, h, 1.);
        s.actors.push(n);
    };
    add(
        "Pilot",
        Role::Player,
        Shape::Sphere,
        -6.,
        0.5,
        0.8,
        1.,
        [94, 237, 201],
    );
    add(
        "Start",
        Role::Solid,
        Shape::Box,
        -5.,
        -0.5,
        6.,
        1.,
        [74, 116, 158],
    );
    add(
        "Bridge",
        Role::Solid,
        Shape::Box,
        0.,
        0.25,
        2.,
        0.5,
        [98, 153, 196],
    );
    add(
        "Landing",
        Role::Solid,
        Shape::Box,
        5.,
        -0.5,
        6.,
        1.,
        [74, 116, 158],
    );
    add(
        "Beacon",
        Role::Pickup,
        Shape::Sphere,
        0.,
        1.15,
        0.55,
        0.55,
        [255, 199, 80],
    );
    add(
        "Finish",
        Role::Exit,
        Shape::Box,
        6.,
        0.85,
        0.65,
        1.7,
        [180, 141, 255],
    );
    s.actors[0].script="if frame == 1 { hint = \"A / D — движение, пробел — прыжок\"; }\nif landed { log = \"Касание платформы\"; }".into();
    p
}

/// Sample free flight using the same semi-implicit integration as the controller.
pub fn trajectory(cfg: Settings, speed: f32) -> Vec<Vec3> {
    let mut points = vec![];
    let mut pos = Vec3::ZERO;
    let mut vy = cfg.jump;
    for tick in 1..=6000 {
        vy = (vy - cfg.gravity * DT).max(-60.);
        pos += Vec3::new(speed, vy, 0.) * DT;
        if pos.y < 0. {
            break;
        }
        if tick % 2 == 0 {
            points.push(pos);
        }
    }
    points
}
/// Both endpoints are cell centres, so a click paints one half-metre tile.
pub fn block(a: Vec3, b: Vec3) -> Node {
    let mut n = Node::new(Shape::Box);
    n.pos = Vec3::new((a.x + b.x) * 0.5, (a.y + b.y) * 0.5, 0.);
    n.size = Vec3::new((a.x - b.x).abs() + 0.5, (a.y - b.y).abs() + 0.5, 1.);
    n.role = Role::Solid;
    n.tint = [88, 149, 201];
    n.name = "Платформа".into();
    n
}

/// Keep small jumps in frame without dragging the entire level up and down.
pub fn camera_target(player: Vec3, distance: f32) -> Vec3 {
    let band = distance * 0.19;
    Vec3::new(player.x, player.y - player.y.clamp(-band, band), 0.)
}
