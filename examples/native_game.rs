//! Smoke example: custom native Rust components in an existing Rill scene.
use bevy::prelude::*;
use rill::native::SceneNode;

#[derive(Component, Default)]
struct NativeCounter(u32);

struct GamePlugin;

impl Plugin for GamePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (attach_counter, tick_counter).chain());
    }
}

fn attach_counter(mut commands: Commands, nodes: Query<Entity, Added<SceneNode>>) {
    for entity in &nodes {
        commands.entity(entity).insert(NativeCounter::default());
    }
}

fn tick_counter(mut counters: Query<&mut NativeCounter>) {
    for mut counter in &mut counters {
        counter.0 = counter.0.saturating_add(1);
    }
}

fn main() -> std::result::Result<(), String> {
    rill::native::run(GamePlugin)
}
