use glam::Vec3;
use rill::{Project, Role, Run, platform::*};

fn fixture() -> Project {
    let mut p = example("Test");
    p.scenes[0].actors.truncate(2);
    p
}
#[test]
fn skyline_wins_and_replays() {
    let p = example("Skyline");
    for _ in 0..2 {
        let mut r = Run::start(&p, 0);
        for (ticks, space) in [(32, false), (50, true), (8, false), (80, true)] {
            for _ in 0..ticks {
                r.tick_action(&p, Vec3::X, space);
            }
        }
        assert!(r.won);
        assert_eq!(r.score, 1);
        assert_eq!(r.scripts.frame, 136);
        assert_eq!(r.scripts.errors, 0);
        assert!(!r.scripts.console.is_empty());
    }
}
#[test]
fn sweep_through_thin_platform() {
    let mut p = fixture();
    let nodes = &mut p.scenes[0].actors;
    nodes[1].size.y = 0.01;
    nodes[1].pos.y = -0.005;
    nodes[1].pos.z = 50.;
    nodes[0].pos.y = 0.75;
    let mut r = Run::start(&p, 0);
    r.motion[0].velocity = -59.;
    r.tick(&p, Vec3::ZERO);
    assert!(r.motion[0].grounded);
    assert!((r.scene.world(0).y - 0.5).abs() < 0.00001);
    r.scene.actors[1].mask = 0;
    r.tick(&p, Vec3::ZERO);
    assert!(!r.motion[0].grounded);
}
#[test]
fn jump_preview_matches_motion() {
    let p = fixture();
    let mut r = Run::start(&p, 0);
    r.tick(&p, Vec3::ZERO);
    let origin = r.scene.world(0);
    for pt in trajectory(Settings::default(), 5.) {
        for _ in 0..2 {
            r.tick_action(&p, Vec3::X, true);
        }
        assert!((r.scene.world(0) - origin - pt).length() < 0.0001);
    }
}
#[test]
fn late_jump_and_no_repeat() {
    let p = fixture();
    let mut r = Run::start(&p, 0);
    r.tick(&p, Vec3::ZERO);
    r.scene.actors[1].visible = false;
    for _ in 0..3 {
        r.tick(&p, Vec3::ZERO);
    }
    r.tick_action(&p, Vec3::ZERO, true);
    assert!(r.motion[0].velocity > 0.);
    r.scene.actors[1].visible = true;
    for _ in 0..65 {
        r.tick_action(&p, Vec3::ZERO, true);
    }
    assert!(r.motion[0].grounded);
}
#[test]
fn early_press_buffers_until_landing() {
    let mut p = fixture();
    p.scenes[0].actors[0].pos.y = 0.53;
    let mut r = Run::start(&p, 0);
    r.tick_action(&p, Vec3::ZERO, true);
    assert!(r.motion[0].velocity < 0.);
    for _ in 0..5 {
        r.tick(&p, Vec3::ZERO);
    }
    assert!(r.motion[0].velocity > 0.);
}
#[test]
fn pass_up_land_on_top() {
    let mut p = fixture();
    let mut n = block(Vec3::ZERO, Vec3::ZERO);
    n.role = Role::OneWay;
    n.pos = Vec3::new(-6., 1.5, 0.);
    p.scenes[0].actors.push(n);
    let mut r = Run::start(&p, 0);
    r.tick(&p, Vec3::ZERO);
    for _ in 0..60 {
        r.tick_action(&p, Vec3::ZERO, true);
    }
    assert!(r.motion[0].grounded);
    assert!((r.scene.world(0).y - 2.25).abs() < 0.0001);
}
#[test]
fn ceiling_and_wall() {
    let mut p = fixture();
    p.scenes[0]
        .actors
        .push(block(Vec3::new(-5., 0., 0.), Vec3::new(-5., 3., 0.)));
    p.scenes[0]
        .actors
        .push(block(Vec3::new(-7., 2., 0.), Vec3::new(-5., 2., 0.)));
    let mut r = Run::start(&p, 0);
    r.tick(&p, Vec3::ZERO);
    for _ in 0..60 {
        r.tick_action(&p, Vec3::X, true);
        let v = r.scene.world(0);
        assert!(v.y <= 1.251 && v.x <= -5.649);
    }
}
#[test]
fn moving_lift() {
    for dy in [-0.5, 0.5] {
        let mut p = fixture();
        p.scenes[0].actors[1].travel = Vec3::new(1., dy, 0.);
        let mut r = Run::start(&p, 0);
        for _ in 0..360 {
            r.tick(&p, Vec3::ZERO);
            let d = r.scene.world(0) - r.scene.world(1);
            assert!(r.motion[0].grounded);
            assert!(
                (d.y - 1.).abs() < 0.001 && (d.x + 1.).abs() < 0.001,
                "{d:?}"
            );
        }
    }
}
#[test]
fn checkpoint_restores_player_only() {
    let mut p = fixture();
    let mut flag = block(Vec3::ZERO, Vec3::ZERO);
    flag.role = Role::Checkpoint;
    flag.pos = Vec3::new(-5., 0.5, 0.);
    p.scenes[0].actors.push(flag);
    let mut r = Run::start(&p, 0);
    for _ in 0..12 {
        r.tick(&p, Vec3::X);
    }
    let spawn = r.motion[0].checkpoint.unwrap();
    r.score = 3;
    r.scene.actors[0].pos.y = -20.;
    r.tick(&p, Vec3::ZERO);
    assert!((r.scene.world(0) - spawn).length() < 0.0001);
    assert_eq!(r.score, 3);
}
#[test]
fn legacy_top_down_and_validation() {
    let p = Project::template("Top", true);
    let data = serde_json::to_string(&p).unwrap();
    assert!(!data.contains("\"platform\""));
    let mut p = fixture();
    p.scenes[0].platform.as_mut().unwrap().gravity = 0.;
    assert!(p.validate().is_err());
}
#[test]
fn block_drag_both_directions() {
    let a = Vec3::new(-2., 1., 0.);
    let b = Vec3::new(1., 2., 0.);
    assert_eq!(block(a, b).pos, block(b, a).pos);
    assert_eq!(block(a, b).size, Vec3::new(3.5, 1.5, 1.));
}
#[test]
fn camera_tracks_high_and_low_without_bobbing() {
    assert_eq!(camera_target(Vec3::new(4., 1., 9.), 10.), Vec3::X * 4.);
    assert!(camera_target(Vec3::Y * 12., 10.).y > 10.);
    assert!(camera_target(Vec3::NEG_Y * 12., 10.).y < -10.);
}
#[test]
fn diagnostics_find_bad_spawn() {
    let mut p = fixture();
    p.scenes[0].actors[0].pos.y = -0.4;
    assert!(
        p.diagnostics(std::path::Path::new("."))
            .iter()
            .any(|s| s.contains("внутри"))
    );
    p.scenes[0].actors[0].pos.y = -15.;
    assert!(
        p.diagnostics(std::path::Path::new("."))
            .iter()
            .any(|s| s.contains("порога"))
    );
}
