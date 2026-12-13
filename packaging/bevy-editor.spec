Name: bevy-editor
Version: %{editor_version}
Release: 1
Summary: Independent desktop game editor powered by Bevy
License: LicenseRef-Bevy-Editor
URL: https://github.com/Kuyrkchu/bevy-editor
Requires: alsa-lib, systemd-libs, wayland-libs, libxkbcommon, vulkan-loader, libglvnd-glx
%global debug_package %{nil}
%global __os_install_post %{nil}

%description
Build 2D and 3D games with a scene hierarchy, visual inspector and standalone export.

%install
mkdir -p %{buildroot}
cp -a %{payload}/usr %{buildroot}/

%files
/usr/bin/bevy-editor
/usr/share/applications/bevy-editor.desktop
/usr/share/pixmaps/bevy-editor.png
/usr/share/doc/bevy-editor
