//! Small authoring tools, independent of editor UI and the optional Forma executable.
use crate::{Node, Result, Shape, asset, err};
use glam::Vec3;
use std::io::Write;
use std::path::Path;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Boolean {
    #[default]
    Cut,
    Add,
    Intersect,
}
impl Boolean {
    pub const ALL: [Self; 3] = [Self::Cut, Self::Add, Self::Intersect];
    pub fn label(self) -> &'static str {
        match self {
            Self::Cut => "Difference",
            Self::Add => "Union",
            Self::Intersect => "Intersection",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Primitive {
    Box,
    #[default]
    Cylinder,
    Sphere,
}
impl Primitive {
    pub const ALL: [Self; 3] = [Self::Box, Self::Cylinder, Self::Sphere];
    pub fn label(self) -> &'static str {
        match self {
            Self::Box => "Box",
            Self::Cylinder => "Cylinder",
            Self::Sphere => "Sphere",
        }
    }
}

pub struct GeometryRecipe {
    pub size: [f32; 3],
    pub radius: f32,
    pub depth: f32,
    pub offset: [f32; 3],
    pub operation: Boolean,
    pub operand: Primitive,
}
impl Default for GeometryRecipe {
    fn default() -> Self {
        Self {
            size: [4., 2., 0.4],
            radius: 0.5,
            depth: 1.,
            offset: [0.; 3],
            operation: Boolean::Cut,
            operand: Primitive::Cylinder,
        }
    }
}
impl GeometryRecipe {
    pub fn script(&self) -> Result<String> {
        if self.size.iter().any(|v| !(0.1..=100.).contains(v))
            || !(0.05..=10.).contains(&self.radius)
            || !(0.1..=100.).contains(&self.depth)
            || self.offset.iter().any(|v| !(-100.0..=100.).contains(v))
        {
            return Err("Invalid geometry parameters".into());
        }
        let [w, h, d] = self.size;
        let [x, y, z] = self.offset;
        let r = self.radius;
        let depth = self.depth;
        let tool = match self.operand {
            Primitive::Box => format!("box({},{},{depth})", r * 2., r * 2.),
            Primitive::Cylinder => format!("cyl({r},{depth})"),
            Primitive::Sphere => format!("sphere({r})"),
        };
        let op = match self.operation {
            Boolean::Cut => "cut",
            Boolean::Add => "add",
            Boolean::Intersect => "intersect",
        };
        // Underscore-prefixed mesh variables are local and excluded from scene exports.
        Ok(format!(
            "_cutter = {tool} | move({x},{y},{z})\npart = box({w},{h},{d}) | {op}(_cutter)"
        ))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Material {
    pub tint: [u8; 3],
    pub metallic: f32,
    pub roughness: f32,
    pub texture: String,
}
impl Material {
    pub fn from_node(node: &Node) -> Self {
        Self {
            tint: node.tint,
            metallic: node.metallic,
            roughness: node.roughness,
            texture: node.file.clone(),
        }
    }

    pub fn preset(name: usize) -> Self {
        let (tint, metallic, roughness) = match name {
            1 => ([182, 191, 200], 1., 0.28),
            2 => ([106, 92, 81], 0., 0.93),
            3 => ([199, 144, 59], 0.88, 0.38),
            _ => ([190, 190, 190], 0., 0.5),
        };
        Self {
            tint,
            metallic,
            roughness,
            texture: String::new(),
        }
    }

    pub fn supported(node: &Node) -> bool {
        matches!(node.shape, Shape::Box | Shape::Sphere | Shape::Cylinder)
    }

    pub fn apply(&self, node: &mut Node) -> Result<()> {
        if !Self::supported(node)
            || !(0.0..=1.).contains(&self.metallic)
            || !(0.0..=1.).contains(&self.roughness)
            || (!self.texture.is_empty()
                && (!asset(&self.texture) || !self.texture.ends_with(".png")))
        {
            return Err("Unsupported material or invalid texture".into());
        }
        node.tint = self.tint;
        node.metallic = self.metallic;
        node.roughness = self.roughness;
        node.file.clone_from(&self.texture);
        Ok(())
    }
}

pub const SIDE: usize = 33;
#[derive(Clone, Debug, PartialEq)]
pub struct Terrain {
    heights: Vec<f32>,
}
impl Default for Terrain {
    fn default() -> Self {
        Self {
            heights: vec![0.; SIDE * SIDE],
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Brush {
    #[default]
    Raise,
    Lower,
    Smooth,
    Flatten,
}
impl Terrain {
    pub fn height(&self, x: usize, z: usize) -> f32 {
        self.heights[z.min(SIDE - 1) * SIDE + x.min(SIDE - 1)]
    }

    pub fn paint(&mut self, x: usize, z: usize, radius: usize, strength: f32, brush: Brush) {
        let radius = radius.clamp(1, 12) as f32;
        let strength = strength.clamp(0., 1.);
        if !strength.is_finite() {
            return;
        }
        let old = self.clone();
        let target = old.height(x, z);
        for j in 0..SIDE {
            for i in 0..SIDE {
                let d = ((i as f32 - x as f32).powi(2) + (j as f32 - z as f32).powi(2)).sqrt();
                let weight = (1. - d / radius).max(0.) * strength;
                if weight == 0. {
                    continue;
                }
                let h = old.height(i, j);
                let next = match brush {
                    Brush::Raise => h + weight,
                    Brush::Lower => h - weight,
                    Brush::Flatten => h + (target - h) * weight,
                    Brush::Smooth => {
                        let avg = (old.height(i.saturating_sub(1), j)
                            + old.height(i + 1, j)
                            + old.height(i, j.saturating_sub(1))
                            + old.height(i, j + 1))
                            * 0.25;
                        h + (avg - h) * weight
                    }
                };
                self.heights[j * SIDE + i] = next.clamp(-16., 16.);
            }
        }
    }

    pub fn glb(&self, size: f32) -> Result<Vec<u8>> {
        if !(1.0..=200.).contains(&size) {
            return Err("Terrain size out of range".into());
        }
        let step = size / (SIDE - 1) as f32;
        let mut positions = Vec::new();
        let mut normals = Vec::new();
        let mut indices = Vec::new();
        let min_h = self.heights.iter().copied().fold(f32::INFINITY, f32::min);
        let max_h = self
            .heights
            .iter()
            .copied()
            .fold(f32::NEG_INFINITY, f32::max);
        for z in 0..SIDE {
            for x in 0..SIDE {
                positions.extend([
                    x as f32 * step - size * 0.5,
                    self.height(x, z),
                    z as f32 * step - size * 0.5,
                ]);
                let dx = self.height(x + 1, z) - self.height(x.saturating_sub(1), z);
                let dz = self.height(x, z + 1) - self.height(x, z.saturating_sub(1));
                normals.extend(Vec3::new(-dx, 2. * step, -dz).normalize().to_array());
                if x + 1 < SIDE && z + 1 < SIDE {
                    let a = (z * SIDE + x) as u16;
                    let b = a + 1;
                    let c = a + SIDE as u16;
                    let d = c + 1;
                    indices.extend([a, c, b, b, c, d]);
                }
            }
        }
        let mut bin = Vec::new();
        for v in &positions {
            bin.extend(v.to_le_bytes());
        }
        let normal_offset = bin.len();
        for v in &normals {
            bin.extend(v.to_le_bytes());
        }
        let index_offset = bin.len();
        for v in &indices {
            bin.extend(v.to_le_bytes());
        }
        let index_bytes = bin.len() - index_offset;
        while bin.len() % 4 != 0 {
            bin.push(0);
        }
        let doc = serde_json::json!({
            "asset": {"version":"2.0","generator":"Bevy Editor terrain"},
            "scene":0, "scenes":[{"nodes":[0]}],
            "nodes":[{"mesh":0,"name":"Terrain"}],
            "meshes":[{"primitives":[{"attributes":{"POSITION":0,"NORMAL":1},"indices":2,"material":0}]}],
            "materials":[{"pbrMetallicRoughness":{"baseColorFactor":[0.22,0.42,0.17,1.0],"metallicFactor":0.0,"roughnessFactor":0.9}}],
            "buffers":[{"byteLength":bin.len()}],
            "bufferViews":[
                {"buffer":0,"byteOffset":0,"byteLength":normal_offset,"target":34962},
                {"buffer":0,"byteOffset":normal_offset,"byteLength":index_offset-normal_offset,"target":34962},
                {"buffer":0,"byteOffset":index_offset,"byteLength":index_bytes,"target":34963}
            ],
            "accessors":[
                {"bufferView":0,"componentType":5126,"count":SIDE*SIDE,"type":"VEC3","min":[-size*0.5,min_h,-size*0.5],"max":[size*0.5,max_h,size*0.5]},
                {"bufferView":1,"componentType":5126,"count":SIDE*SIDE,"type":"VEC3"},
                {"bufferView":2,"componentType":5123,"count":indices.len(),"type":"SCALAR"}
            ]
        });
        let mut json = serde_json::to_vec(&doc).map_err(err)?;
        while json.len() % 4 != 0 {
            json.push(b' ');
        }
        let mut out = b"glTF".to_vec();
        for word in [
            2,
            (28 + json.len() + bin.len()) as u32,
            json.len() as u32,
            0x4e4f534a,
        ] {
            out.extend(word.to_le_bytes());
        }
        out.extend(json);
        out.extend((bin.len() as u32).to_le_bytes());
        out.extend(0x004e4942u32.to_le_bytes());
        out.extend(bin);
        Ok(out)
    }

    pub fn export(&self, project: &Path, name: &str, size: f32) -> Result<String> {
        if project.as_os_str().is_empty() || !asset(name) || !name.ends_with(".glb") {
            return Err("Choose a project and a new GLB filename".into());
        }
        let bytes = self.glb(size)?;
        let dir = project.join("assets");
        std::fs::create_dir_all(&dir).map_err(err)?;
        let path = dir.join(name);
        let mut file = std::fs::File::create_new(&path).map_err(err)?;
        if let Err(e) = file.write_all(&bytes) {
            drop(file);
            let _ = std::fs::remove_file(path);
            return Err(err(e));
        }
        Ok(name.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recipes_validate_and_materials_apply() {
        let mut recipe = GeometryRecipe::default();
        assert!(recipe.script().unwrap().contains("cut(_cutter)"));
        recipe.operation = Boolean::Add;
        assert!(recipe.script().unwrap().contains("add(_cutter)"));
        recipe.operation = Boolean::Intersect;
        assert!(recipe.script().unwrap().contains("intersect(_cutter)"));
        recipe.radius = f32::NAN;
        assert!(recipe.script().is_err());
        let mut node = Node::new(Shape::Box);
        let material = Material::preset(1);
        material.apply(&mut node).unwrap();
        assert_eq!(Material::from_node(&node), material);
        assert!(material.apply(&mut Node::new(Shape::Model)).is_err());
    }

    #[test]
    fn terrain_mesh_and_export() {
        let mut terrain = Terrain::default();
        terrain.paint(16, 16, 4, 1., Brush::Raise);
        assert_eq!(terrain.height(16, 16), 1.);
        assert_eq!(terrain.height(0, 0), 0.);
        terrain.paint(16, 16, 4, 0.5, Brush::Lower);
        assert_eq!(terrain.height(16, 16), 0.5);
        let dir = std::env::temp_dir().join(format!("bevy-terrain-{}", uuid::Uuid::new_v4()));
        terrain.export(&dir, "Terrain.glb", 32.).unwrap();
        let path = dir.join("assets/Terrain.glb");
        assert!(crate::forma::animation_names(&path).unwrap().is_empty());
        assert!(terrain.export(&dir, "Terrain.glb", 32.).is_err());
        let bytes = std::fs::read(path).unwrap();
        let n = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
        let doc: serde_json::Value = serde_json::from_slice(&bytes[20..20 + n]).unwrap();
        assert_eq!(doc["accessors"][0]["count"], SIDE * SIDE);
        assert_eq!(doc["accessors"][2]["count"], (SIDE - 1) * (SIDE - 1) * 6);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
