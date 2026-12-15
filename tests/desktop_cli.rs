use rill::Project;
use std::{fs, path::Path, process::Command};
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
fn relocated_scripted_export_replays_timer() {
    let temp = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    let game = temp.join("Delay source");
    let build = temp.join("Original export");
    let relocated = temp.join("Relocated export with spaces");
    let unrelated = temp.join("Unrelated cwd");
    fs::create_dir_all(&unrelated).unwrap();
    let bin = env!("CARGO_BIN_EXE_rill");
    assert!(
        Command::new(bin)
            .arg("--delay")
            .arg(&game)
            .status()
            .unwrap()
            .success()
    );
    let replay = |exe: &Path, project: Option<&Path>, actions: &str| {
        let mut command = Command::new(exe);
        command.arg("--simulate");
        if let Some(project) = project {
            command.arg(project);
        }
        let output = command
            .arg(actions)
            .current_dir(&unrelated)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap()
    };
    let cases = [
        ("right=36,idle=100", "ticks=136 score=1 events=0 won=false"),
        ("right=36,idle=125,right=180", "score=2 events=1 won=true"),
    ];
    let source_logs = cases.map(|(actions, expected)| {
        let log = replay(Path::new(bin), Some(&game), actions);
        assert!(log.trim_end().ends_with(expected), "{log}");
        log
    });
    assert!(
        Command::new(bin)
            .arg("--export")
            .arg(&game)
            .arg(&build)
            .status()
            .unwrap()
            .success()
    );
    fs::remove_dir_all(&game).unwrap();
    fs::rename(&build, &relocated).unwrap();
    assert!(relocated.join("Godot-LICENSE.txt").is_file());
    let exe = relocated.join(format!("Game{}", std::env::consts::EXE_SUFFIX));
    for ((actions, _), source_log) in cases.into_iter().zip(source_logs) {
        assert_eq!(replay(&exe, None, actions), source_log);
    }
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
