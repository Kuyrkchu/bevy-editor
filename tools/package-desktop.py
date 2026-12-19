"""Build and smoke-test the portable archive from a locked Cargo build."""
import hashlib
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time
import tomllib

def file_digests(root):
    """Fingerprint the ordinary files that make up a portable package."""
    files = {}
    for entry in sorted(root.rglob("*")):
        relative = entry.relative_to(root).as_posix()
        if entry.is_symlink():
            raise SystemExit(f"Portable archive contains a symlink: {relative}")
        if entry.is_file():
            with entry.open("rb") as stream:
                files[relative] = hashlib.file_digest(stream, "sha256").hexdigest()
    return files


def verify_unpacked_archive(expected, extracted, archive):
    actual = file_digests(extracted)
    missing = sorted(expected.keys() - actual.keys())
    extra = sorted(actual.keys() - expected.keys())
    changed = sorted(name for name in expected.keys() & actual.keys()
                     if expected[name] != actual[name])
    if missing or extra or changed:
        limit = 12
        raise SystemExit(f"Portable archive differs from staging: "
                         f"missing={len(missing)} {missing[:limit]!r}; "
                         f"extra={len(extra)} {extra[:limit]!r}; "
                         f"changed={len(changed)} {changed[:limit]!r}")
    with Path(archive).open("rb") as stream:
        digest = hashlib.file_digest(stream, "sha256").hexdigest()
    print(f"Portable archive verified: {len(expected)} byte-identical files; "
          f"SHA-256 {digest}", flush=True)


def move_editor_for_replay(editor, destination):
    """Retry a transient Windows directory lock without bypassing the move."""
    delays = (0.10, 0.20, 0.40, 0.80, 1.60)
    for attempt in range(len(delays) + 1):
        try:
            return editor.rename(destination)
        except PermissionError as exc:
            if (
                sys.platform != "win32"
                or getattr(exc, "winerror", None) not in (5, 32, 33)
                or attempt == len(delays)
            ):
                raise
            delay = delays[attempt]
            print(f"Portable replay: moving editor hit WinError {exc.winerror}; "
                  f"retry {attempt + 1}/{len(delays)} in {delay:.2f}s.", flush=True)
            time.sleep(delay)


def smoke_exported_games(editor, work, binary_name):
    """Build two games with the unpacked editor and replay the moved exports."""
    cwd = work / "separate working directory"
    cwd.mkdir()
    blank = work / "New project"
    tool = editor / binary_name
    subprocess.run([tool, "--new", blank], cwd=cwd, check=True, timeout=60)
    subprocess.run([tool, "--check", blank], cwd=cwd, check=True, timeout=60)

    delay = work / "New scripted project"
    subprocess.run([tool, "--delay", delay], cwd=cwd, check=True, timeout=60)
    cases = (
        (delay, "Delay", "right=36,idle=125,right=180", "score=2 events=1 won=true"),
        (editor / "samples" / "Skyline", "Skyline",
         "right=32,right+space=50,right=8,right+space=80", "score=1 events=0 won=true"),
    )
    exports = work / "Exports"
    exports.mkdir()
    for source, name, _, _ in cases:
        subprocess.run(
            [tool, "--export", source, exports / name],
            cwd=cwd, check=True, timeout=60,
        )

    # Remove the original paths from the replay: the editor and its bundled
    # samples are now elsewhere, as is the generated project.
    move_editor_for_replay(editor, work / "Moved editor")
    delay.rename(work / "Moved scripted project")
    moved = exports.rename(work / "Relocated games")
    executable = "Game.exe" if binary_name.endswith(".exe") else "Game"
    for _, name, replay, expected in cases:
        result = subprocess.run(
            [moved / name / executable, "--simulate", replay],
            cwd=cwd, check=True, capture_output=True, timeout=60,
        )
        output = result.stdout.decode("utf-8", errors="replace")
        summary = output.splitlines()[-1] if output.splitlines() else ""
        if not summary.startswith("ticks=") or not summary.endswith(" " + expected):
            raise SystemExit(f"{name}: portable replay failed: {output!r}")
        print(f"{name} portable replay: {summary}", flush=True)


root = Path(__file__).resolve().parents[1]
os.chdir(root)
version = tomllib.loads(Path("Cargo.toml").read_text(encoding="utf-8"))["package"]["version"]
if sys.argv[1] != "v" + version:
    raise SystemExit("Tag does not match Cargo.toml")
windows = sys.platform == "win32"
platform = "Windows-x64" if windows else "Linux-x86_64"
name = f"Bevy-Editor-{version}-{platform}"
binary = "rill.exe" if windows else "rill"
target = Path(os.environ.get("CARGO_TARGET_DIR", "target"))
profile = sys.argv[2] if len(sys.argv) > 2 else "release"
out = target.resolve() / "packages"
out.mkdir(parents=True, exist_ok=True)
with tempfile.TemporaryDirectory() as work:
    folder = Path(work) / name
    folder.mkdir()
    shutil.copy2(target / profile / binary, folder)
    for path in ("README.md", "CHANGELOG.md"):
        shutil.copy2(path, folder)
    for path in ("samples", "docs", "icons", "locales"):
        shutil.copytree(path, folder / path)
    subprocess.run([sys.executable, "tools/notices.py", str(folder / "THIRD_PARTY.txt")], check=True)
    fmt = "zip" if windows else "gztar"
    expected = file_digests(folder)
    archive = shutil.make_archive(str(out / name), fmt, root_dir=work, base_dir=name)
    extracted = Path(work) / "test"
    shutil.unpack_archive(archive, extracted)
    game = extracted / name
    verify_unpacked_archive({f"{name}/{path}": digest for path, digest in expected.items()},
                            extracted, archive)
    for sample in ("FirstLight", "Delay", "Skyline"):
        subprocess.run([str(game / binary), "--check", f"samples/{sample}"], cwd=game, check=True)
    smoke_exported_games(game, Path(work), binary)
    print(archive)
