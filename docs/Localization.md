# Editor localization

Rill provides 45 selectable locale codes: English plus all 44 locale catalogs in the pinned Godot 4.8 editor source. Russian is the original source language. The locale is chosen in the project manager or editor toolbar, saved to the user's Rill configuration, and applied without restarting. On first launch the editor attempts to use the OS locale and falls back to English.

The English catalog has 248 source keys. Other languages initially reuse exact matching common editor terms from the corresponding Godot PO files (44–72 entries per catalog); untranslated Rill-specific labels fall back to English. Some formatted diagnostics and runtime strings still use Russian. This is the localization foundation, not a claim of full translation parity with Godot.

System fonts are used when available. On Linux, install Noto fonts (including Noto CJK and Noto core); on Windows standard system fonts are used. You may set `RILL_FONT` to an additional local TTF/OTF font. Complex-script shaping, full right-to-left layout and glyph coverage are not yet guaranteed by the egui renderer.

## Contributors

- `locales/en.json`: source Russian text → English fallback.
- `locales/<code>.json`: source Russian text → locale-specific translation.
- `src/locale.rs`: language registry, fallback lookup, font loading and settings.
- Translate literal UI labels with `tr("source text")`; do not translate file paths, project names, scripts or user data.

Shared terminology extracted from [Godot editor translations](https://github.com/godotengine/godot/tree/6b1d9928daae3867beddb1110a99468b4b09cf34/editor/translations/editor). Copyright (c) 2014-present Godot Engine contributors; see [Godot MIT notice](Godot-LICENSE.txt). Individual upstream contributors are credited in the corresponding PO files.
