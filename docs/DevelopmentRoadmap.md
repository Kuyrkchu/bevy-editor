# Development roadmap — Bevy Editor

Current stable main source: 0.10.1. Version numbers below are proposed milestones, not release dates or claims of implemented features.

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
| 0.11.2 | Render pipeline prerequisites: jitter, depth, motion vectors (camera and moving objects), HDR color/exposure, reset history on camera cuts/resize, native-resolution UI. |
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
