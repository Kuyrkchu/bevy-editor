//! Explicit, opt-in native Cargo workspace generation for an existing scene project.
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

type Result<T> = std::result::Result<T, String>;

const MAIN: &str = r#"use bevy::prelude::*;

struct GamePlugin;

impl Plugin for GamePlugin {
    fn build(&self, _app: &mut App) {
        // Register your ECS components, systems and plugins here.
        // Query rill::native::SceneNode to identify authored scene entities.
    }
}

fn main() -> std::result::Result<(), String> {
    rill::native::run(GamePlugin)
}
"#;

fn new_file(path: &Path, contents: &str) -> Result<()> {
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    file.write_all(contents.as_bytes())
        .map_err(|e| e.to_string())?;
    file.sync_all().map_err(|e| e.to_string())
}

fn manifest(engine: &Path) -> Result<String> {
    let engine = engine
        .to_str()
        .ok_or("Engine checkout path must be UTF-8")?;
    let quoted = serde_json::to_string(engine).map_err(|e| e.to_string())?;
    Ok(format!(
        "[package]\nname = \"rill-native-game\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[workspace]\n\n[dependencies]\nrill = {{ path = {quoted}, features = [\"native-runtime\"] }}\nbevy = {{ version = \"=0.20.1\", default-features = false, features = [\"3d\", \"audio\", \"png\"] }}\n"
    ))
}

/// Never overwrites or modifies an existing game workspace or project scene.
pub fn create(project: &Path, engine: &Path) -> Result<PathBuf> {
    let project = project.canonicalize().map_err(|e| e.to_string())?;
    rill::Project::load(&project)?;
    let engine = engine.canonicalize().map_err(|e| e.to_string())?;
    let engine_manifest = fs::read_to_string(engine.join("Cargo.toml"))
        .map_err(|e| format!("Engine checkout: {e}"))?;
    if !engine_manifest.contains("name = \"rill\"")
        || !engine_manifest.contains("native-runtime = []")
        || !engine.join("src/native.rs").is_file()
    {
        return Err(
            "Select a compatible Bevy Editor source checkout containing native-runtime".into(),
        );
    }
    let contents = manifest(&engine)?;
    let root = project.join("native");
    fs::create_dir(&root).map_err(|e| {
        format!("Cannot create native workspace (existing directory preserved): {e}")
    })?;
    fs::create_dir(root.join("src")).map_err(|e| e.to_string())?;
    new_file(&root.join("Cargo.toml"), &contents)?;
    new_file(&root.join("src/main.rs"), MAIN)?;
    new_file(&root.join(".gitignore"), "/target/\n")?;
    Ok(root)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_and_entry_point() {
        let path = Path::new("engine with spaces");
        let text = manifest(path).unwrap();
        assert!(text.contains("path = \"engine with spaces\""));
        assert!(text.contains("features = [\"native-runtime\"]"));
        assert!(MAIN.contains("rill::native::run(GamePlugin)"));
    }

    #[test]
    fn new_file_never_overwrites() {
        let root = std::env::temp_dir().join(format!("rill-native-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&root).unwrap();
        let file = root.join("Cargo.toml");
        new_file(&file, "existing").unwrap();
        assert!(new_file(&file, "replacement").is_err());
        assert_eq!(fs::read_to_string(&file).unwrap(), "existing");
        fs::remove_dir_all(root).unwrap();
    }
}
