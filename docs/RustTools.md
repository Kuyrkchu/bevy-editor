# Rust Tools (development candidate)

Install stable Rust, Cargo and the upstream language server separately:

```sh
rustup component add rust-analyzer rust-src
```

Open the Scripting workspace (Ctrl+4) and expand Rust Tools. Enter the directory of an existing Cargo project, confirm that you trust it, and choose Analyzer version, Rust diagnostics, Cargo check, or Format check. Format check runs `cargo fmt --all -- --check` without changing files. Cargo check uses `--locked --message-format=short --color=never`; prepare the workspace's lockfile separately if needed. Rust diagnostics invokes the installed analyzer's `diagnostics .` CLI subcommand, which may vary across analyzer versions. Its output and exit status appear in the panel. Operations run on a worker thread; output is truncated for display. One operation at a time; no cancellation or streaming yet.

Only run on trusted projects: Cargo and analyzer may execute build scripts/procedural macros and access dependencies. No subprocess runs automatically when opening a project. No additional engine dependencies or bundled toolchain.

The original Rhai scene scripts are unchanged. Rust workspaces are external: there is no native Rust game-script compilation/loading, persistent LSP session, completion, hover, goto definition or in-editor Rust file editing yet. This is a first diagnostic integration, not a complete IDE. Upstream: https://rust-analyzer.github.io/book/installation.html and https://rust-analyzer.github.io/book/diagnostics.html.
