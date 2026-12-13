# Desktop navigation review

The project list and folder picker were compared with [Godot Project Manager](https://docs.godotengine.org/en/stable/tutorials/editor/project_manager.html) and the [Unity Hub projects window](https://docs.unity.com/en-us/hub/projects-window-reference). The header, draft settings categories and the rotation widget use the existing egui theme. The preview list uses sample project names.

Godot 4.8 source references reviewed for this work

- [Project list and creation](https://github.com/godotengine/godot/tree/6b1d9928daae3867beddb1110a99468b4b09cf34/editor/project_manager)
- [Project settings and input map](https://github.com/godotengine/godot/blob/6b1d9928daae3867beddb1110a99468b4b09cf34/editor/settings/project_settings_editor.cpp)
- [3D editor](https://github.com/godotengine/godot/blob/6b1d9928daae3867beddb1110a99468b4b09cf34/editor/scene/3d/node_3d_editor_plugin.cpp)

Only controls backed by this runtime are offered. The input map covers the four existing movement actions. The project list scans the immediate children of the chosen directory and remembers up to 100 recently opened folders. Renamed or missing folders are hidden. Display preferences and project data are separate files. Project undo excludes display preferences.

## Verification · 2026-12-13

110 tests passed locally on Linux with the locked dependencies. The editor and native game example built. Standalone CLI checks covered blank project creation, FirstLight export and validation, and a Skyline simulation that reached the goal. The screenshots use CPU rendering of egui. A compositor and a GPU were unavailable. Desktop testing should cover mouse locking and release on focus loss, HiDPI picking, window icons, opening projects in a second process and fullscreen display changes on Linux and Windows.
