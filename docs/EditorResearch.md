# Editor research: Jackdaw and N2 Bevy Editor

Reviewed 2026-12-13.

- [Jackdaw source](https://github.com/jbuehler23/jackdaw): MIT or Apache-2.0. Its README describes editable brushes, CSG, per-face materials, terrain, BSN scenes, constrained transforms and extensibility. It separates editor and runtime. These are valuable reference areas; its runtime, project format and dependencies are not automatically compatible with this editor. No Jackdaw source was copied in the 0.8.5 patch.
- [N2 Bevy Editor store listing](https://store.steampowered.com/app/5385770/): advertises visual ECS components, systems and schedules, nested prefabs, pose graphs, Avian physics, Hanabi particles and Replicon/Renet networking. The listing is a design reference, not a source-code license. No N2 code or assets are included.

## Selected priorities

| Priority | Feature | Approach |
| --- | --- | --- |
| Now | Axis constraints and adjustable movement snapping | Independent implementation in 0.8.5; XY in side-view plan, XZ in top-down/3D plane. No vertical 3D gizmo yet. |
| Next | Brush/face editing and material slots | Evaluate Jackdaw geometry and license notices, and integrate with Forma without replacing existing projects. |
| Next | ECS component inspector and schema registration | Design a portable bridge to Bevy reflection; distinguish authoring data from live runtime data. |
| Later | Pose graphs and typed visual systems | Design native graphs, validation and deterministic execution; not implemented. |
| Later | Physics, terrain, particles and networking | Evaluate compatible versions of Avian, Hanabi, streaming and replication independently. |

Current movement step does not alter rotation snapping or the platform drawing brush. Grid lines remain at the existing spacing. The axis control is planar, not a full three-axis transform gizmo.
