# Desktop navigation review

The project list and folder picker were compared with [Godot Project Manager](https://docs.godotengine.org/en/stable/tutorials/editor/project_manager.html) and the [Unity Hub projects window](https://docs.unity.com/en-us/hub/projects-window-reference). The header, draft settings categories and the rotation widget use the existing egui theme. The preview list uses sample project names.

Godot 4.8 source references reviewed for this work

- [Project list and creation](https://github.com/godotengine/godot/tree/6b1d9928daae3867beddb1110a99468b4b09cf34/editor/project_manager)
- [Project settings and input map](https://github.com/godotengine/godot/blob/6b1d9928daae3867beddb1110a99468b4b09cf34/editor/settings/project_settings_editor.cpp)
- [3D editor](https://github.com/godotengine/godot/blob/6b1d9928daae3867beddb1110a99468b4b09cf34/editor/scene/3d/node_3d_editor_plugin.cpp)

Only controls backed by this runtime are offered. The input map covers the four existing movement actions. The project list scans the immediate children of the chosen directory and remembers up to 100 recently opened folders. Renamed or missing folders are hidden. Display preferences and project data are separate files. Project undo excludes display preferences.

## Verification · 2026-12-13

110 tests passed locally on Linux with the locked dependencies. The editor and native game example built. Standalone CLI checks covered blank project creation, FirstLight export and validation, and a Skyline simulation that reached the goal. The screenshots use CPU rendering of egui. A compositor and a GPU were unavailable. Desktop testing should cover mouse locking and release on focus loss, HiDPI picking, window icons, opening projects in a second process and fullscreen display changes on Linux and Windows.

## 0.11.3 desktop follow-up

The new shell takes interaction references from [Bevy Experimental Editor](https://github.com/jbuehler23/bevy_experimental_editor), [Bevy Editor Prototypes](https://github.com/bevyengine/bevy_editor_prototypes) and [the editor overview](https://rinoxide.substack.com/p/bevys-fifth-birthday-the-editor). The launcher landscape is drawn in egui. No external launcher binaries are required. The installation page shows the current installation. The asset page copies local project asset paths. Recent timestamps are recorded for projects opened from this launcher, and older entries show a dash. The Bevy column shows the current runtime version.

116 local tests passed, including component filtering, pin order, legacy project history and launcher layouts. The current component menu supports supported Avian bodies and Hanabi emitters. Custom ECS component generation remains a separate Rust tool.
