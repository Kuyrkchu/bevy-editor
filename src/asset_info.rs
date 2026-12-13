//! Read asset metadata without loading meshes or decoding full textures.
use crate::{Result, asset, err, forma};
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Details {
    Image { width: u32, height: u32 },
    Model { clips: Vec<String> },
    Audio,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssetInfo {
    pub bytes: u64,
    pub details: Details,
}

pub fn inspect(project: &Path, name: &str) -> Result<AssetInfo> {
    if !asset(name) {
        return Err("Invalid asset name".into());
    }
    let path = project.join("assets").join(name);
    let meta = path.symlink_metadata().map_err(err)?;
    if !meta.is_file() {
        return Err("Expected regular asset file".into());
    }
    let details = if name.ends_with(".png") {
        let (width, height) = image::image_dimensions(&path).map_err(err)?;
        Details::Image { width, height }
    } else if name.ends_with(".glb") {
        Details::Model {
            clips: forma::animation_names(&path)?,
        }
    } else {
        Details::Audio
    };
    Ok(AssetInfo {
        bytes: meta.len(),
        details,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn inspect_png_and_reject_invalid_names() {
        let dir = std::env::temp_dir().join(format!("rill-inspect-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(dir.join("assets")).unwrap();
        let path = dir.join("assets/example.png");
        image::RgbaImage::new(12, 8).save(&path).unwrap();
        let info = inspect(&dir, "example.png").unwrap();
        assert_eq!(
            info.details,
            Details::Image {
                width: 12,
                height: 8
            }
        );
        assert!(info.bytes > 0);
        assert!(inspect(&dir, "../example.png").is_err());
        assert!(inspect(&dir, "missing.png").is_err());
        fs::write(dir.join("assets/bad.glb"), b"broken").unwrap();
        assert!(inspect(&dir, "bad.glb").is_err());
        fs::remove_dir_all(dir).unwrap();
    }
}
