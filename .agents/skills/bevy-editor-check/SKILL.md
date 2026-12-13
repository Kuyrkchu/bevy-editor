---
name: bevy-editor-check
description: Verify Rust changes, Linux regressions, or CI failures in Kuyrkchu/bevy-editor. Not for building PulseBreak assets.
---

Read `git status --short`, the affected paths and nearest tests; do not inventory the whole repository. Check `Cargo.lock` before using Bevy examples; match the locked version. Keep unrelated changes and version numbers intact.

From the repo root, use `bash .agents/skills/bevy-editor-check/scripts/quiet-check.sh <cargo command...>` for focused checks. Example: `.../quiet-check.sh cargo test --locked --test desktop_cli` for CLI/project/export changes. Use `cargo fmt --all --check` and `cargo test --locked --all-targets` for final integration, not after every edit. For native-runtime work use `cargo check --locked --features native-runtime --example native_game`. Linux tests do not establish GUI/Windows support; report separately. For non-local regressions inspect the failed GitHub Actions job, not every job.
