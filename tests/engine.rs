use glam::Vec3;
use rill::*;
use std::fs;
fn demo() -> Project {
    Project::template("First Light", true)
}
#[test]
fn demo_can_be_completed() {
    let p = demo();
    let mut game = Run::start(&p, 0);
    for (v, n) in [
        (Vec3::Z, 36),
        (Vec3::X, 72),
        (-Vec3::Z, 72),
        (Vec3::X, 60),
        (Vec3::Z, 60),
        (-Vec3::Z, 24),
        (Vec3::X, 12),
    ] {
        for _ in 0..n {
            game.tick(&p, v)
        }
    }
    assert_eq!(game.score, 3);
    assert!(game.won);
}
#[test]
fn parenting() {
    let mut p = demo();
    let s = &mut p.scenes[0];
    let pos = s.world(7);
    s.reparent(7, Some(3)).unwrap();
    s.reparent(3, Some(4)).unwrap();
    assert!(s.reparent(4, Some(7)).is_err());
    assert_eq!(s.world(7), pos);
    s.remove(3);
    assert_eq!(s.world(6), pos);
    p.validate().unwrap();
}
#[test]
fn duplicate_subtree_preserves_local_transforms_and_parent_links() {
    let mut p = Project::template("Hierarchy", false);
    let scene = &mut p.scenes[0];
    scene.actors = vec![
        Node::new(Shape::Box),
        Node::new(Shape::Group),
        Node::new(Shape::Sphere),
        Node::new(Shape::Group),
        Node::new(Shape::Light),
    ];
    // Actor indices need not be in tree order: 3 -> 1 -> 2 -> 0.
    for (i, parent) in [(0, 2), (1, 3), (2, 1)] {
        scene.actors[i].parent = Some(parent);
        scene.actors[i].pos = Vec3::splat(i as f32 + 1.);
    }
    let original = scene.actors.clone();
    assert_eq!(scene.duplicate_subtree(1).unwrap(), 5);
    assert_eq!(scene.actors.len(), 8);
    assert_eq!(&scene.actors[..5], &original);
    assert_eq!(scene.actors[5].parent, Some(3));
    assert_eq!(scene.actors[6].parent, Some(5));
    assert_eq!(scene.actors[7].parent, Some(6));
    assert_eq!(scene.actors[5].name, "Group copy");
    for (source, copy) in [(1, 5), (2, 6), (0, 7)] {
        assert_eq!(scene.world(copy), scene.world(source) + Vec3::X);
    }
    p.validate().unwrap();
}

#[test]
fn duplicate_subtree_rejects_cycles_and_overflow_without_mutation() {
    let mut scene = Scene::blank("Hierarchy");
    scene.actors = vec![Node::new(Shape::Group); 4095];
    scene.actors[1].parent = Some(0);
    let before = scene.clone();
    assert!(scene.duplicate_subtree(4095).is_err());
    assert!(scene.duplicate_subtree(0).is_err());
    assert_eq!(scene, before);

    scene.actors[0].parent = Some(1);
    let before = scene.clone();
    assert!(scene.duplicate_subtree(0).is_err());
    assert_eq!(scene, before);
}
#[test]
fn gate_and_transition() {
    let mut p = demo();
    p.scenes.push(Scene::blank("Next"));
    let mut game = Run::start(&p, 0);
    game.scene.actors[7].pos = game.scene.actors[8].pos;
    game.tick(&p, Vec3::ZERO);
    assert_eq!(game.index, 0);
    for a in &mut game.scene.actors[9..] {
        a.visible = false
    }
    game.tick(&p, Vec3::ZERO);
    assert_eq!(game.index, 1);
    assert!(!game.won);
}
#[test]
fn invalid_data() {
    let mut p = demo();
    p.scenes[0].actors[0].parent = Some(0);
    assert!(p.validate().is_err());
    p = demo();
    p.scenes[0].actors[0].file = "../outside.png".into();
    assert!(p.validate().is_err());
    p = demo();
    p.start = 2;
    assert!(p.validate().is_err());
}
#[test]
fn solid_and_pause() {
    let p = demo();
    let mut g = Run::start(&p, 0);
    for _ in 0..160 {
        g.tick(&p, Vec3::X)
    }
    let x = g.scene.world(7).x;
    assert!(x > -3. && x < -2.7);
    g.paused = true;
    g.tick(&p, -Vec3::X);
    assert_eq!(g.scene.world(7).x, x);
}
#[test]
fn export_only_used_assets() {
    let dir = std::env::temp_dir().join(format!(
        "rill-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let out = dir.join("package");
    let mut p = demo();
    p.save(&dir).unwrap();
    p.scenes[0].actors[0].file = "slate.png".into();
    p.save(&dir).unwrap();
    assert_eq!(Project::load(&dir).unwrap(), p);
    let exe = dir.join("runtime");
    fs::write(&exe, b"test").unwrap();
    assert!(p.export(&dir, &out, &exe).is_err());
    fs::write(dir.join("assets/slate.png"), b"used").unwrap();
    fs::write(dir.join("assets/other.png"), b"unused").unwrap();
    let game = p.export(&dir, &out, &exe).unwrap();
    assert!(game.is_file());
    assert!(out.join("run.rill").is_file());
    assert_eq!(Project::load(&out).unwrap(), p);
    assert!(out.join("assets/slate.png").is_file());
    assert!(!out.join("assets/other.png").exists());
    assert!(p.export(&dir, &out, &exe).is_err());
    fs::remove_dir_all(dir).unwrap();
}
#[test]
fn import_collision() {
    let dir = std::env::temp_dir().join(format!(
        "rill-import-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    let f = dir.join("icon.png");
    fs::write(&f, b"original").unwrap();
    import_asset(&f, &dir).unwrap();
    fs::write(&f, b"other").unwrap();
    assert!(import_asset(&f, &dir).is_err());
    assert_eq!(fs::read(dir.join("assets/icon.png")).unwrap(), b"original");
    fs::remove_dir_all(dir).unwrap();
}
