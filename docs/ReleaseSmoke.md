# Editor release smoke checks

## What CI checks

The test suite sends F5 and Esc through the editor's egui input handler and checks isolation of preview state. This is not a GPU test. The desktop CLI test creates an empty 3D project, authors and saves a tiny scene with a texture, simulates it, exports it, removes the authoring folder, moves the package and runs the packaged executable headlessly from another working directory. It compares the original and packaged simulation results and verifies the bundled texture. Existing CLI cases exercise the 2D and Rhai samples.

```sh
cargo test --locked --bin rill f5_and_escape_start_and_stop_an_isolated_preview
cargo test --locked --test desktop_cli
```

## Real desktop check before promoting a release

Record commit/tag, artifact SHA-256, OS, windowing session, GPU and driver. Use a disposable project and the actual release packages on each claimed platform.

1. Install or unpack the distribution and start it without an existing projects folder. Create a 3D project in a path with spaces. Add a visible object, choose a material, save, close, reopen and confirm objects/materials persist.
2. Press F5. Confirm the editor renders the authored scene, movement responds, and Esc returns to editing without carrying runtime changes into saved data. Repeat at least once with a 2D template and a Rhai sample.
3. Export through the editor, move the whole output directory away from the editor, and open the exported game with the authoring directory temporarily unavailable. Confirm it visibly opens as the game, input works, referenced assets appear, and the game can close normally. Do not treat --check or --simulate as a substitute for this step.
4. On failure, record the exact artifact and first failing step. Attach logs or a short capture. Record any package, platform, or GPU that was not tested instead of marking it as passed.
