//! Opt-in native Rust game entry point. Uses the same scene runtime as the editor.
use crate::{Project, Result, desktop};
use bevy::prelude::{App, Plugin};
use std::path::Path;

pub use crate::desktop::StableNode as SceneNode;

/// Load an existing editor project and install a game-specific Bevy plugin.
/// SceneNode identifies spawned scene entities; scene reloads may recreate them.
pub fn build<P: Plugin>(project_dir: &Path, plugin: P) -> Result<App> {
    let dir = project_dir.canonicalize().map_err(crate::err)?;
    let project = Project::load(&dir)?;
    project.check_scripts()?;
    let mut app = desktop::build_app(project, dir, true);
    app.add_plugins(plugin);
    Ok(app)
}

/// Run from a project directory or a packaged Game executable.
/// The same executable can export itself with --export PROJECT OUTPUT.
pub fn run<P: Plugin>(plugin: P) -> Result<()> {
    let exe = std::env::current_exe().map_err(crate::err)?;
    let home = exe.parent().ok_or("Missing executable directory")?;
    let mut args = std::env::args_os().skip(1);
    let first = args.next();
    if first.as_deref() == Some(std::ffi::OsStr::new("--export")) {
        let project = args.next().ok_or("Missing project directory")?;
        let output = args.next().ok_or("Missing export directory")?;
        if args.next().is_some() {
            return Err("Usage: game --export PROJECT OUTPUT".into());
        }
        let project = Path::new(&project).canonicalize().map_err(crate::err)?;
        Project::load(&project)?.export(&project, Path::new(&output), &exe)?;
        return Ok(());
    }
    let dir = if home.join("run.rill").is_file() {
        home
    } else {
        Path::new(first.as_ref().ok_or("Usage: game PROJECT")?)
    };
    if args.next().is_some() {
        return Err("Usage: game PROJECT".into());
    }
    build(dir, plugin)?.run();
    if std::env::var_os("RILL_NATIVE_WINDOW_SMOKE").is_some() {
        eprintln!("RILL_NATIVE_WINDOW_SMOKE: native app runner returned");
    }
    Ok(())
}
