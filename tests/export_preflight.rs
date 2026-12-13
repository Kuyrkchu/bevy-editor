use rill::{Node, Project, Scene, Shape, graphics_config};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

struct Scratch(PathBuf);
impl Scratch {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("bevy-export-check-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn rejected(bin: &Path, project: &Path, export: &Path, expected: &str) {
    for command in ["--check", "--export"] {
        let mut run = Command::new(bin);
        run.arg(command).arg(project);
        if command == "--export" {
            run.arg(export);
        }
        let out = run.output().unwrap();
        assert!(!out.status.success(), "{command} unexpectedly succeeded");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(err.contains(expected), "{command}: {err}");
        assert!(!export.exists(), "{command} created the destination");
    }
}

#[test]
fn check_and_export_report_the_same_project_dependency_failures() {
    let scratch = Scratch::new();
    let source = scratch.0.join("Project");
    let export = scratch.0.join("Export");
    let bin = Path::new(env!("CARGO_BIN_EXE_rill"));
    let mut p = Project::template("Preflight", false);
    let mut sprite = Node::new(Shape::Sprite);
    sprite.file = "missing-prop.png".into();
    p.scenes[0].actors.push(sprite);
    let mut prefab = Scene::blank("Prefab");
    prefab.music = "prefab-theme.ogg".into();
    p.prefabs.push(prefab);
    p.save(&source).unwrap();

    rejected(bin, &source, &export, "missing-prop.png");
    image::RgbImage::from_pixel(1, 1, image::Rgb([90, 160, 200]))
        .save(source.join("assets/missing-prop.png"))
        .unwrap();
    rejected(bin, &source, &export, "prefab-theme.ogg");

    p.prefabs[0].music.clear();
    p.save(&source).unwrap();
    let graphics = source.join(graphics_config::DEFAULTS_FILE);
    fs::write(&graphics, b"not-json").unwrap();
    rejected(bin, &source, &export, "Invalid graphics.json");

    graphics_config::save(&graphics, &graphics_config::Settings::default()).unwrap();
    assert!(
        Command::new(bin)
            .arg("--check")
            .arg(&source)
            .status()
            .unwrap()
            .success()
    );
    assert!(
        Command::new(bin)
            .arg("--export")
            .arg(&source)
            .arg(&export)
            .status()
            .unwrap()
            .success()
    );
    assert!(export.join(graphics_config::DEFAULTS_FILE).is_file());
    assert!(export.join("assets/missing-prop.png").is_file());
    assert!(
        Command::new(export.join(format!("Game{}", std::env::consts::EXE_SUFFIX)))
            .arg("--check")
            .current_dir(&scratch.0)
            .status()
            .unwrap()
            .success()
    );
}
