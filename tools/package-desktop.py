"""Build and smoke-test the portable archive from a locked Cargo build."""
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import tomllib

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
    archive = shutil.make_archive(str(out / name), fmt, root_dir=work, base_dir=name)
    extracted = Path(work) / "test"
    shutil.unpack_archive(archive, extracted)
    game = extracted / name
    for sample in ("FirstLight", "Delay", "Skyline"):
        subprocess.run([str(game / binary), "--check", f"samples/{sample}"], cwd=game, check=True)
    print(archive)
