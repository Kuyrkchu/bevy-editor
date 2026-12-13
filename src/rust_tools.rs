//! Explicit, asynchronous Rust workspace diagnostics. No commands run on project open.
use super::*;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread::{self, JoinHandle};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tool {
    Version,
    Analyzer,
    Cargo,
    Format,
    Lock,
    Build,
    NativeRun,
}

impl Tool {
    fn command(self) -> (&'static str, &'static [&'static str]) {
        match self {
            Self::Version => ("rust-analyzer", &["--version"]),
            Self::Analyzer => ("rust-analyzer", &["diagnostics", "."]),
            Self::Format => ("cargo", &["fmt", "--all", "--", "--check"]),
            Self::Lock => ("cargo", &["generate-lockfile"]),
            Self::Build => ("cargo", &["build", "--release", "--locked"]),
            Self::NativeRun => ("cargo", &["run", "--release", "--locked", "--"]),
            Self::Cargo => (
                "cargo",
                &[
                    "check",
                    "--locked",
                    "--message-format=short",
                    "--color=never",
                ],
            ),
        }
    }
}

#[derive(Default)]
pub struct Panel {
    directory: String,
    trusted: bool,
    job: Option<JoinHandle<String>>,
    pub(super) output: String,
    source: String,
    session: Option<rust_lsp::Session>,
    line: usize,
    column: usize,
    symbol: String,
    source_editor: rust_source_ui::Panel,
    ecs_editor: ecs_authoring_ui::Panel,
    engine_checkout: String,
}

fn workspace(path: &Path) -> std::result::Result<PathBuf, String> {
    let dir = path.canonicalize().map_err(|e| e.to_string())?;
    if !dir.is_dir() || !dir.join("Cargo.toml").is_file() {
        return Err("Select a directory containing Cargo.toml.".into());
    }
    Ok(dir)
}

fn tail(bytes: &[u8]) -> String {
    const LIMIT: usize = 32 * 1024;
    let start = bytes.len().saturating_sub(LIMIT);
    let text = String::from_utf8_lossy(&bytes[start..]);
    if start == 0 {
        text.into_owned()
    } else {
        format!("[Earlier output truncated]\n{text}")
    }
}

fn run(dir: PathBuf, tool: Tool, project: PathBuf) -> String {
    let (program, args) = tool.command();
    if tool == Tool::NativeRun {
        return match Command::new(program)
            .args(args)
            .arg(project)
            .current_dir(dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
        {
            Ok(status) => format!("Native game exited: {status}"),
            Err(error) => format!("Could not run native game: {error}"),
        };
    }
    match Command::new(program)
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::null())
        .output()
    {
        Ok(result) => format!(
            "{program} {args:?}\nExit: {}\n{}\n{}",
            result.status,
            tail(&result.stdout),
            tail(&result.stderr)
        ),
        Err(error) => format!("Could not launch {program}: {error}"),
    }
}

pub fn draw(u: &mut e::Ui, panel: &mut Panel, project_dir: &Path) {
    u.collapsing("Rust Tools / rust-analyzer", |u| {
        if panel.directory.is_empty() {
            panel.directory = project_dir.to_string_lossy().into_owned();
        }
        if panel.job.as_ref().is_some_and(|job| job.is_finished()) {
            if let Some(job) = panel.job.take() {
                panel.output = job
                    .join()
                    .unwrap_or_else(|_| "Diagnostic worker failed.".into());
            }
        }
        let connected = panel.session.as_ref().is_some_and(|s| !s.finished());
        let busy = panel.job.is_some() || connected;
        u.label("Cargo workspace directory (not Rhai scripts)");
        if u.add_enabled(!busy, e::TextEdit::singleline(&mut panel.directory))
            .changed()
        {
            panel.trusted = false;
            panel.output.clear();
        }
        u.weak("Cargo and rust-analyzer may execute build scripts. Use only a trusted workspace.");
        u.add_enabled(
            !busy,
            e::Checkbox::new(&mut panel.trusted, "I trust this Rust workspace"),
        );
        let mut action = None;
        u.collapsing("Native Rust Game (experimental)", |u| {
            u.weak("Create an optional native game workspace; existing scenes are preserved.");
            u.add_enabled(!busy, e::TextEdit::singleline(&mut panel.engine_checkout)
                .hint_text("Compatible engine source checkout"));
            if u.add_enabled(!busy && !panel.engine_checkout.trim().is_empty(), e::Button::new("Create native workspace")).clicked() {
                match native_workspace::create(project_dir, Path::new(&panel.engine_checkout)) {
                    Ok(root) => {
                        panel.directory = root.to_string_lossy().into_owned();
                        panel.trusted = false;
                        panel.output = "Native workspace created; verify and trust it before building.".into();
                    }
                    Err(error) => panel.output = error,
                }
            }
            let native = project_dir.join("native").canonicalize().ok();
            let selected = workspace(Path::new(&panel.directory)).ok();
            let enabled = !busy && panel.trusted && native.is_some() && native == selected;
            u.horizontal_wrapped(|u| {
                for (tool, label) in [(Tool::Lock, "Generate lockfile"), (Tool::Build, "Build release"), (Tool::NativeRun, "Run native game")] {
                    if u.add_enabled(enabled, e::Button::new(label)).clicked() {
                        action = Some(tool);
                    }
                }
            });
            u.weak("Build first to see diagnostics. Run uses saved project data and waits for the game to exit. Export with the built executable --export PROJECT OUTPUT.");
        });
        u.horizontal_wrapped(|u| {
            for (tool, label) in [
                (Tool::Version, "Analyzer version"),
                (Tool::Analyzer, "Rust diagnostics"),
                (Tool::Cargo, "Cargo check"),
                (Tool::Format, "Format check"),
            ] {
                if u.add_enabled(!busy && panel.trusted, e::Button::new(label))
                    .clicked()
                {
                    action = Some(tool);
                }
            }
        });
        if let Some(tool) = action {
            match workspace(Path::new(&panel.directory)) {
                Ok(dir) => {
                    panel.output = "Running diagnostics…".into();
                    let project = project_dir.to_owned();
                    panel.job = Some(thread::spawn(move || run(dir, tool, project)));
                }
                Err(error) => panel.output = error,
            }
        }
        ecs_authoring_ui::draw(
            u,
            &mut panel.ecs_editor,
            &panel.directory,
            panel.trusted && !busy,
        );
        if let Some(source) = rust_source_ui::draw(
            u,
            &mut panel.source_editor,
            &panel.directory,
            panel.trusted && !busy,
        ) {
            panel.source = source;
        }
        u.separator();
        u.label("Language Server (LSP)");
        u.add_enabled(
            !busy,
            e::TextEdit::singleline(&mut panel.source)
                .hint_text("src/main.rs (optional, relative to workspace)"),
        );
        u.horizontal_wrapped(|u| {
            if u.add_enabled(!busy && panel.trusted, e::Button::new("Connect LSP"))
                .clicked()
            {
                match workspace(Path::new(&panel.directory)) {
                    Ok(root) => {
                        panel.session = Some(rust_lsp::Session::start(root, panel.source.clone()));
                    }
                    Err(error) => panel.output = error,
                }
            }
            if u.add_enabled(connected, e::Button::new("Stop LSP"))
                .clicked()
            {
                if let Some(session) = &panel.session {
                    session.stop();
                }
            }
        });
        if let Some(session) = &panel.session {
            let (state, diagnostics) = session.snapshot();
            u.label(state);
            let (ready, pending, answer) = session.query_status();
            panel.line = panel.line.max(1);
            panel.column = panel.column.max(1);
            u.horizontal_wrapped(|u| {
                u.label("Line");
                u.add(e::DragValue::new(&mut panel.line).range(1..=262145));
                u.label("Column");
                u.add(e::DragValue::new(&mut panel.column).range(1..=262145));
            });
            u.weak("One-based positions in the connected source snapshot");
            u.add(e::TextEdit::singleline(&mut panel.symbol).hint_text("Workspace symbol search"));
            u.horizontal_wrapped(|u| {
                for kind in [
                    rust_queries::Kind::Completion,
                    rust_queries::Kind::Hover,
                    rust_queries::Kind::Definition,
                    rust_queries::Kind::Symbols,
                ] {
                    let enabled = ready
                        && !pending
                        && (kind == rust_queries::Kind::Symbols || !panel.source.trim().is_empty());
                    if u.add_enabled(enabled, e::Button::new(kind.label()))
                        .clicked()
                    {
                        let query = rust_queries::Query {
                            kind,
                            line: panel.line,
                            column: panel.column,
                            symbol: panel.symbol.clone(),
                        };
                        if let Err(error) = session.request(query) {
                            panel.output = error;
                        }
                    }
                }
            });
            if pending {
                u.spinner();
            }
            if !answer.is_empty() {
                e::ScrollArea::vertical()
                    .id_salt("lsp_query_result")
                    .max_height(160.)
                    .show(u, |u| {
                        u.monospace(answer);
                    });
            }
            e::ScrollArea::vertical()
                .id_salt("lsp_diagnostics")
                .max_height(160.)
                .show(u, |u| {
                    u.monospace(diagnostics);
                });
        }
        if panel.job.is_some() || connected {
            u.spinner();
            u.ctx()
                .request_repaint_after(std::time::Duration::from_millis(150));
        }
        u.weak("Install separately: rustup component add rust-analyzer rust-src");
        if !panel.output.is_empty() {
            e::ScrollArea::vertical()
                .id_salt("rust_diagnostic_output")
                .max_height(180.)
                .show(u, |u| {
                    u.monospace(&panel.output);
                });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_workspace_and_bounds_output() {
        let dir = std::env::temp_dir().join(format!("rill-rust-tools-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&dir).unwrap();
        assert!(workspace(&dir).is_err());
        std::fs::write(dir.join("Cargo.toml"), "[workspace]\n").unwrap();
        assert_eq!(workspace(&dir).unwrap(), dir.canonicalize().unwrap());
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(tail(b"hello"), "hello");
        assert!(tail(&vec![b'x'; 40_000]).starts_with("[Earlier output truncated]"));
        assert_eq!(
            Tool::Analyzer.command(),
            ("rust-analyzer", &["diagnostics", "."][..])
        );
        assert!(Tool::Cargo.command().1.contains(&"--locked"));
        assert_eq!(Tool::Format.command().1, &["fmt", "--all", "--", "--check"]);
    }
}
