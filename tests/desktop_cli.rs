use rill::Project;
use std::{fs, process::Command};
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

#[test]
fn fresh_platform_project_preserves_an_edit_in_a_relocated_export() {
    struct Scratch(std::path::PathBuf);
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    let root =
        Scratch(std::env::temp_dir().join(format!("rill-platform-{}", uuid::Uuid::new_v4())));
    fs::create_dir(&root.0).unwrap();
    let source = root.0.join("Fresh Platformer");
    let export = root.0.join("Original Export");
    let relocated = root.0.join("Relocated Game");
    let run_dir = root.0.join("Unrelated Working Directory");
    fs::create_dir(&run_dir).unwrap();
    let bin = env!("CARGO_BIN_EXE_rill");
    let checked = |command: &mut Command| {
        let out = command.output().unwrap();
        assert!(
            out.status.success(),
            "{command:?}: {}\n{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        out.stdout
    };

    checked(Command::new(bin).arg("--platform").arg(&source));
    let mut project = Project::load(&source).unwrap();
    assert!(project.scenes[0].platform.is_some());
    let pilot = project.scenes[0]
        .actors
        .iter_mut()
        .find(|actor| actor.name == "Pilot")
        .unwrap();
    let marker = "FRESH_PLATFORM_LANDED";
    pilot.script = format!("if landed {{ log = \"{marker}\"; }}");
    project.save(&source).unwrap();
    checked(Command::new(bin).arg("--check").arg(&source));

    let inputs = "right=32,right+space=50,right=8,right+space=80";
    let original = checked(
        Command::new(bin)
            .arg("--simulate")
            .arg(&source)
            .arg(inputs)
            .current_dir(&run_dir),
    );
    let replay = String::from_utf8_lossy(&original);
    assert!(replay.contains(marker), "{replay}");
    assert!(
        replay.contains("ticks=136 score=1 events=0 won=true"),
        "{replay}"
    );

    checked(Command::new(bin).arg("--export").arg(&source).arg(&export));
    fs::rename(&source, root.0.join("Moved Source")).unwrap();
    fs::rename(&export, &relocated).unwrap();
    assert!(!source.exists() && !export.exists());
    let game = relocated.join(format!("Game{}", std::env::consts::EXE_SUFFIX));
    let portable = checked(
        Command::new(game)
            .args(["--simulate", inputs])
            .current_dir(&run_dir),
    );
    assert_eq!(portable, original, "relocated 2D replay changed");
}
