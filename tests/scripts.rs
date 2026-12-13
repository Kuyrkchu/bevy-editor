use glam::Vec3;
use rill::{Project, Run, scripts::*};
#[test]
fn delay_and_reentry() {
    let p = example("Plate");
    let mut r = Run::start(&p, 0);
    r.scene.actors[0].pos.x = -3.;
    for _ in 0..119 {
        r.tick(&p, Vec3::ZERO);
    }
    assert_eq!(r.events, 0);
    r.scene.actors[0].pos.x = -6.;
    r.tick(&p, Vec3::ZERO);
    assert_eq!(r.scripts.memory(1).unwrap().timer, 0.);
    r.scene.actors[0].pos.x = -3.;
    for _ in 0..120 {
        r.tick(&p, Vec3::ZERO);
    }
    assert_eq!(r.events, 1, "{:?}", r.scripts.console);
    assert_eq!(r.scripts.hint, "Проход открыт");
    for _ in 0..180 {
        r.tick(&p, Vec3::ZERO);
    }
    assert_eq!(r.events, 1);
    assert!(r.scripts.hint.is_empty());
}
#[test]
fn finish_level() {
    let p = example("Delay");
    let mut r = Run::start(&p, 0);
    for (n, v) in [(36, Vec3::X), (125, Vec3::ZERO), (180, Vec3::X)] {
        for _ in 0..n {
            r.tick(&p, v);
        }
    }
    assert!(r.won);
    assert_eq!((r.score, r.events), (2, 1));
}
#[test]
fn key_edges() {
    let p = example("Action");
    let mut r = Run::start(&p, 0);
    r.scene.actors[0].pos.x = -3.;
    r.reload_script(1, INTERACT).unwrap();
    for held in [true, true, true, false, true] {
        r.tick_action(&p, Vec3::ZERO, held);
    }
    assert_eq!(r.events, 2, "{:?}", r.scripts.console);
}
#[test]
fn replace_while_running() {
    let p = example("Delay");
    let mut r = Run::start(&p, 0);
    r.reload_script(1, "state += 1;").unwrap();
    r.tick(&p, Vec3::ZERO);
    assert!(r.reload_script(1, "if (").is_err());
    r.tick(&p, Vec3::ZERO);
    r.reload_script(1, "state *= 3;").unwrap();
    r.tick(&p, Vec3::ZERO);
    assert_eq!(r.scripts.memory(1).unwrap().state, 6);
    assert_eq!(p.scenes[0].actors[1].script, PLATE);
}
#[test]
fn isolate_failures() {
    let p = example("Delay");
    let mut r = Run::start(&p, 0);
    r.reload_script(1, "state = 4; emit = 1;").unwrap();
    r.reload_script(2, "state += 1; log = \"tick\";").unwrap();
    for _ in 0..90 {
        r.tick(&p, Vec3::ZERO);
    }
    assert_eq!(r.scripts.memory(1).unwrap().state, 0);
    assert_eq!(r.scripts.memory(2).unwrap().state, 90);
    assert_eq!(r.scripts.console.len(), 64);
    assert_eq!(r.scripts.errors, 1);
}
#[test]
fn check_before_export() {
    let mut p = example("Delay");
    let data = serde_json::to_string(&p).unwrap();
    assert_eq!(serde_json::from_str::<Project>(&data).unwrap(), p);
    p.scenes[0].actors[1].script = "bad_typo += 1;".into();
    assert!(p.check_scripts().unwrap_err().contains("Switch"));
    let out = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    assert!(p.export(&out, &out, &out).unwrap_err().contains("Switch"));
    assert!(!out.exists());
}
#[test]
fn limits() {
    check(CLOCK).unwrap();
    for src in [
        "loop { }",
        "while true {}",
        "eval(\"1\")",
        "unknown_name = 0;",
        &" ".repeat(MAX_BYTES + 1),
    ] {
        assert!(check(src).is_err(), "{src}");
    }
}
