# Bevy Editor — unified Rill architecture

There is one Bevy Editor project and one executable, not two competing engines. The earlier Rill Bevy Engine work (including [hierarchy duplication PR #1](https://github.com/Kuyrkchu/bevy-editor/pull/1)) is already an ancestor of the 0.8 branch.

| Layer | Implementation |
| --- | --- |
| Game and scene data | Rill project format, scene hierarchy, gameplay and scripting |
| Runtime | Bevy 0.20.1, rendering, GLB animation and audio |
| Editor | egui-based Bevy-prototype-inspired workspace, project manager, inspector and assets |
| Modeling | Optional Forma 0.4.6 command-line bridge |
| Localization | Shared locale catalogs and system fonts |

The editor and standalone runtime share the same project data. The optional modeling tool is not required by exported games. The upstream Bevy engine remains a dependency, and the native Feathers UI migration is not part of this patch.

Development should continue in this repository. Historical branches are retained, and the unified release candidate is intended for review against main after Windows, Linux and screenshot checks are confirmed. No project data migration or second installation is required merely to adopt this patch.

The repository is now `Kuyrkchu/bevy-editor`. The internal Cargo package, CLI executable `rill`, project format and `.rill` configuration paths intentionally remain unchanged for compatibility. The display name is Bevy Editor (independent edition).
