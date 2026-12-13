#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
dest="${1:-$PWD/target/Bevy-Editor-Linux}"
if [[ -e "$dest" || -e "$dest.tar.gz" ]]; then echo "Output already exists" >&2; exit 1; fi
cargo fmt --check
cargo test --locked --all-targets
cargo build --locked
mkdir -p "$dest"
install -m755 "${CARGO_TARGET_DIR:-target}/debug/rill" "$dest/rill"
strip --strip-debug "$dest/rill"
cp -r README.md samples docs "$dest/"
if [[ -f LICENSE ]];then cp LICENSE "$dest/";fi
python3 tools/notices.py "$dest/THIRD_PARTY.txt"
"$dest/rill" --check "$dest/samples/FirstLight"
tar -C "$(dirname "$dest")" -czf "$dest.tar.gz" "$(basename "$dest")"
tar -tzf "$dest.tar.gz" >/dev/null
