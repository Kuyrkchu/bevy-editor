# Physics and effects

## 0.10.0 — Avian physics

Create a 3D scene (not a flat or platformer scene). Add a large box as a floor and a separate box or sphere above it. In 3D Physics set the floor Static and the upper object Dynamic. Press F5. Avian owns dynamic render transforms while playing; stopping rebuilds the scene from authoring data. Friction, restitution and gravity scale are saved in project.json. Old projects default to disabled.

Only eligible root box/sphere/cylinder primitives participate. Dynamic nodes must be undecorated by legacy motion, scripts, outgoing signals or child nodes and use Decoration role. Unsupported configurations are ignored by the Avian bridge. Legacy player and trigger collision logic does not read Avian poses; do not use this as a character controller or accurate terrain collider. Avian bodies collide with other opt-in bodies, not all legacy geometry. Exact mesh colliders, joints, masses and collision-layer bridging are future work.

Dependency: Avian 0.8.0 for Bevy 0.20, MIT OR Apache-2.0. See https://github.com/avianphysics/avian.
