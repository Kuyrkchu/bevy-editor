# Changelog

## Unreleased

- Exercise real Windows F5, keyboard jump and landing, an Inspector scene rename saved with Ctrl+S, and its verification in a reopened editor on a fresh 2D project in CI. Then launch the relocated standalone export from an unrelated working directory and prove keyboard input, landing, and clean window close.

- Verify creation, saving a scripted edit, and replay in a relocated export for a fresh CLI-generated 2D platform project.

- Add a Linux virtual-window smoke check for F5, Esc, save/reopen, and a relocated standalone export, with real window captures from the CI runner.
- Before publishing a portable desktop archive, replay the exported Delay and Skyline games after moving them away from the editor and their original project paths.

## 0.11.3 desktop preview

- New launcher panorama, navigation rail, recent timestamps and project search shortcut.
- Switch between Bevy, Classic and Left dock presets. Search, pin and fold inspector components.
- Add Avian bodies and Hanabi emitters through the inspector, start paused, and inspect recent messages in Output.

## 0.11.2 desktop preview

- Publish Windows x64, Debian, Fedora, Arch Linux and NixOS packages alongside the portable Linux executable.
- Keep the tree and filesystem together on the left, the inspector on the right and the bottom strip collapsed by default in Scene.

- Start in a project list, star folders, search by title or path and choose an empty 2D or 3D scene.
- Open project settings with searchable categories and a separate draft. Keep recovery in the Project menu.
- Replace the overflow menu with a two-level tool strip. Preserve tool IDs and per-workspace layouts.
- Add fly, orbit, screen-space pan, axis alignment, reset and Bevy attribution icons.
- Add opt-in temporal anti-aliasing, an HDR scene buffer and exposure compensation for games. Reset history after camera cuts and resizes. Keep the saved choice when a scene requires fallback.

## 0.11.1 development preview

- Integrate Rust ECS authoring, the optional native game builder and F10 graphics defaults in one desktop app.
- Keep up to three contextual tools in the lower dock. More groups all 16 tools and preserves existing layout IDs.

## 0.10.1

- Add optional Hanabi GPU particle emitters, editable settings and presets, and simulation clock control.
- Add physics/particle UI capture tests and persistent settings tests.

## 0.10.0

- Add optional Avian 3D rigid bodies, primitive colliders, physical surface settings and a physics tool panel.
- Keep existing legacy movement and platformer logic separate; show live physics components in the ECS inspector.

## 0.9.0

- Introduce bounded visual event/action chains with validated Rhai generation and round-trip editing.
- Add optional GLB locomotion clips and blended idle/move transitions during play.
- Retain all Studio tools from 0.8.9 and existing project compatibility.

## 0.8.9

- Deliver initial 0.8.6 geometry, 0.8.7 materials, 0.8.8 ECS and 0.8.9 terrain tools in one update.
- Add Forma CSG recipe builder; primitive material presets and clipboard; live selected entity snapshot; bounded heightmap sculpting with stroke undo and static GLB export.
- Add tests and actual editor layout snapshots.

## 0.8.5

- Add movement-axis constraints on the existing XY/XZ editing planes and five configurable movement snapping increments, persisted per workspace.
- Preserve locked coordinates during snapping; add tests for constraints and older layout defaults.

## 0.8.4

- Refresh the editor branding, descriptions, documentation and repository links after the rename.
- Reveal imported assets on drag and drop; count scene/prefab references and select a GLB clip before adding a model.
- Preserve the internal `rill` crate/CLI and `.rill` settings for compatibility.

## 0.8.3

- Add direct asset import, selected texture dimensions and model animation metadata.
- Refresh cached asset details and ignore directories/symlinks in asset discovery.
- Publish current interface snapshots, including the node picker, on main after successful capture.

## 0.8.2

- Adopt Bevy Editor (Unofficial Rill edition) display name without changing the existing project format.
- Improve asset browsing with type filters, grid/list toggle, sort order and selected file metadata.

## 0.8.1

- Consolidate Rill and Rill Bevy development into one release candidate, retaining hierarchy duplication, Forma, GLB animation, localization and workspace layouts.
- Derive the displayed editor version from Cargo metadata.

## 0.8.0

- Rework the default editor layout to match the prototype's left Scene Tree/Properties stack and viewport/Asset Browser, with File/Edit/Build/Window/Help menus, interchangeable side pane types, split controls and saved divider dimensions.

- Add a searchable command palette with keyboard navigation, workspace shortcuts and common editor actions.

- Remember independent workspace pane settings across switches and editor restarts, including dock order and active tool. Add Ctrl+1–5 shortcuts, per-workspace and global resets, and layout round-trip tests.

- Adopt a Bevy Editor-inspired charcoal and blue theme, rounded panes, workspace tabs and an independent Powered by Bevy attribution.
- Switch between hierarchy and assets panes; hide or swap side docks without changing project contents.
- Preserve Forma generation, GLB animation and localization from 0.7; add layout snapshot tests.


## 0.7.0

- Add a persistent editor locale selector, English fallback, partial shared-term translations for all 44 Godot editor locale codes, and system font fallback.
- Refresh the README and add automated CPU-rendered editor snapshots.

- Add an optional Forma 0.4.6 command-line bridge and editor dock for generating GLB assets from Forma-Pipe.
- Read embedded GLB animation names and play a selected clip using Bevy animation graphs in editor and game.
- Add a reproducible Scout robot example and offline import workflow; blank projects remain the default.


## 0.6.0

- Add a searchable node catalog with per-project favorites, history, keyboard navigation and a compact layout.
- Share node icons across the tree and catalog. Use an original Rill mark and 65 icons from Godot 4.8.
- Move scene tabs and bottom tools between the side docks. Add select, move, rotate and scale modes plus F11 focus mode.

## 0.5.0

- Add opt-in XY platformer scenes with gravity, moving and one-way platforms, jump buffering, coyote time, checkpoints and camera tracking.
- Draw solid rectangles, preview free flight and inspect character velocity in the editor.
- Add the Skyline sample, combined movement and jump replay, and Rhai contact properties.

## 0.4.0

- Add scene tabs, a searchable child node picker, tree folding, resource browsing and editor icons from Godot 4.8.
- Attach Rhai programs to nodes, inspect state, replace programs while paused and test exported games with --simulate.
- Include the optional Delay project. Existing projects open with empty scripts.

## 0.3.0

- Add stable node identities, hierarchy templates, contact signals, collision layers and input rebinding.
- Add a transform timeline, PNG sprites, diagnostics and paused runtime inspection.
- Read a limited subset of Godot text scenes and materials without running scripts.
- Include Switchyard and the Godot Bridge regression fixture.

## 0.2.0

- Launch into project selection without creating a demo. Start blank, open an existing folder or choose from three optional templates.

- The editor can duplicate a selected node and its entire hierarchy with Ctrl+Shift+D. Descendants stay attached to their copied parents, and the copy shifts one unit along X. Ctrl+D still copies a single node.
