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
    // The trigger counts only uninterrupted time on the plate and fires once.
    let cases = [
        (
            "right=36,idle=105",
            "ticks=141 score=1 events=0 won=false",
            None,
        ),
        (
            "right=36,idle=106",
            "ticks=142 score=1 events=1 won=false",
            Some(142),
        ),
        (
            "right=36,idle=60,left=36,right=36,idle=105",
            "ticks=273 score=1 events=0 won=false",
            None,
        ),
        (
            "right=36,idle=60,left=36,right=36,idle=106",
            "ticks=274 score=1 events=1 won=false",
            Some(274),
        ),
        (
            "right=36,idle=125,left=36,right=36,idle=125,right=180",
            "ticks=452 score=2 events=1 won=true",
            Some(142),
        ),
        (
            "right=36,idle=125,right=180",
            "score=2 events=1 won=true",
            Some(142),
        ),
    ];
    let source_logs = cases.map(|(actions, expected, door_tick)| {
        let log = replay(Path::new(bin), Some(&game), actions);
        assert!(log.trim_end().ends_with(expected), "{actions}: {log}");
        let mut door_events = log.lines().filter(|line| line.contains("Дверь запущена"));
        match door_tick {
            Some(tick) => assert_eq!(
                door_events.next(),
                Some(format!("[{tick}] Switch · Дверь запущена").as_str()),
                "{actions}: {log}"
            ),
            None => (),
        }
        assert!(door_events.next().is_none(), "{actions}: {log}");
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
    for ((actions, _, _), source_log) in cases.into_iter().zip(source_logs) {
        assert_eq!(replay(&exe, None, actions), source_log);
    }
    fs::remove_dir_all(&temp).unwrap();
}
#[test]
fn relocated_platformer_keeps_jump_and_landing_replays() {
    let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    let source = root.join("Skyline source");
    let original = root.join("Original build");
    let relocated = root.join("Relocated 2D game");
    let unrelated = root.join("Unrelated cwd");
    fs::create_dir_all(&source).unwrap();
    fs::create_dir(&unrelated).unwrap();
    fs::copy("samples/Skyline/project.json", source.join("project.json")).unwrap();
    let bin = env!("CARGO_BIN_EXE_rill");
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
        ("right=170", "ticks=170 score=0 events=0 won=false", false),
        (
            "right=90,right+space=80",
            "ticks=170 score=0 events=0 won=false",
            true,
        ),
        (
            "right=32,right+space=50,right=8,right+space=80",
            "ticks=136 score=1 events=0 won=true",
            true,
        ),
    ];
    let source_logs = cases.map(|(actions, expected, lands)| {
        let log = replay(Path::new(bin), Some(&source), actions);
        assert!(log.trim_end().ends_with(expected), "{actions}: {log}");
        assert_eq!(log.contains("Касание платформы"), lands, "{actions}: {log}");
        log
    });
    let export = Command::new(bin)
        .arg("--export")
        .arg(&source)
        .arg(&original)
        .current_dir(&unrelated)
        .output()
        .unwrap();
    assert!(
        export.status.success(),
        "{}",
        String::from_utf8_lossy(&export.stderr)
    );
    fs::remove_dir_all(&source).unwrap();
    fs::rename(&original, &relocated).unwrap();
    let game = relocated.join(format!("Game{}", std::env::consts::EXE_SUFFIX));
    for ((actions, _, _), source_log) in cases.into_iter().zip(source_logs) {
        assert_eq!(replay(&game, None, actions), source_log, "{actions}");
    }
    fs::remove_dir_all(&root).unwrap();
}
