//! Optional 3D rigid body settings. Legacy player and platformer logic is unchanged.
use crate::{Node, Role, Scene, Shape};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Body {
    #[default]
    Disabled,
    Static,
    Dynamic,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub body: Body,
    pub friction: f32,
    pub restitution: f32,
    pub gravity_scale: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            body: Body::Disabled,
            friction: 0.5,
            restitution: 0.0,
            gravity_scale: 1.0,
        }
    }
}

impl Settings {
    pub fn is_disabled(&self) -> bool {
        *self == Self::default()
    }
    pub fn valid(&self) -> bool {
        (0.0..=1.0).contains(&self.friction)
            && (0.0..=1.0).contains(&self.restitution)
            && (0.0..=4.0).contains(&self.gravity_scale)
    }
}

/// Keep simulation ownership unambiguous: only root primitives, no legacy
/// platformer scenes; dynamic bodies cannot be player, trigger or scripted nodes.
pub fn supported(scene: &Scene, index: usize, body: Body) -> bool {
    if body == Body::Disabled {
        return true;
    }
    let Some(node) = scene.actors.get(index) else {
        return false;
    };
    if scene.platform.is_some()
        || scene.flat
        || node.parent.is_some()
        || !matches!(node.shape, Shape::Box | Shape::Sphere | Shape::Cylinder)
    {
        return false;
    }
    match body {
        Body::Disabled => true,
        Body::Static => matches!(node.role, Role::Decoration | Role::Solid),
        Body::Dynamic => {
            node.role == Role::Decoration
                && node.keys.is_empty()
                && node.travel == glam::Vec3::ZERO
                && node.spin == 0.
                && node.script.trim().is_empty()
                && node.links.is_empty()
                && !scene.actors.iter().any(|a| a.parent == Some(index))
        }
    }
}

pub fn collider(node: &Node) -> Option<avian3d::prelude::Collider> {
    use avian3d::prelude::Collider;
    match node.shape {
        Shape::Box => Some(Collider::cuboid(1., 1., 1.)),
        Shape::Sphere => Some(Collider::sphere(0.5)),
        Shape::Cylinder => Some(Collider::cylinder(0.5, 1.)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn legacy_defaults_and_validation() {
        let settings: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(settings, Settings::default());
        assert!(settings.valid());
        assert!(
            !Settings {
                friction: f32::NAN,
                ..settings
            }
            .valid()
        );
        let mut scene = Scene::blank("Physics");
        scene.flat = false;
        scene.actors.push(Node::new(Shape::Box));
        assert!(supported(&scene, 0, Body::Dynamic));
        assert!(collider(&scene.actors[0]).is_some());
        scene.actors[0].role = Role::Player;
        assert!(!supported(&scene, 0, Body::Dynamic));
        scene.actors[0].role = Role::Solid;
        assert!(supported(&scene, 0, Body::Static));
    }
}
