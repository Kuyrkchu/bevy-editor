//! Version-1 point lights retain the original renderer settings when omitted.
use bevy::prelude::{Color, PointLight};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct PointSettings {
    pub lumens: f32,
    pub range: f32,
    pub shadows: bool,
}

impl Default for PointSettings {
    fn default() -> Self {
        Self {
            lumens: 400_000.,
            range: 24.,
            shadows: false,
        }
    }
}

impl PointSettings {
    pub const MAX_LUMENS: f32 = 2_000_000.;
    // Keep the range larger than the default shadow camera near plane (0.1 m).
    pub const MIN_RANGE: f32 = 0.2;
    pub const MAX_RANGE: f32 = 500.;

    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    pub fn valid(&self) -> bool {
        (0.0..=Self::MAX_LUMENS).contains(&self.lumens)
            && (Self::MIN_RANGE..=Self::MAX_RANGE).contains(&self.range)
    }

    pub fn component(&self, color: Color) -> PointLight {
        PointLight {
            color,
            intensity: self.lumens,
            range: self.range,
            shadow_maps_enabled: self.shadows,
            ..Default::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Node, Project, Shape};

    #[test]
    fn old_node_defaults_preserve_light_output_and_json() {
        let node = Node::new(Shape::Light);
        let value = serde_json::to_value(node).unwrap();
        assert!(value.get("point_light").is_none());
        let decoded: Node = serde_json::from_value(value.clone()).unwrap();
        assert_eq!(serde_json::to_value(&decoded).unwrap(), value);
        let light = decoded.point_light.component(Color::WHITE);
        assert_eq!((light.intensity, light.range), (400_000., 24.));
        assert!(!light.shadow_maps_enabled);
    }

    #[test]
    fn edited_light_round_trips_and_maps_to_bevy() {
        let mut p = Project::template("Lighting", false);
        let mut a = Node::new(Shape::Light);
        a.point_light = PointSettings {
            lumens: 1_200.,
            range: 7.5,
            shadows: true,
        };
        p.scenes[0].actors.push(a);
        let loaded: Project = serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
        assert_eq!(loaded, p);
        assert!(loaded.validate().is_ok());
        let color = Color::srgb_u8(40, 100, 220);
        let light = loaded.scenes[0].actors[0].point_light.component(color);
        assert_eq!(
            (light.color, light.intensity, light.range),
            (color, 1_200., 7.5)
        );
        assert!(light.shadow_maps_enabled);
    }

    #[test]
    fn invalid_intensity_or_range_is_rejected_by_project_validation() {
        let mut p = Project::template("Lighting", false);
        p.scenes[0].actors.push(Node::new(Shape::Light));
        for (lumens, range) in [(f32::NAN, 1.), (-1., 1.), (1., 0.1), (1., f32::INFINITY)] {
            p.scenes[0].actors[0].point_light = PointSettings {
                lumens,
                range,
                shadows: true,
            };
            assert!(p.validate().is_err());
        }
    }
}
