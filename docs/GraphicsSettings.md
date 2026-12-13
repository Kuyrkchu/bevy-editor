# Game graphics settings — 0.11.2

Press F10 in the editor to configure game defaults. In a standalone game press F10 or click Graphics to open the player menu. The editor itself does not change window mode or resolution when saving defaults.

## Implemented code paths

- Windowed size (logical pixels), borderless fullscreen on the current monitor, VSync via Bevy automatic present modes, and Off/MSAA 2x/MSAA 4x on the 3D camera.
- Explicit apply/save and reset draft. Defaults are stored in the optional project graphics.json, exported with the game, and loaded by old projects with safe defaults when the file is absent.
- Player preferences are separate from authored settings, under LOCALAPPDATA on Windows, XDG_CONFIG_HOME or HOME/.config on Linux, and HOME/Library/Application Support on macOS, in bevy-editor/games. The installation path determines the settings key. Moving the game creates a different preference key.
- Settings sizes and values are bounded. Invalid JSON falls back to safe defaults; file writes use a temporary sibling file.
- Requested provider and render scale are separate from active rendering. The provider selection includes Native, Auto, NVIDIA DLSS, AMD FSR and Intel XeSS as future choices. Actual provider is always Native at 100%; the current candidate does not change the internal render resolution, detect vendor hardware, load SDKs, or generate frames. Do not market these selectors as working vendor support.

## Acceptance checks

Unit tests cover legacy defaults, normalization, native fallback, file round trips and export. Windows/Linux CI must pass before merge. Real GPU tests must confirm resize, fullscreen switching, VSync, MSAA compatibility with particles and transparency, persistence after restart, and fallback. The game menu is an overlay, not a pause screen; gameplay input is not fully suspended. No exclusive fullscreen, HDR output, quality presets or live vendor switching yet.

The native game and editor share the same App builder, including the F10 menu and graphics settings resource.

References: https://docs.rs/bevy/latest/bevy/window/enum.WindowMode.html and https://docs.rs/bevy/latest/bevy/render/view/enum.Msaa.html.

## 0.11.2 experimental camera settings

F10 → TAA · 3D enables Bevy temporal anti-aliasing on the standalone game camera. Bevy provides jitter, a depth prepass, motion vectors and mip bias. TAA uses an HDR scene buffer with MSAA off. The HDR option also enables this buffer independently. Exposure compensation ranges from −4 to +4 EV. Neither setting enables HDR monitor output. The UI remains at native resolution.

Orthographic, flat and platform scenes and scenes containing sprites or particles fall back to Off. The saved request is retained. Camera cuts, scene changes, time rewinds, resizes and exposure changes invalidate history. ECS tests verify component transitions and resets without a display. Check motion, ghosting, transparent materials and UI sharpness on a GPU before release.
