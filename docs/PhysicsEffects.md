# Physics and effects

## 0.10.0 — Avian physics

Create a 3D scene (not a flat or platformer scene). Add a large box as a floor and a separate box or sphere above it. In 3D Physics set the floor Static and the upper object Dynamic. Press F5. Avian owns dynamic render transforms while playing; stopping rebuilds the scene from authoring data. Friction, restitution and gravity scale are saved in project.json. Old projects default to disabled.

Only eligible root box/sphere/cylinder primitives participate. Dynamic nodes must be undecorated by legacy motion, scripts, outgoing signals or child nodes and use Decoration role. Unsupported configurations are ignored by the Avian bridge. Legacy player and trigger collision logic does not read Avian poses; do not use this as a character controller or accurate terrain collider. Avian bodies collide with other opt-in bodies, not all legacy geometry. Exact mesh colliders, joints, masses and collision-layer bridging are future work.

Dependency: Avian 0.8.0 for Bevy 0.20, MIT OR Apache-2.0. See https://github.com/avianphysics/avian.

## 0.10.1 — Hanabi particles

Select a node (a Group can be used as an emitter-only node) and open Particles. Enable the emitter and choose Glow, Smoke or Sparks. Adjust rate, lifetime, color, velocity, radius, size and acceleration. F5 runs GPU particles; stopping removes the runtime entities. The particle clock follows the play/pause state. Settings persist in project.json. Up to 64 valid emitters per scene; each reserves at most 4096 particles. Presets are simple colored particles, not volumetric smoke or physically simulated sparks. No particle collision, custom shader graph, textures or GPU validation in CPU layout tests yet.

Dependency: Hanabi 0.20.0 for Bevy 0.20. See https://github.com/djeedai/bevy_hanabi.
