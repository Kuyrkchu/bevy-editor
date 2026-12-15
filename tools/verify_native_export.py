"""Platform-neutral native export/re-export smoke, no desktop window required."""
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

game, sample = (Path(arg).resolve(strict=True) for arg in sys.argv[1:3])
suffix = ".exe" if game.suffix.lower() == ".exe" else ""

def sha(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()

with tempfile.TemporaryDirectory() as working:
    root = Path(working)
    source = Path(shutil.copytree(sample, root/"Project Source"))
    cwd = root/"Unrelated workdir"
    cwd.mkdir()
    original = root/"Original export"
    moved = root/"Portable export with spaces"
    final = root/"Second portable export"
    graphics = {"width": 1280, "height": 720, "vsync": False}
    (source/"graphics.json").write_text(json.dumps(graphics), encoding="utf-8")
    sha_original = sha(game)

    def cli(*args):
        return subprocess.run(args, cwd=cwd, capture_output=True, encoding="utf-8", timeout=30)

    def checked(*args):
        r = cli(*args)
        assert r.returncode == 0, (r.returncode, r.stdout, r.stderr)

    def verify(export):
        exe = export/("Game"+suffix)
        assert sha(exe) == sha_original
        assert (export/"run.rill").read_bytes() == b"1"
        assert (export/"Godot-LICENSE.txt").stat().st_size > 0
        defaults = json.loads((export/"graphics.json").read_text(encoding="utf-8"))
        assert all(defaults[key] == value for key,value in graphics.items()), defaults
        return exe

    checked(game, "--export", source, original)
    verify(original)
    print("PASS native export preserves its executable, marker, notice and graphics defaults")
    source.rename(root/"Source unavailable")
    original.rename(moved)
    assert not original.exists() and not source.exists()
    portable = verify(moved)
    checked(portable, "--export", moved, final)
    verify(final)
    print("PASS relocated native executable re-exports from an unrelated working directory")
    assert json.loads((moved/"project.json").read_text(encoding="utf-8")) == json.loads((final/"project.json").read_text(encoding="utf-8"))
    print("PASS scene JSON matches after second export")
    assert cli(portable, "--export", moved, final).returncode != 0
    verify(final)
    print("PASS an existing destination is rejected without replacing its files")
    broken = root/"With missing asset"
    shutil.copytree(moved, broken, ignore=shutil.ignore_patterns("Game","Game.exe"))
    project = json.loads((broken/"project.json").read_text(encoding="utf-8"))
    project["scenes"][0]["actors"][0]["file"] = "missing-test-texture.png"
    (broken/"project.json").write_text(json.dumps(project), encoding="utf-8")
    bad = root/"Must not exist"
    bad_result = cli(portable, "--export", broken, bad)
    assert bad_result.returncode != 0 and "missing-test-texture.png" in bad_result.stderr and not bad.exists(), bad_result.stderr
    print("PASS missing asset is named; no partial export is left")
