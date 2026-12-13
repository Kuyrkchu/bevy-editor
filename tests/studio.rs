use glam::Vec3;
use rill::*;
#[test]
fn legacy_project_migrates() {
    let p = Project::load(std::path::Path::new("samples/FirstLight")).unwrap();
    let copy: Project = serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
    assert_eq!(p, copy);
    assert_eq!(p.bindings, defaults());
    p.validate().unwrap();
}
#[test]
fn reflected_properties() {
    use bevy::reflect::structs::Struct;
    let mut node = Node::new(Shape::Box);
    *node
        .field_mut("speed")
        .unwrap()
        .try_downcast_mut::<f32>()
        .unwrap() = 7.;
    assert_eq!(node.speed, 7.);
    assert!(node.field("id").is_none());
}
#[test]
fn full_switchyard_playthrough() {
    let p = gate_example("Gate");
    let mut r = Run::start(&p, 0);
    for _ in 0..250 {
        r.tick(&p, Vec3::X);
    }
    assert_eq!(r.events, 1);
    assert_eq!(r.score, 2);
    assert!(r.won);
    assert_eq!(r.scene.actors[2].pos.z, -3.9);
    assert_eq!(p.scenes[0].actors[2].pos.z, 0.);
}
#[test]
fn trigger_reentry_and_cleanup() {
    let mut p = gate_example("test");
    let s = &mut p.scenes[0];
    s.actors[1].links.clear();
    s.connect(1, 2, Effect::Toggle).unwrap();
    let mut r = Run::start(&p, 0);
    for _ in 0..2 {
        r.scene.actors[0].pos.x = -3.;
        for _ in 0..4 {
            r.tick(&p, Vec3::ZERO);
        }
        r.scene.actors[0].pos.x = -6.;
        r.tick(&p, Vec3::ZERO);
    }
    assert_eq!(r.events, 2);
    assert!(r.scene.actors[2].visible);
    p.scenes[0].remove(2);
    assert!(p.scenes[0].actors[1].links.is_empty());
}
#[test]
fn independent_instances() {
    let mut p = gate_example("Gate");
    let s = &mut p.scenes[0];
    s.reparent(2, Some(1)).unwrap();
    let a = s.duplicate_subtree(1).unwrap();
    assert_eq!(s.actors[a].links[0].target, s.actors[a + 1].id);
    s.connect(1, 3, Effect::Hide).unwrap();
    let packed = s.pack(1).unwrap();
    assert_eq!(packed.actors[0].links.len(), 1);
    let b = s.instantiate(&packed, Vec3::X).unwrap();
    assert_ne!(s.actors[b].id, s.actors[a].id);
    assert_eq!(s.actors[b].links[0].target, s.actors[b + 1].id);
    assert_eq!(s.world(b + 1), Vec3::new(1., 0.5, 0.));
    p.prefabs.push(packed);
    p.validate().unwrap();
}
#[test]
fn invalid_refs_and_keys() {
    let mut p = gate_example("Invalid");
    p.scenes[0].actors[2].keys[1].time = 0.;
    assert!(p.validate().is_err());
    let mut p = gate_example("Invalid");
    p.scenes[0].actors[1].links[0].target = uuid::Uuid::new_v4();
    assert!(p.validate().is_err());
    let mut p = gate_example("Invalid");
    p.scenes[0].actors[1].id = p.scenes[0].actors[0].id;
    assert!(p.validate().is_err());
}
#[test]
fn transform_keys() {
    let mut a = Node::new(Shape::Box);
    a.key(0.);
    a.pos.x = 3.;
    a.size.z = 5.;
    a.yaw = 90.;
    a.key(2.);
    a.key(2.);
    assert_eq!(a.keys.len(), 2);
    let k = a.sample(1.).unwrap();
    assert_eq!((k.pos.x, k.yaw, k.size.z), (1.5, 45., 3.));
    assert_eq!(a.sample(99.).unwrap().pos.x, 3.);
}
#[test]
fn imported_bridge_generated_in_godot_48() {
    let (s, m) = godot::parse(include_str!("../samples/Godot/Bridge.tscn")).unwrap();
    assert_eq!(m.len(), 1);
    assert_eq!(s.actors.len(), 4);
    assert_eq!(s.world(2), Vec3::new(1., 1.5, 1.));
    let a = &s.actors[2];
    assert_eq!(a.shape, Shape::Box);
    assert_eq!(a.parent, Some(1));
    assert!(a.size.abs_diff_eq(Vec3::new(2., 3., 1.), 0.001));
    assert!((a.yaw - 45.).abs() < 0.01);
    assert_eq!(a.tint, [64, 153, 204]);
    assert_eq!(a.roughness, 0.35);
    assert_eq!(s.actors[3].shape, Shape::Light);
}
#[test]
fn import_skips_scripts_and_handles_materials() {
    let (s, notes) = godot::parse(
        "[gd_scene format=3]\n[node name=\"Game\" type=\"Node3D\"]\nscript = ExtResource(\"1\")",
    )
    .unwrap();
    assert!(notes.iter().any(|s| s.contains("script")));
    assert_eq!(s.actors.len(), 1);
    assert!(
        godot::parse(
            "[gd_scene format=3]\n[node name=\"A\" type=\"Node3D\"]\nposition = Vector3(1,NaN,2)"
        )
        .is_err()
    );
    let (m, _) = godot::parse(
        "[gd_resource type=\"StandardMaterial3D\" format=3]\n[resource]\nmetallic = 0.4",
    )
    .unwrap();
    assert_eq!(m.actors[0].metallic, 0.4);
}
#[test]
fn layers_filter_trigger_and_collision() {
    let mut p = gate_example("Layers");
    p.scenes[0].actors[1].layer = 2;
    p.scenes[0].actors[0].mask = 1;
    let mut r = Run::start(&p, 0);
    for _ in 0..110 {
        r.tick(&p, Vec3::X)
    }
    assert_eq!(r.events, 0);
    assert!(r.scene.actors[0].pos.x < 0.);
    r.scene.actors[2].mask = 0;
    for _ in 0..30 {
        r.tick(&p, Vec3::X)
    }
    assert!(r.scene.actors[0].pos.x > 0.);
}
#[test]
fn diagnostics_find_missing_assets() {
    let mut p = gate_example("File check");
    let mut n = Node::new(Shape::Sprite);
    n.file = "absent.png".into();
    p.scenes[0].actors.push(n);
    assert!(
        p.diagnostics(std::path::Path::new("samples/FirstLight"))
            .iter()
            .any(|m| m.contains("absent.png"))
    );
}
#[test]
fn reset_retains_authored_state() {
    let mut p = gate_example("Reset");
    p.scenes[0].actors[1].role = Role::Reset;
    let mut r = Run::start(&p, 0);
    r.scene.actors[0].pos.x = -3.;
    r.tick(&p, Vec3::ZERO);
    assert_eq!(r.scene, p.scenes[0]);
    assert_eq!(r.events, 0);
}
