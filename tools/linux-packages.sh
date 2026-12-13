#!/usr/bin/env bash
# Package the same tested executable for every distribution.
set -euo pipefail
cd "$(dirname "$0")/.."
version=${1:?version}
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]
out=$(realpath "${2:?output directory}")
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
base="Bevy-Editor-$version-Linux-x86_64"
tar -xzf "$out/$base.tar.gz" -C "$tmp"
root="$tmp/payload"
install -Dm755 "$tmp/$base/rill" "$root/usr/bin/bevy-editor"
install -Dm644 packaging/bevy-editor.desktop "$root/usr/share/applications/bevy-editor.desktop"
install -Dm644 "$tmp/$base/icons/Bevy.png" "$root/usr/share/pixmaps/bevy-editor.png"
install -Dm644 -t "$root/usr/share/doc/bevy-editor" "$tmp/$base/THIRD_PARTY.txt" "$tmp/$base/docs/Godot-LICENSE.txt" "$tmp/$base/README.md"
"$root/usr/bin/bevy-editor" --check samples/FirstLight
size=$(du -sb "$root/usr" | cut -f1)
# Arch package metadata must be at the archive root.
cat >"$root/.PKGINFO" <<PKG
pkgname = bevy-editor
pkgbase = bevy-editor
pkgver = $version-1
pkgdesc = Independent desktop game editor powered by Bevy
url = https://github.com/Kuyrkchu/bevy-editor
builddate = $(date +%s)
packager = Bevy Editor contributors
size = $size
arch = x86_64
license = LicenseRef-Bevy-Editor
depend = glibc
depend = alsa-lib
depend = systemd-libs
depend = wayland
depend = libxkbcommon
depend = vulkan-icd-loader
depend = libglvnd
PKG
arch="$out/bevy-editor-$version-1-x86_64.pkg.tar.zst"
tar --numeric-owner --owner=0 --group=0 -C "$root" -cf - .PKGINFO usr | zstd -q -T2 -o "$arch"
tar --zstd -xf "$arch" -C "$tmp" .PKGINFO
cmp "$root/.PKGINFO" "$tmp/.PKGINFO"
rm "$root/.PKGINFO"
nix="Bevy-Editor-$version-Nix-x86_64"
mkdir "$tmp/$nix"
cp packaging/default.nix "$tmp/$nix/"
printf %s "$version" > "$tmp/$nix/version"
cp -al "$root/usr" "$tmp/$nix/"
tar --numeric-owner --owner=0 --group=0 -C "$tmp" -czf "$out/$nix.tar.gz" "$nix"
if [[ ${3:-} == --arch-nix-only ]]; then exit 0; fi
rpmbuild -bb --define "_topdir $tmp/rpm" --define "editor_version $version" --define "payload $root" packaging/bevy-editor.spec
rpmfile="bevy-editor-$version-1.x86_64.rpm"
cp "$tmp/rpm/RPMS/x86_64/$rpmfile" "$out/"
rpm -qlp "$out/$rpmfile" | grep -Fx /usr/bin/bevy-editor
mkdir "$root/DEBIAN"
cat > "$root/DEBIAN/control" <<DEB
Package: bevy-editor
Version: $version-1
Architecture: amd64
Section: devel
Priority: optional
Installed-Size: $(( (size+1023)/1024 ))
Maintainer: Bevy Editor Contributors <editor@users.noreply.github.com>
Homepage: https://github.com/Kuyrkchu/bevy-editor
Depends: libc6 (>= 2.39), libgcc-s1, libasound2t64, libudev1, libwayland-client0, libxkbcommon0, libvulkan1, libgl1
Description: Independent desktop game editor powered by Bevy
DEB
deb="$out/bevy-editor_${version}-1_amd64.deb"
dpkg-deb --root-owner-group -Zxz -z3 --build "$root" "$deb"
dpkg-deb -x "$deb" "$tmp/deb"
"$tmp/deb/usr/bin/bevy-editor" --check samples/Skyline
