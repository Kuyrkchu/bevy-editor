# Unified development roadmap — Bevy Editor (formerly Rill Engine)

Integrated source: 0.11.1. Rust tooling through 0.11.0 is included. The 0.11.1 provider and render-scale selectors currently resolve to Native at 100%. This roadmap combines the original editor/engine plan, the 0.8.6–0.10.1 implementation milestones and the newer native Rust and graphics plans. Future versions are proposed milestones, not dates or release promises. Main-branch code is not necessarily a published binary release.

## Main-branch milestones and remaining scope

| Version | Implemented foundation | Remaining work |
| --- | --- | --- |
| 0.3–0.7 | Scene hierarchy, UUIDs, prefabs, timeline, signals, collision layers, Rhai scripting/debug, 2D platformer, project export, Forma and GLB animation | Nested prefab overrides, full animation tools, broader export testing |
| 0.8–0.8.5 | Bevy-inspired workspaces, panels, resource browser, localization, empty project launcher, transform snapping | Evaluate Feathers UI integration; full 3-axis gizmos, docking polish, localization coverage |
| 0.8.6–0.8.9 | Forma CSG, PBR presets, read-only ECS inspector, heightmap brushes and GLB export | Editable mesh faces, material slots, arbitrary ECS authoring, persistent terrain and terrain collision |
| 0.9.0 | Event/action visual logic and Idle/Move GLB animation transitions | Freeform typed graphs, skeleton/pose editing, arbitrary animation state machines |
| 0.10.0 | Opt-in Avian rigid bodies and primitive colliders | Joints, mesh colliders, character controllers, legacy collision integration |
| 0.10.1 | Hanabi GPU particle configuration and presets | Real GPU validation, custom effects, particle collision |

See [editor research](EditorResearch.md), [studio tools](StudioTools.md), [graphs](Graphs.md), [physics and effects](PhysicsEffects.md), and the [changelog](../CHANGELOG.md). Existing functionality remains supported through later milestones.

## Rust tooling
- 0.10.2: Rust Tools workspace checks, analyzer diagnostics and rustfmt, trusted-workspace confirmation, Windows/Linux CI.
- 0.10.3: persistent rust-analyzer JSON-RPC/LSP session, initialize/shutdown, bounded messages, cancellation and diagnostics.
- 0.10.4: completion, hover, go-to-definition, workspace symbols and precise UTF-16 position mapping.
- 0.10.5: Rust file editor, tabs, explicit save, formatting and project tree.
- 0.10.6: ECS component/system authoring and safe code generation.
- 0.11.0: native Rust game workspace and exported executable build workflow; keep Rhai compatibility.

## Graphics and upscaling
These are game-runtime features, not editor-only effects. No vendor SDK is integrated or bundled by this roadmap.

| Milestone | Target |
| --- | --- |
| 0.11.1 | Shared graphics settings: native resolution, render scale, anti-aliasing, provider detection, per-game defaults and player settings persistence. |
| 0.11.2 | [Experimental camera settings](GraphicsSettings.md), GPU validation pending. Render pipeline prerequisites: jitter, depth, motion vectors (camera and moving objects), HDR color/exposure, reset history on camera cuts/resize, native-resolution UI. |
| 0.12.0 | Optional NVIDIA DLSS Super Resolution using Bevy's existing DLSS support and dlss_wgpu where compatible with Bevy 0.20.1. |
| 0.12.1 | AMD FSR temporal upscaling: evaluate compatible bevy_framegen integration and official FidelityFX/FSR SDK, choose supported Vulkan/DX12 path. |
| 0.12.2 | Intel XeSS Super Resolution: evaluate official XeSS SDK/backend interoperability and supported adapter paths. |
| 0.12.3 | In-game settings integration, quality presets, capability-aware automatic selection, native fallback, comparison scene and per-GPU benchmarks. |
| 0.13.0 | Optional frame generation (DLSS/FSR/XeSS where supported), latency measurements and UI/swapchain integration; separate from super resolution. |

### Architecture and acceptance gates
- Expose a common game-side settings interface: Off/Auto/DLSS/FSR/XeSS, Native AA or quality modes only where supported, sharpening and optional frame generation. Persist desired settings separately from actual active provider. Show unavailable reasons; never silently label native scaling as DLSS, FSR or XeSS.
- Use only one temporal upscaler at a time; don't stack with incompatible TAA. Switch/reset history safely. Preserve UI resolution, HDR/tone mapping order, transparent effects, particles, and 2D project compatibility.
- Prefer Bevy's native render integration before adding an unsafe graphics interop layer. Verify exact Bevy/wgpu/SDK versions, native resource ownership, synchronization, extension/feature requirements, build flags and redistribution rights. Vendor-specific dependencies must be optional.
- Export per-game defaults and supported redistributable runtime libraries, without requiring the editor or SDK installation on player machines. Unsupported GPU, OS, driver, backend, missing SDK or failed initialization must fall back to native resolution; no crash or misleading menu.
- Start with a moving 3D test scene. Compare Native vs each provider for GPU frame time, real vs generated FPS, memory, latency, motion artifacts, resize/camera cuts, particles, UI and toggling. Test Windows and Linux only on backends actually supported by each SDK. CPU CI tests configuration and fallback; real GPU validation is mandatory before claiming support.
- Frame generation is a separate milestone: validate swapchain/present integration, UI composition, latency and pacing; do not promise it on unsupported cards.

### Technical references
- Bevy DLSS: https://bevy.org/news/bevy-0-17/ and https://github.com/bevyengine/dlss_wgpu
- Community integration to evaluate (not adopted yet): https://docs.rs/bevy_framegen/latest/bevy_framegen/
- NVIDIA SDK: https://developer.nvidia.com/rtx/streamline
- AMD SDK: https://gpuopen.com/manuals/fsr_sdk/getting-started/
- Intel SDK: https://www.intel.com/content/www/us/en/developer/articles/guide/xe-super-sampling-developer-guide.html


## Broader engine and editor development

The original roadmap's lighting, advanced physics, animation and visual programming goals are retained below. New version allocations resolve overlap with the Rust and upscaling milestones; some independent tasks can be developed in parallel.

| Milestone | Target |
| --- | --- |
| 0.11.3 | Launcher, inspector and dock presets. |
| Lighting follow-up | Lighting and shadows: directional/point/spot controls, shadow quality, light probes and scene lighting tools. |
| 0.11.4 | Global illumination and reflections: evaluate Bevy-compatible GI, probes, ambient occlusion and reflection solutions; benchmark and document hardware limits. |
| 0.11.5 | Fog, volumetrics where supported, HDR exposure, bloom, tone mapping and configurable post-processing stack. |
| 0.11.6 | Material/shader workflow: shader editing, parameter inspector, shader diagnostics, per-face material slots and texture management. |
| 0.12.4 | Advanced geometry and terrain: editable brushes/faces, persistent terrain drafts, collision, full 3-axis transform gizmos. |
| 0.12.5 | Animation studio: skeleton/bone inspection, pose graphs, blend trees, arbitrary state machines, transitions and animation events. |
| 0.12.6 | Advanced Avian physics: joints, collision layers, mesh and terrain colliders, queries, character control. Evaluate Rapier as an alternative only if needed; avoid two conflicting physics owners. |
| 0.12.7 | Ragdolls, vehicle physics and expanded particle authoring; real simulation and GPU tests. |
| 0.13.1 | Full visual scripting: typed ports, variables, functions, events, reusable graphs, ECS systems and schedules. |
| 0.13.2 | Live debugging: breakpoints where supported, variable inspection, profiling, runtime entity/component inspection, hot reload with explicit limits. |
| 0.13.3 | Editor polish: evaluate Feathers with current Bevy, dockable UI, nested prefabs and overrides, resource workflows, localization and accessibility. |
| 0.14.0 | Networking research and first integration: evaluate Replicon/Renet, scene replication, authority, connection and synchronization tests. |
| 0.14.1 | Packaging, asset pipeline, compatibility/migration and optimization across supported targets. |

## Release policy

- Preserve empty projects by default; templates remain opt-in. Maintain existing project formats and Rhai compatibility or provide explicit migrations.
- Each code milestone needs reviewable commits, locked builds and tests for supported desktop platforms, documentation and appropriate interactive smoke tests.
- Rendering and physics claims require real runtime tests; GPU-dependent claims require supported hardware. Do not equate CPU UI snapshots with GPU validation.
- Keep optional SDKs and dependencies feature-gated. Maintain license and attribution notices for third-party code and assets.
- Prioritize verified incremental merges to main over cosmetic version changes. Track published binaries separately.
