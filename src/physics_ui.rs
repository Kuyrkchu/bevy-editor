use super::*;
use avian3d::prelude::{Friction, GravityScale, Physics, PhysicsTime, Restitution, RigidBody};
use rill::physics_config::{self, Body};

pub fn attach(entity: &mut EntityCommands, node: &Actor) {
    let body = match node.physics.body {
        Body::Disabled => return,
        Body::Static => RigidBody::Static,
        Body::Dynamic => RigidBody::Dynamic,
    };
    if let Some(collider) = physics_config::collider(node) {
        entity.insert((
            body,
            collider,
            Friction::new(node.physics.friction),
            Restitution::new(node.physics.restitution),
            GravityScale(node.physics.gravity_scale),
        ));
    }
}

pub fn clock(ed: Res<Editor>, mut clock: ResMut<Time<Physics>>) {
    if ed.run.as_ref().is_some_and(|run| !run.paused && !run.won) {
        clock.unpause();
    } else {
        clock.pause();
    }
}

pub fn draw(u: &mut e::Ui, ed: &mut Editor) {
    let Some(i) = ed.sel else {
        u.label(tr("Выберите узел в дереве сцены"));
        return;
    };
    let scene = &mut ed.p.scenes[ed.index];
    let static_ok = physics_config::supported(scene, i, Body::Static);
    let dynamic_ok = physics_config::supported(scene, i, Body::Dynamic);
    let Some(node) = scene.actors.get_mut(i) else {
        return;
    };
    u.strong(format!("Avian 3D · {}", node.name));
    u.horizontal_wrapped(|u| {
        u.selectable_value(&mut node.physics.body, Body::Disabled, tr("Отключено"));
        u.add_enabled_ui(static_ok, |u| {
            u.selectable_value(&mut node.physics.body, Body::Static, "Static");
        });
        u.add_enabled_ui(dynamic_ok, |u| {
            u.selectable_value(&mut node.physics.body, Body::Dynamic, "Dynamic");
        });
    });
    u.add(e::Slider::new(&mut node.physics.friction, 0.0..=1.0).text(tr("Трение")));
    u.add(e::Slider::new(&mut node.physics.restitution, 0.0..=1.0).text(tr("Упругость")));
    u.add(
        e::Slider::new(&mut node.physics.gravity_scale, 0.0..=4.0).text(tr("Масштаб гравитации")),
    );
    if !static_ok || (node.physics.body == Body::Dynamic && !dynamic_ok) {
        u.weak(tr("Физика доступна для подходящих корневых 3D-примитивов."));
    }
    u.weak(tr("F5: симуляция. Остановка возвращает исходную сцену."));
}
