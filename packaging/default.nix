{ pkgs ? import <nixpkgs> {} }:
let
  runtime = with pkgs; [
    stdenv.cc.cc.lib alsa-lib systemd wayland libxkbcommon
    vulkan-loader libGL libx11 libxcursor libxi libxrandr
  ];
in pkgs.stdenvNoCC.mkDerivation {
  pname = "bevy-editor";
  version = builtins.readFile ./version;
  src = ./usr;
  nativeBuildInputs = [ pkgs.autoPatchelfHook pkgs.makeWrapper ];
  buildInputs = runtime;
  dontStrip = true;
  installPhase = ''
    mkdir -p "$out"
    cp -r bin share "$out/"
    chmod -R u+w "$out"
    wrapProgram "$out/bin/bevy-editor" \
      --prefix LD_LIBRARY_PATH : "/run/opengl-driver/lib:${pkgs.lib.makeLibraryPath runtime}"
  '';
  meta = {
    platforms = [ "x86_64-linux" ];
    mainProgram = "bevy-editor";
  };
}
