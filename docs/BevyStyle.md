# Bevy Editor · Bevy-inspired interface

The design is based on [Rin Oxide's editor article](https://rinoxide.substack.com/p/bevys-fifth-birthday-the-editor) (August 23, 2025) and the [Bevy Editor Prototypes](https://github.com/bevyengine/bevy_editor_prototypes). The original prototype is archived, so Rill adapts its design rather than introducing an obsolete dependency.

- Palette: charcoal #1F1F24, panels #2A2A2E, buttons #36373B and accent #206EC9. Muted text is made lighter for readability. Rounded buttons and panes emulate the Feathers design language, not its native widget implementation. Inter is preferred when installed; system fonts remain the fallback for other scripts.
- Workspace tabs: Scene, Modeling, Animation, Scripting and Debug. Presets open the corresponding existing tools. They do not change game data.
- The prototype's default arrangement is adapted directly: a left stack of Scene Tree and Properties, a main viewport and bottom Asset Browser. Each side pane has a type menu (Scene Tree, Properties, Asset Browser) and split, swap and close controls. The split modes rearrange the two side panes vertically or horizontally; arbitrary recursive splitting is not implemented.
- Launcher and status bar: Bevy Editor identity with independent-edition attribution and the unmodified Bevy logo and Powered by Bevy attribution, not an official Bevy product.
- Workspace preferences persist per project in `.rill/layout.json`; each workspace remembers its side visibility/order, hierarchy/assets tab and bottom tool. Ctrl+1–5 switches presets. Reset one workspace or all from the Panels menu. This does not save scene data or undo history. Panel widths, bottom height and the vertical divider ratio are persisted across sessions.
- The searchable command palette (Ctrl+Shift+P) offers workspace navigation, save/run, node creation, focus, grid and snap controls; search works in English, Russian and the active locale. Escape closes it; Enter runs the first match.
- Existing projects remain compatible; Forma is still optional and external.

This is an egui implementation, not a native Bevy UI/Feathers or BSN editor. Arbitrary pane dragging/splitting, arbitrary recursive pane geometry, and per-workspace simultaneous scene editing are future work. The upstream design is non-overlapping, non-blocking and non-modal; existing node picker dialogs are retained in this iteration.

The asset browser uses the upstream prototype's unmodified directory, file and source icons. See [prototype MIT notice](BevyPrototype-LICENSE.txt).

Palette reference: [EditorColors](https://github.com/bevyengine/bevy_editor_prototypes/blob/main/crates/bevy_editor_styles/src/colors.rs), Bevy contributors (MIT/Apache-2.0). The Bevy logo is used only for attribution, under the [Bevy Foundation logo policy](https://bevy.org/foundation/logo-policy/).
