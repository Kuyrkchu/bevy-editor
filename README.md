# Bevy Editor — 0.11.3 development preview

[Project website](https://kuyrkchu.github.io/bevy-editor/) · [GitHub Releases](https://github.com/Kuyrkchu/bevy-editor/releases)

![Bevy engine attribution](icons/Bevy.png)

**Independent open-source game editor and runtime built with Rust, Bevy 0.20.1 and egui.** Create 2D and 3D games, author scenes, model assets, script gameplay and export standalone games from one project.

[![Editor CI](https://github.com/Kuyrkchu/bevy-editor/actions/workflows/build.yml/badge.svg?branch=main)](https://github.com/Kuyrkchu/bevy-editor/actions/workflows/build.yml)
[![Scout asset](https://github.com/Kuyrkchu/bevy-editor/actions/workflows/scout.yml/badge.svg)](https://github.com/Kuyrkchu/bevy-editor/actions/workflows/scout.yml)

[Getting started](#getting-started) · [Screenshots](#screenshots) · [Roadmap](docs/DevelopmentRoadmap.md) · [Changelog](CHANGELOG.md)

> **Development status** — This source preview includes ECS source authoring, optional native Rust games and opt-in temporal anti-aliasing via F10. Desktop graphics validation is still required. This is early-alpha software.

![Scene viewport and orientation widget](docs/screenshots/Navigation.png)

[Download 0.11.3 for Windows, Fedora, Debian, Arch or NixOS](https://github.com/Kuyrkchu/bevy-editor/releases/tag/v0.11.3) · [Installation](docs/releases/v0.11.3.md)

### Desktop UI preview

![Launcher with sample projects](docs/screenshots/ProjectList.png)

The Bevy layout stacks the scene tree and component inspector on the right. Choose Classic for a left tree and a right inspector, or Left dock to stack both on the left. Existing layouts are preserved. In older projects, choose Layout → Bevy to try the new preset. Search component names, pin sections and add a supported rigid body or emitter from the inspector.

[Projects](docs/screenshots/ProjectList.png) · [New project](docs/screenshots/NewProject.png) · [Project settings](docs/screenshots/ProjectSettings.png)

The launcher opens the project list with persistent favorites, recent folders and search. Select an empty 2D or 3D scene, or explicitly choose a template. **Project → Project manager** opens the same launcher in a new window. **Project → Project settings** includes a searchable list of categories for the title, start scene, scene settings, display and keyboard bindings. F10 goes directly to display settings. Save writes the current project, including pending edits. Cancel discards the dialog draft.

The lower panel exposes Assets, Output, Diagnostics and Animation. Click + to choose from all 17 tools inside the dock. Click the active tab to collapse the panel. Output includes recent editor status messages and the last Rust tool output.

| 3D viewport | Control |
| --- | --- |
| Orbit around the target | Middle drag or Alt + left drag |
| Pan in view space | Shift + middle drag |
| Fly | Hold right mouse, look around and use WASD, Q down, E up, Shift for speed |
| Leave fly mode | Release right mouse, Escape or switch away from the window |
| Zoom | Wheel |
| Focus selection / reset view | F / Home |
| Align to an axis | Click X, Y or Z in the upper right, click again to reverse, drag to orbit |

## What is Bevy Editor?

Formerly Rill Engine, Bevy Editor is an independent community project inspired by Bevy editor prototypes and familiar game-development workflows. It uses upstream Bevy rather than maintaining a separate engine fork. New projects start empty; example templates are optional.

| Workspace | Main-branch tools |
| --- | --- |
| Scene | Scene hierarchy, inspector, searchable node catalog, transforms, prefabs, 2D plan and 3D viewport |
| Modeling | Forma bridge, parametric CSG, PBR materials, heightmap terrain, GLB export |
| Animation | Timeline, embedded GLB clips, Idle/Move transitions |
| Scripting | Rhai, event/action graphs, Rust workspace checks, LSP queries and Rust source tabs |
| Debug | Runtime diagnostics, live read-only ECS inspector, signals and simulation controls |
| Physics & effects | Opt-in Avian rigid bodies and Hanabi GPU particle presets |

## What's new since 0.10.1

| Milestone | Feature | Status |
| --- | --- | --- |
| 0.10.2 | rust-analyzer diagnostics, Cargo check, rustfmt check | [Merged #16](https://github.com/Kuyrkchu/bevy-editor/pull/16) |
| 0.10.3 | Persistent LSP connection and document diagnostics | [Merged #17](https://github.com/Kuyrkchu/bevy-editor/pull/17) |
| 0.10.4 | Completion, hover/type information, definitions and workspace symbols | [Merged #18](https://github.com/Kuyrkchu/bevy-editor/pull/18) |
| 0.10.5 | Rust file browser, source tabs, basic syntax coloring and explicit save | [Merged #19](https://github.com/Kuyrkchu/bevy-editor/pull/19) |
| 0.10.6 | ECS component/system source generator and reflection registration | [Source #20](https://github.com/Kuyrkchu/bevy-editor/pull/20) |
| 0.11.0 | Native Cargo game workspace, custom Bevy plugins, build/run/export | [Source #21](https://github.com/Kuyrkchu/bevy-editor/pull/21) |
| 0.11.1 | Game graphics defaults, player preferences and display controls | [Source #22](https://github.com/Kuyrkchu/bevy-editor/pull/22) |

Rust completion and definition queries currently display read-only results; they do not automatically insert code or navigate the editor. LSP uses saved source snapshots; reconnect after edits. Real analyzer and GPU integration still require interactive validation.

### 0.11.1 — Graphics settings

The F10 menu lets developers save game defaults and players manage separate display preferences.

- Window size, windowed/borderless mode, automatic VSync and MSAA Off/2x/4x.
- Game defaults in graphics.json, included in exported games.
- Player settings in a writable per-user configuration directory.
- Requested vs. active rendering mode, with an explicit native-resolution fallback.

| Rendering mode | Current candidate |
| --- | --- |
| Native | Active at 100% render scale |
| Auto | Falls back to Native |
| NVIDIA DLSS | Requested setting only; SDK not integrated |
| AMD FSR | Requested setting only; SDK not integrated |
| Intel XeSS | Requested setting only; SDK not integrated |
| Internal render scaling / Frame Generation | Planned, not implemented |

[Graphics settings guide](docs/GraphicsSettings.md) · [Menu preview](docs/screenshots/GraphicsSettings.png)

## Screenshots

These are existing images generated by the actual egui layout tests and published in the repository. They show the established editor interface, not new 0.11.1 GPU captures or fabricated concept art. CPU-rendered layout snapshots do not demonstrate real-time 3D rendering performance.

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

## Getting started

### Build from source

Install Rust stable, Cargo and a C/C++ toolchain (MSVC on Windows). Linux system dependencies are listed in [build.yml](.github/workflows/build.yml). A working desktop graphics session and compatible GPU driver are required.

```sh
git clone https://github.com/Kuyrkchu/bevy-editor.git
cd bevy-editor
cargo test --locked --all-targets
cargo run --locked
```

### Create your first game

1. Open the project manager, select your language and create an empty project.
2. Use Ctrl+A to create a node. Build a scene using the hierarchy, viewport and inspector.
3. Press F5 to test gameplay and Ctrl+S to save.
4. Use Project → Export Game to package the executable, project and referenced assets.

Use Ctrl+1 through Ctrl+5 to switch workspaces and Ctrl+Shift+P to open the command palette. Layouts are saved per project.

### Rust tools

```sh
rustup component add rust-analyzer rust-src rustfmt
```

Open Scripting → Rust Tools. Select a trusted Cargo workspace; use checks, connect the language server or open the Rust source editor. Cargo and rust-analyzer can execute project build scripts; never trust an unknown workspace.

For the native Rust candidate, see [Native Runtime](https://github.com/Kuyrkchu/bevy-editor/blob/feature/native-runtime-0110/docs/NativeRuntime.md). The existing Rhai workflow remains supported.

### Command line

```sh
cargo run --locked -- --new Projects/Empty
cargo run --locked -- --edit Projects/Empty
cargo run --locked -- --check Projects/Empty
cargo run --locked -- --export Projects/Empty out
./tools/pack-linux.sh
```

## Technology

| Subsystem | Technology |
| --- | --- |
| Engine / rendering | Rust + Bevy 0.20.1 |
| Editor UI | bevy_egui 0.43.1 |
| 3D physics | Avian 0.8 |
| GPU particles | Hanabi 0.20 |
| Scripting | Rhai; optional native Rust under development |
| Geometry / assets | External Forma 0.4.6 CLI, GLB, PNG, OGG |
| Rust tooling | rust-analyzer, Cargo, LSP / JSON-RPC |

Install the [Forma 0.4.6 CLI](https://github.com/wrong-nebula/sculta/releases/tag/v0.4.6) separately to generate geometry. Games do not require Forma to run. The [Scout asset workflow](https://github.com/Kuyrkchu/bevy-editor/actions/workflows/scout.yml) builds and validates the example animated robot asset.

## Roadmap

| Target | Focus |
| --- | --- |
| 0.11.2–0.11.6 | Rendering prerequisites, lighting, GI, post-processing, materials and shaders |
| 0.12.0–0.12.3 | DLSS, FSR, XeSS and shared quality settings |
| 0.12.4–0.12.7 | Geometry, terrain, animation and advanced physics |
| 0.13 | Frame generation, visual scripting, debugging and editor polish |
| 0.14 | Networking, optimization and packaging |

See the [full unified roadmap](docs/DevelopmentRoadmap.md). These are proposed milestones, not promises of supported hardware or release dates.

## Documentation

[Architecture](docs/Architecture.md) · [Interface](docs/Interface.md) · [Rust Tools](docs/RustTools.md) · [Rhai](docs/Scripting.md) · [Studio Tools](docs/StudioTools.md) · [Visual Logic & Animation](docs/Graphs.md) · [Physics & Effects](docs/PhysicsEffects.md) · [Forma](docs/Forma.md) · [Platformer](docs/Platformer.md) · [Localization](docs/Localization.md) · [Editor Research](docs/EditorResearch.md) · [Changelog](CHANGELOG.md)

## License and attribution

This community project was formerly named Rill Engine. It is not the official Bevy Editor, an endorsed Bevy Foundation product, or a Godot fork. The Bevy logo is used unmodified solely for engine attribution under the [Bevy logo policy](https://bevy.org/foundation/logo-policy/). The 65 editor icons and shared-term translations are derived from [Godot 4.8](https://github.com/godotengine/godot/tree/6b1d9928daae3867beddb1110a99468b4b09cf34), under its [MIT notice](docs/Godot-LICENSE.txt). The historical Rill logo is original and retained for archival compatibility. Forma is an external GPL-3.0 program; its binary is not bundled.
