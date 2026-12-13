//! Persistent bounded GPU particle emitter settings.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub rate: f32,
    pub lifetime: f32,
    pub speed: f32,
    pub radius: f32,
    pub size: f32,
    pub acceleration: f32,
    pub color: [u8; 3],
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            rate: 80.,
            lifetime: 1.5,
            speed: 2.,
            radius: 0.15,
            size: 0.08,
            acceleration: -1.,
            color: [255, 170, 72],
        }
    }
}

impl Settings {
    pub fn valid(&self) -> bool {
        (1.0..=500.).contains(&self.rate)
            && (0.1..=5.).contains(&self.lifetime)
            && (0.0..=20.).contains(&self.speed)
            && (0.01..=5.).contains(&self.radius)
            && (0.01..=1.).contains(&self.size)
            && (-20.0..=20.).contains(&self.acceleration)
    }
    pub fn capacity(&self) -> u32 {
        if !self.valid() {
            return 0;
        }
        ((self.rate * self.lifetime).ceil() as u32 + 32).clamp(64, 4096)
    }
    pub fn preset(index: usize) -> Self {
        match index {
            1 => Self {
                rate: 50.,
                lifetime: 3.,
                speed: 0.6,
                radius: 0.25,
                size: 0.25,
                acceleration: 0.8,
                color: [150, 155, 165],
            },
            2 => Self {
                rate: 150.,
                lifetime: 0.8,
                speed: 5.,
                radius: 0.08,
                size: 0.035,
                acceleration: -8.,
                color: [255, 211, 100],
            },
            _ => Self::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn settings_bounds_and_roundtrip() {
        for i in 0..3 {
            let p = Settings::preset(i);
            assert!(p.valid());
            assert!((64..=4096).contains(&p.capacity()));
            assert_eq!(
                serde_json::from_str::<Settings>(&serde_json::to_string(&p).unwrap()).unwrap(),
                p
            );
        }
        assert!(
            !Settings {
                lifetime: f32::NAN,
                ..Settings::default()
            }
            .valid()
        );
        let mut node = crate::Node::new(crate::Shape::Group);
        node.particles = Some(Settings::default());
        let mut old = serde_json::to_value(node).unwrap();
        old.as_object_mut().unwrap().remove("particles");
        assert!(
            serde_json::from_value::<crate::Node>(old)
                .unwrap()
                .particles
                .is_none()
        );
    }
}
