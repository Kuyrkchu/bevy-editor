use rill::{Node, Project, Role, Shape};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("bevy-editor-smoke-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn run_ok(command: &mut Command) -> String {
    let output = command.output().unwrap();
    assert!(
        output.status.success(),
        "{command:?} failed: {}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn newly_authored_project_runs_from_a_relocated_export_without_source() {
    let scratch = Scratch::new();
    let source = scratch.0.join("New 3D Project");
    let export = scratch.0.join("Initial Export");
    let release = scratch.0.join("Moved Export");
    let unrelated = scratch.0.join("Unrelated Working Directory");
    fs::create_dir(&unrelated).unwrap();
    let editor = Path::new(env!("CARGO_BIN_EXE_rill"));
    run_ok(Command::new(editor).arg("--new").arg(&source));
    let mut project = Project::load(&source).unwrap();
    assert!(project.scenes[0].actors.is_empty());
    for (name, role, x) in [
        ("Player", Role::Player, 0.),
        ("Token", Role::Pickup, 1.5),
        ("Exit", Role::Exit, 3.),
    ] {
        let mut node = Node::new(Shape::Box);
        node.name = name.into();
        node.pos.x = x;
        node.role = role;
        if role == Role::Pickup {
            node.file = "token.png".into();
        }
        project.scenes[0].actors.push(node);
    }
    image::RgbImage::from_pixel(1, 1, image::Rgb([80, 190, 130]))
        .save(source.join("assets/token.png"))
        .unwrap();
    project.save(&source).unwrap();
    let saved = fs::read(source.join("project.json")).unwrap();
    run_ok(Command::new(editor).arg("--check").arg(&source));
    let source_run = run_ok(
        Command::new(editor)
            .arg("--simulate")
            .arg(&source)
            .arg("right=90")
            .current_dir(&unrelated),
    );
    assert!(
        source_run.contains("score=1 events=0 won=true"),
        "{source_run}"
    );
    assert_eq!(fs::read(source.join("project.json")).unwrap(), saved);
    run_ok(
        Command::new(editor)
            .arg("--export")
            .arg(&source)
            .arg(&export),
    );
    let texture = fs::read(source.join("assets/token.png")).unwrap();
    fs::remove_dir_all(&source).unwrap();
    fs::rename(export, &release).unwrap();

    assert_eq!(Project::load(&release).unwrap(), project);
    assert_eq!(fs::read(release.join("assets/token.png")).unwrap(), texture);
    let game = release.join(format!("Game{}", std::env::consts::EXE_SUFFIX));
    run_ok(Command::new(&game).arg("--check").current_dir(&unrelated));
    let export_run = run_ok(
        Command::new(&game)
            .args(["--simulate", "right=90"])
            .current_dir(&unrelated),
    );
    assert_eq!(export_run, source_run);
}

#[test]
fn import_then_export_game() {
    let temp = std::env::temp_dir().join(format!(
        "rill-cli-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&temp).unwrap();
    let game = temp.join("GameProject");
    let build = temp.join("Export");
    let bin = env!("CARGO_BIN_EXE_rill");
    let input = "samples/Godot/Bridge.tscn";
    let original = fs::read(input).unwrap();
    assert!(
        Command::new(bin)
            .args(["--import-godot", input])
            .arg(&game)
            .status()
            .unwrap()
            .success()
    );
    assert_eq!(original, fs::read(input).unwrap());
    assert!(game.join("import-report.txt").exists());
    assert!(
        !Command::new(bin)
            .args(["--import-godot", input])
            .arg(&game)
            .output()
            .unwrap()
            .status
            .success()
    );
    assert!(
        Command::new(bin)
            .arg("--export")
            .arg(&game)
            .arg(&build)
            .status()
            .unwrap()
            .success()
    );
    assert_eq!(
        Project::load(&game).unwrap(),
        Project::load(&build).unwrap()
    );
    let exe = build.join(format!("Game{}", std::env::consts::EXE_SUFFIX));
    assert!(
        Command::new(exe)
            .arg("--check")
            .current_dir(&temp)
            .status()
            .unwrap()
            .success()
    );
    fs::remove_dir_all(&temp).unwrap();
}
#[test]
fn scripted_export_wins() {
    let temp = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    let game = temp.join("Delay");
    let build = temp.join("Game");
    let bin = env!("CARGO_BIN_EXE_rill");
    assert!(
        Command::new(bin)
            .arg("--delay")
            .arg(&game)
            .status()
            .unwrap()
            .success()
    );
    assert!(
        Command::new(bin)
            .arg("--export")
            .arg(&game)
            .arg(&build)
            .status()
            .unwrap()
            .success()
    );
    assert!(build.join("Godot-LICENSE.txt").is_file());
    let exe = build.join(format!("Game{}", std::env::consts::EXE_SUFFIX));
    let out = Command::new(exe)
        .args(["--simulate", "right=36,idle=125,right=180"])
        .output()
        .unwrap();
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("score=2 events=1 won=true"));
    fs::remove_dir_all(&temp).unwrap();
}
#[test]
fn exported_platformer_replays_jumps() {
    let out = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    let bin = env!("CARGO_BIN_EXE_rill");
    assert!(
        Command::new(bin)
            .args(["--export", "samples/Skyline"])
            .arg(&out)
            .status()
            .unwrap()
            .success()
    );
    let game = out.join(format!("Game{}", std::env::consts::EXE_SUFFIX));
    let replay = Command::new(game)
        .args([
            "--simulate",
            "right=32,right+space=50,right=8,right+space=80",
        ])
        .output()
        .unwrap();
    assert!(replay.status.success());
    assert!(
        String::from_utf8_lossy(&replay.stdout).contains("ticks=136 score=1 events=0 won=true")
    );
    fs::remove_dir_all(&out).unwrap();
}
