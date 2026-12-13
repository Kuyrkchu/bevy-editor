# Native Rust game runtime — 0.11.0 candidate

Native Rust is an optional compiled workflow. Existing Rill scene projects and Rhai scripts remain supported. It does not load arbitrary dynamic libraries into the editor.

## Create and build a game

1. Save your existing editor project.
2. Open Rust Tools > Native Rust Game (experimental). Choose a compatible engine source checkout containing the native-runtime feature.
3. Create native workspace. This creates a separate native/Cargo.toml, native/src/main.rs and .gitignore; existing directories are not overwritten. The manifest references the local engine checkout and pins the same Bevy version.
4. Review the generated workspace and explicitly trust it. Generate its lockfile, then Build release. Cargo and dependency build scripts execute local code; trust only your own reviewed workspace and engine checkout.
5. Register your generated ECS modules and systems in GamePlugin. Use Run native game to start the saved scene in a separate process.

The editor remains responsive while Cargo is running. Native game output is not streamed into the editor; build first to inspect diagnostics. There is no hot reload or in-editor execution of native plugins.

## Runtime API

With the native-runtime Cargo feature, rill::native::build(project_dir, plugin) constructs the same desktop scene App used by the editor's standalone runtime. rill::native::run(plugin) runs it. The public SceneNode component contains the stable authored node UUID and supports queries of spawned scene entities. Nodes can be recreated on scene reload; native code should reattach runtime-only components when necessary. The current legacy scene simulation may overwrite some transforms; do not assume direct native component changes are written back to project.json.

See examples/native_game.rs for attaching a native component to authored scene entities and updating it from a custom ECS system.

## CLI and export

From a compatible engine checkout:

```sh
cargo run --features native-runtime --example native_game -- samples/FirstLight
```

From a generated native workspace:

```sh
cargo generate-lockfile
cargo build --release --locked
cargo run --release --locked -- /path/to/scene-project
```

To export, invoke the compiled native executable with `--export PROJECT OUTPUT`. The output directory must be new. The existing project export path copies the executable, project data, referenced assets and license notice. The packaged executable uses run.rill in its own directory to locate the scene.

## Verification and limitations

Windows/Linux CI must compile the native-runtime example and pass the existing locked tests. Real desktop launch, native plugin execution, asset loading and exported game launch still require interactive validation. The editor package version remains unchanged until staged candidates pass. The local engine path is not a portable SDK distribution; dependency packaging and additional license auditing are later work.
