# Bevy Editor · Forma

Forma is an optional local geometry tool, not a required engine dependency. See the [Forma 0.4.6 release](https://github.com/wrong-nebula/sculta/releases/tag/v0.4.6) and upstream license. Install the trusted CLI for your platform, or build it from source. Rill does not download or execute anything on startup.

1. Open a project, switch to 3D, open the bottom **Forma** tab.
2. Enter the absolute path to the executable (or `forma` on PATH), a new .glb filename, and a Forma-Pipe expression.
3. Click **Сгенерировать GLB**. A background worker runs strict evaluation, checks the GLB header, and copies a new file to project assets. Existing assets are not replaced. Then click **В сцену**.
4. For animated GLBs, choose a clip in the model inspector and toggle its independent looping setting. Animation is visual; collision and player physics still use Rill node bounds. Switching a clip rebuilds the scene preview. There is no automatic idle/walk/run state machine yet.

For scripts and headless workflows:

```sh
cargo run --locked -- --forma Projects/MyGame model.forma new-model.glb /path/to/forma
```

Trusted local code only: Forma-Pipe can access files through its own import features; the subprocess is not a security sandbox. The engine timeout is 30 seconds. On Windows use a native executable; this bridge does not launch a shell or npm shim. Generated assets are portable and do not require Forma at game runtime.

## Scout

The optional Scout example can be regenerated with `tools/make-scout.py` (see its usage and dependencies). It creates a rigged robot GLB with Idle, Walk, Run, Jump and Wave. Import the generated file using the Forma tab or drag it into the editor; select the model clip in the inspector. Blank projects stay blank by default.
