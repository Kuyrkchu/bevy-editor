# Rust Tools (development candidate)

Install stable Rust, Cargo and the upstream language server separately:

```sh
rustup component add rust-analyzer rust-src
```

Open the Scripting workspace (Ctrl+4) and expand Rust Tools. Enter the directory of an existing Cargo project, confirm that you trust it, and choose Analyzer version, Rust diagnostics, Cargo check, or Format check. Format check runs `cargo fmt --all -- --check` without changing files. Cargo check uses `--locked --message-format=short --color=never`; prepare the workspace's lockfile separately if needed. Rust diagnostics invokes the installed analyzer's `diagnostics .` CLI subcommand, which may vary across analyzer versions. Its output and exit status appear in the panel. Operations run on a worker thread; output is truncated for display. One operation at a time; no cancellation or streaming yet.

Only run on trusted projects: Cargo and analyzer may execute build scripts/procedural macros and access dependencies. No subprocess runs automatically when opening a project. No additional engine dependencies or bundled toolchain.

The original Rhai scene scripts are unchanged. Rust workspaces are external: there is no native Rust game-script compilation/loading, persistent LSP session, completion, hover, goto definition or in-editor Rust file editing yet. This is a first diagnostic integration, not a complete IDE. Upstream: https://rust-analyzer.github.io/book/installation.html and https://rust-analyzer.github.io/book/diagnostics.html.

## Persistent LSP session (0.10.3 candidate)

Enter an optional relative Rust source path (such as `src/main.rs`), confirm the workspace is trusted, and click Connect LSP. The client starts a local rust-analyzer subprocess, initializes a JSON-RPC session, optionally opens a read-only snapshot of that file, and displays its published diagnostics. Stop LSP requests document close and server shutdown, then terminates the child if it does not exit. Initialization is limited to 30 seconds; shutdown reply to 3 seconds. Incoming messages are capped at 8 MiB, the opened file at 256 KiB and displayed diagnostics at 100 entries. No new dependencies. Only one session or standalone check per editor at a time.

This is the transport and read-only diagnostics foundation: no live document changes, completion, hover, navigation, general request cancellation, native Rust execution or in-editor source editing yet. Stop cancels the session; server stderr is discarded. Local UTF-8 paths only; Windows network paths are not supported. The chosen file is a snapshot, so reconnect after external edits. Real rust-analyzer interoperability still requires manual testing.

Protocol reference: https://microsoft.github.io/language-server-protocol/specifications/lsp/3.17/specification/ and https://rust-analyzer.github.io/book/configuration.html.

## Rust intelligence queries (0.10.4 candidate)

Connect LSP with a Rust file, enter a one-based line and Unicode character column, and select Completion, Type / hover, or Definition. Workspace symbols can be searched without opening a file. The panel displays actual server responses: completion labels and details, hover text, definition and symbol locations. Results are read-only; there is no automatic insertion or clickable source navigation yet. Coordinates are translated to negotiated UTF-16 positions; returned locations display UTF-16 columns. Reconnect after external file changes. One outstanding request at a time; a 15-second deadline sends cancellation and ignores stale replies. The panel bounds displayed results and requires a trusted workspace. Tests cover Unicode/CRLF positions and response variants; real-server and desktop validation are still required.

## Built-in Rust source editor (0.10.5 candidate)

In Scripting, expand Rust Tools and Rust Source Editor, select and trust an existing Cargo workspace, then Open Rust workspace. Browse grouped source folders or filter paths, open up to 16 tabs, edit highlighted Rust text and explicitly Save file. Modified tabs carry an asterisk; closing a dirty tab requires explicit discard, and switching workspaces refuses unsaved tabs. The editor checks disk contents before saving and writes through a temporary sibling file; external edits are not silently overwritten. No autosave or editor-wide unsaved-file exit prompt yet, so save before quitting. Only existing UTF-8 .rs files are editable (256 KiB per file); scan is bounded to 1024 files and 16384 entries, skips hidden/target directories and does not follow symbolic links. The simple highlighter is not a full Rust parser. Use Cargo Format check for diagnostics; automatic rustfmt edits are not provided. Use for LSP selects a clean file in the same workspace; reconnect the read-only LSP session after edits. Automatic completion insertion, live didChange, clickable definitions, file creation and native Rust script runtime are later work. No new dependencies. Unit tests cover duplicate tabs, saving, external modification conflicts, dirty-close and workspace/path checks.

## ECS source authoring (0.10.6 candidate)

In Scripting > Rust Tools > ECS Authoring, choose a trusted existing Bevy Cargo project, module and component names, up to 16 unique fields (f32, i32, bool, String or Vec3), optional read-only or mutable Query and Startup, Update or FixedUpdate schedule. Preview the generated Rust component, reflection registration and optional system stub. Create Rust module writes a new src/<module>.rs only; existing files are never intentionally overwritten. Refresh the source editor to open it. Manually add the module declaration and its GeneratedPlugin to the game App. No existing application code or Cargo.toml is modified; no dynamic compilation, arbitrary ECS inspector registration or execution inside the editor yet. A regular src directory is required. Unit tests cover name validation, template output, and preservation of existing files. Desktop CI and generated code compilation in a representative Bevy project must pass before release.

## Native Rust games (0.11.0 candidate)

See [Native Runtime](NativeRuntime.md) for the optional native Cargo game workspace, plugin API, release build and export workflow. The existing scene and Rhai workflow remains unchanged.
