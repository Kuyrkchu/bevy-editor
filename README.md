# Bevy Editor 0.10.1 — Independent edition

> Development candidate: Rust Tools adds opt-in workspace diagnostics through an installed rust-analyzer and Cargo. See [Rust tooling](docs/RustTools.md).

![Bevy engine attribution](icons/Bevy.png) **Independent game creation tools powered by Bevy.** This community project was formerly named Rill Engine. It is not the official Bevy Editor or an endorsed Bevy Foundation product.

[![Editor CI](https://github.com/Kuyrkchu/bevy-editor/actions/workflows/build.yml/badge.svg)](https://github.com/Kuyrkchu/bevy-editor/actions/workflows/build.yml)
[![Scout asset](https://github.com/Kuyrkchu/bevy-editor/actions/workflows/scout.yml/badge.svg)](https://github.com/Kuyrkchu/bevy-editor/actions/workflows/scout.yml)

**Independent open-source game editor and runtime built with Rust, Bevy 0.20.1 and egui.** The editor combines Bevy-inspired workspaces with a searchable node catalog, an optional Forma 0.4.6 modeling bridge and GLB animation playback. Early alpha, not a Godot fork.

[Unified development roadmap](docs/DevelopmentRoadmap.md)

## Unified project

Rill Engine and the earlier Rill Bevy Engine development track share this repository, executable and project format. The scene hierarchy duplication changes from PR #1 are included in this branch, alongside the 0.7 Forma and GLB animation features, localization and the 0.8 Bevy-inspired editor. Bevy 0.20.1 remains the engine dependency; this is not a separate Bevy fork. See [architecture and integration](docs/Architecture.md).

## What's new in 0.10.1

- Hanabi 0.20 GPU particle emitters, three presets, editable rate, lifetime, color, size, speed, radius and acceleration.
- Particle settings are saved with nodes, with a bounded per-effect capacity and a 64-emitter runtime limit.
- Locked Windows/Linux CI passed before the main-branch merge. Interactive GPU validation remains outstanding.

## What's new in 0.10.0

- Opt-in Avian 0.8 rigid bodies for eligible root 3D primitives; static and dynamic bodies, friction, restitution and gravity scale.
- Existing platformer and legacy player physics remain separate. Simulation does not overwrite authoring data.
- See [physics and effects](docs/PhysicsEffects.md).

## What's new in 0.9.0

- Visual Logic: editable event → action chains compiled to deterministic Rhai, with validation and lossless reopening of unmodified generated scripts.
- Animation graph: configure Idle and Move GLB clips with automatic displacement-driven 150 ms transitions during play.
- Existing scripts, node animations and project files remain compatible. See [visual logic and animation](docs/Graphs.md).

## What's new in 0.8.9

Combined first implementations of the 0.8.6–0.8.9 roadmap:

- **Geometry:** parameterized Forma CSG recipes (difference, union, intersection) with editable operand dimensions and offsets.
- **Materials:** primitive PBR presets, texture selection and copy/apply between nodes.
- **ECS:** live read-only inspector for the selected entity's actual transform, visibility and supported component presence.
- **Terrain:** 33×33 editable heightmap, raise/lower/smooth/flatten brushes, stroke undo and native GLB export into the scene.

See [Studio tools](docs/StudioTools.md) for limitations and workflow. These are first-stage tools, not full mesh editing, arbitrary ECS authoring or terrain collision.

## What's new in 0.8.5

- Configurable movement snap increments (0.1, 0.25, 0.5, 1 or 2 units) and movement constraints on the active XY/XZ plane.
- Per-workspace settings are restored with the layout; old project files and layouts remain compatible.
- [Research and integration priorities](docs/EditorResearch.md): Jackdaw and N2 Bevy Editor.

## What's new in 0.8.4

- Consistent Bevy Editor branding, new repository URLs, package descriptions and build artifact labels.
- Drag and drop assets to import and reveal them directly in Asset Browser.
- See reference counts across scenes and prefabs, and choose a GLB animation clip before adding a model.
- Existing project files, CLI and settings remain compatible.

## What's new in 0.8.3

- Import supported files directly from Asset Browser, without overwriting existing assets.
- Inspect selected PNG dimensions and GLB animation clip names; refresh invalidates cached metadata.
- Exclude folders and symbolic links from the project asset list.
- Capture current node picker and asset browser screenshots and publish the successful snapshots on main.

## What's new in 0.8.2

- Bevy Editor branding with explicit unofficial Rill edition attribution; existing project format and executable remain compatible.
- Asset Browser type filters (GLB, PNG, OGG), list/grid views, alphabetical sorting and selected asset size.
- Unified development continues in this repository.

## What's new in 0.8.1

- Consolidate the editor and runtime development tracks into one candidate for `main`.
- Use the Cargo package version for editor and launcher version labels.

## What's new in 0.8

Inspired by the [Bevy Editor design](https://rinoxide.substack.com/p/bevys-fifth-birthday-the-editor) and [editor prototypes](https://github.com/bevyengine/bevy_editor_prototypes): blue accent, rounded charcoal panes, workspace tabs for Scene, Modeling (Forma), Animation, Scripting and Debug, interchangeable side panels, and separate hierarchy/assets tabs. See [design notes](docs/BevyStyle.md).

The default scene layout follows the prototype: Scene Tree and Properties stacked on the left, 3D viewport above Asset Browser on the right. Each side pane has a type selector, split/close/swap controls and a draggable divider. Each workspace remembers pane types, placement, sizes and active bottom tool. Layout preferences are saved per project in `.rill/layout.json`; use Ctrl+1 through Ctrl+5 to switch workspaces and Panels to reset a layout. Open the searchable command palette with Ctrl+Shift+P to find editor actions, workspace shortcuts and view controls.

### Features retained from 0.7

| Feature | Status |
| --- | --- |
| Forma dock | Generate GLB geometry from Forma-Pipe, import it and add it to a scene |
| Animated GLB | Select an embedded animation clip and loop it in the editor or game |
| Rill Scout | Reproducible robot asset with 16 joints and Idle, Walk, Run, Jump, Wave |
| International UI | 45 selectable locale codes (44 Godot catalogs plus English); Russian/English base with partial shared-term translations and English fallback |
| Project manager | Empty projects by default; optional example templates |

[Forma guide](docs/Forma.md) · [Editor interface](docs/Interface.md) · [Languages and fonts](docs/Localization.md) · [Changelog](CHANGELOG.md)

## Screenshots

The following screenshots are generated by the actual egui editor layout tests (CPU-rendered; not GPU viewport captures).

<!-- RILL_SCREENSHOTS_BEGIN -->
![BevyScene editor](docs/screenshots/BevyScene.png)

![BevyForma editor](docs/screenshots/BevyForma.png)

![BevyAnimation editor](docs/screenshots/BevyAnimation.png)

![BevyScript editor](docs/screenshots/BevyScript.png)

![BevyCommands editor](docs/screenshots/BevyCommands.png)

![BevySplit editor](docs/screenshots/BevySplit.png)

![BevyAssets editor](docs/screenshots/BevyAssets.png)

![Nodes editor](docs/screenshots/Nodes.png)

![Materials editor](docs/screenshots/Materials.png)

![ECS editor](docs/screenshots/ECS.png)

![Terrain editor](docs/screenshots/Terrain.png)

![LogicGraph editor](docs/screenshots/LogicGraph.png)

![Physics editor](docs/screenshots/Physics.png)

![Particles editor](docs/screenshots/Particles.png)
<!-- RILL_SCREENSHOTS_END -->

Historical 0.6 screenshots: [Node catalog](docs/Nodes.png) · [Platformer](docs/Skyline.png). These are not the current interface.

## First project

1. Launch Bevy Editor. Select your language using the locale selector in the project manager or in the editor toolbar.
2. Choose Create, enter a project name and directory, then Create Project. The initial scene is empty. Templates are optional.
3. Press Ctrl+A to create a node. Use 2D Plan or 3D views, the Scene tree and Inspector. Press F5 to test the scene.
4. Save with Ctrl+S. Use Project → Export Game to package the executable, project and referenced assets.

[Platformer tutorial](docs/Platformer.md) · [Rhai scripting](docs/Scripting.md) · [Timeline, signals and Godot import](docs/Studio.md)

## Forma and characters

Install the [Forma 0.4.6 CLI](https://github.com/wrong-nebula/sculta/releases/tag/v0.4.6) separately, then enter its executable path in the Forma dock. Rill passes a trusted local Forma-Pipe script to the CLI, validates the GLB header and imports a new asset. Games do not require Forma to run.

```sh
cargo run --locked -- --forma Projects/MyGame model.forma new-model.glb /path/to/forma
python -m pip install numpy scipy
python tools/make-scout.py --forma /path/to/forma --out Scout_animated.glb
```

The [Scout asset workflow](https://github.com/Kuyrkchu/bevy-editor/actions/workflows/scout.yml) builds and validates the example GLB. Import it into a project and select an animation in the model inspector. Idle/Move transitions are available; arbitrary animation state machines are not implemented yet.

## Build and CLI

Use Rust stable, Cargo and a C/C++ toolchain. Linux dependencies are listed in [build.yml](.github/workflows/build.yml); a working graphics session and Vulkan driver are required for the desktop editor. Windows uses MSVC.

```sh
cargo test --locked --all-targets
cargo run --locked
cargo run --locked -- --new Projects/Empty
cargo run --locked -- --edit Projects/Empty
cargo run --locked -- --check Projects/Empty
cargo run --locked -- --export Projects/Empty out
./tools/pack-linux.sh
```

## Current scope

Bevy Editor supports scene hierarchies, 2D/3D layout, transform tools, a searchable node catalog, optional XY platformer physics, XZ top-down movement, prefabs, input rebinding, collision signals, transform timeline, Rhai scripting, autonomous GLB models, PNG sprites, OGG music and project export. It does not yet aim for feature parity with mature general-purpose engines.

The palette is inspired by the Bevy Editor prototype. The Bevy logo is used unmodified solely for engine attribution under the [Bevy logo policy](https://bevy.org/foundation/logo-policy/). The 65 editor icons and shared-term translations are derived from [Godot 4.8](https://github.com/godotengine/godot/tree/6b1d9928daae3867beddb1110a99468b4b09cf34), under its [MIT notice](docs/Godot-LICENSE.txt). The historical Rill logo is original and retained for archival compatibility. Forma is an external GPL-3.0 program; its binary is not bundled.
