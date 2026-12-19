#!/usr/bin/env bash
# Run only under a disposable X display, never on a developer's desktop.
set -euo pipefail

if [[ $# -lt 2 || $# -gt 3 || -z "${DISPLAY:-}" || "${BEVY_SMOKE_PRIVATE_X11:-}" != 1 ]]; then
    echo "Usage: BEVY_SMOKE_PRIVATE_X11=1 xvfb-run -a bash $0 RILL OUTPUT [SKYLINE_OR_DELAY_PROJECT_JSON]" >&2
    exit 2
fi
binary=$(realpath "$1")
out=$(realpath -m "$2")
test -x "$binary"
fixture=${3:-}
if [[ -n "$fixture" ]]; then
    fixture=$(realpath "$fixture")
    test -f "$fixture"
fi
for tool in xdotool import convert tesseract timeout python3; do
    command -v "$tool" >/dev/null || { echo "Missing tool: $tool" >&2; exit 2; }
done
mkdir -p "$out"
root=$(mktemp -d)
pid=
ctrl_down=0
space_down=0
d_down=0
stop_game() {
    if [[ -n "$pid" ]]; then
        kill "$pid" 2>/dev/null || true
        wait "$pid" 2>/dev/null || true
        pid=
    fi
}
cleanup() {
    if (( ctrl_down )); then
        xdotool keyup Control_L 2>/dev/null || true
    fi
    if (( space_down )); then
        xdotool keyup space 2>/dev/null || true
    fi
    if (( d_down )); then
        xdotool keyup d 2>/dev/null || true
    fi
    stop_game
    rm -rf -- "$root"
}
trap cleanup EXIT
export LC_ALL=C.UTF-8 XDG_CONFIG_HOME="$root/config" XDG_RUNTIME_DIR="$root/runtime"
unset APPDATA WAYLAND_DISPLAY WAYLAND_SOCKET
mkdir -p "$XDG_CONFIG_HOME/rill" "$XDG_RUNTIME_DIR"
chmod 700 "$XDG_RUNTIME_DIR"
printf 'en\n' >"$XDG_CONFIG_HOME/rill/language.txt"
export WGPU_BACKEND=vulkan LIBGL_ALWAYS_SOFTWARE=1
# Leave audio on a project-local null device in CI.
export ALSA_CONFIG_PATH="$root/asound.conf"
printf 'pcm.!default { type null }\n' >"$ALSA_CONFIG_PATH"

window() {
    local title=$1 id
    for _ in {1..120}; do
        kill -0 "$pid" 2>/dev/null || return 1
        id=$(xdotool search --onlyvisible --name "$title" 2>/dev/null | head -n1) || true
        if [[ "$id" =~ ^[0-9]+$ ]]; then
            printf '%s\n' "$id"
            return
        fi
        sleep 0.25
    done
    echo "Timed out waiting for $title" >&2
    return 1
}
capture() {
    local name=$1 first=$2 second=$3 band=${4:-header} require_scene=${5:-0}
    local candidate="$root/snapshot.png" header="$root/header.png" found
    local crop=1440x110+0+0 gravity=NorthWest scale=200%
    local -a ocr_filters=()
    if [[ "$band" == footer ]]; then
        gravity=South
        crop=900x135+0+0
    elif [[ "$band" == delay-topbar ]]; then
        # The arena wall touches the lower part of the old OCR band after victory.
        crop=1440x46+0+0
    elif [[ "$band" == native-topbar ]]; then
        # Native example uses a compact Quit label beside an icon. Suppress the button outline for OCR.
        scale=300%
        ocr_filters=(-colorspace Gray -threshold 42% -negate)
    fi
    for _ in {1..24}; do
        kill -0 "$pid" 2>/dev/null || { echo "$name: application exited" >&2; return 1; }
        if timeout 4s import -window "$wid" "$candidate" 2>/dev/null &&
            convert "$candidate" -gravity "$gravity" -crop "$crop" +repage -resize "$scale" "${ocr_filters[@]}" "$header" &&
            found=$(tesseract "$header" stdout --psm 11 -l eng 2>/dev/null); then
            cp "$candidate" "$out/last-frame.png"
            printf '%s\n' "$found" >"$out/$name.ocr.txt"
            if grep -Fqw "$first" <<<"$found" && grep -Fqw "$second" <<<"$found" &&
                { [[ "$require_scene" == 0 ]] ||
                    { [[ "$require_scene" == native ]] && native_scene_colors "$candidate" >/dev/null; } ||
                    { [[ "$require_scene" == 1 ]] && skyline_frame "$candidate" "$name"; }; } &&
                { [[ "$first" != Done ]] || grep -Eq '(^|[^0-9])2[[:space:]]*/[[:space:]]*2([^0-9]|$)' <<<"$found"; }; then
                cp "$candidate" "$out/$name.png"
                printf '%s: visible %s and %s\n' "$name" "$first" "$second" | tee -a "$out/checks.txt"
                return
            fi
        fi
        sleep 0.5
    done
    echo "$name: did not see '$first' and '$second'" >&2
    return 1
}

# The HUD can finish a frame before the camera's first 3D draw.
# Retry capture until the scene interior has meaningful pixel variation.
native_scene_colors() {
    local colors
    colors=$(convert "$1" -gravity Center -crop 70%x55%+0+0 +repage -format '%k' info:) || return 1
    [[ "$colors" =~ ^[0-9]+$ ]] && (( colors >= 64 )) || return 1
    printf '%s\n' "$colors"
}

# Separate detection of scene pixels from chrome and the scripted HUD marker.
skyline_frame() {
    local frame=$1 label=${2:-${1##*/}} counts
    counts=$(convert "$frame" -gravity Center -crop 92%x62%+0+0 +repage -depth 8 rgb:- |
        python3 -c '
import sys
pixels = iter(sys.stdin.buffer.read())
rgb = zip(pixels, pixels, pixels)
mint = amber = 0
for r, g, b in rgb:
    mint += g > 110 and g > r + 35 and b > r + 25 and g >= b
    amber += r > 135 and g > 80 and r > g + 15 and g > b + 40
print(mint, amber)
if mint < 25 or amber < 25:
    sys.exit(1)
') || { printf 'Skyline scene pixels not confirmed: %s (%s)\n' "$frame" "$counts" >&2; return 1; }
    printf 'Skyline scene pixels (pilot, beacon): %s (%s)\n' "$counts" "$label" | tee -a "$out/checks.txt"
}

skyline_jump() {
    local name=$1
    timeout 5s xdotool windowfocus --sync "$wid"
    capture "$name-ready" SKYLINE READY footer 1
    # The Rhai marker requires grounded -> upward velocity -> actual landing.
    space_down=1
    timeout 5s xdotool keydown space
    sleep 0.18
    timeout 5s xdotool keyup space
    space_down=0
    capture "$name-landed" SKYLINE LANDED footer
}

delay_cross() {
    local name=$1
    timeout 5s xdotool windowfocus --sync "$wid"
    capture "$name-signal" DELAY SIGNAL footer
    # Hold D through the real gate and the far collectible, not just the hint.
    d_down=1
    timeout 5s xdotool keydown d
    capture "$name-done" Done Restart delay-topbar
    timeout 5s xdotool keyup d
    d_down=0
}

sha256sum "$binary" >"$out/checks.txt"
title=WindowSmoke
if [[ -n "$fixture" ]]; then
    title=$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["title"])' "$fixture")
    [[ "$title" == Skyline || "$title" == Delay ]]
fi
project="$root/$title"
if [[ -n "$fixture" ]]; then
    mkdir "$project"
    sha256sum "$fixture" >>"$out/checks.txt"
    python3 - "$fixture" "$project/project.json" <<'PYFIX'
import json
import sys
from pathlib import Path
source, target = map(Path, sys.argv[1:])
project = json.loads(source.read_text(encoding="utf-8"))
scene, = project["scenes"]
# Old samples omit this serde default; normalize only the disposable copy.
for actor in scene["actors"]:
    actor.setdefault("model_animation_loop", True)
pilot, = (a for a in scene["actors"] if a["role"] == "Player")
assert pilot["name"] == "Pilot"
if project["title"] == "Skyline":
    assert scene["platform"]
    pilot["script"] = """
if state == 0 && grounded { state = 1; }
if state == 1 && vy > 1.0 { state = 2; }
if state == 2 && landed { state = 3; log = "SKYLINE LANDED"; }
if state == 1 { hint = "SKYLINE READY"; }
if state == 3 { hint = "SKYLINE LANDED"; }
""".strip()
else:
    assert project["title"] == "Delay"
    plate, = (a for a in scene["actors"] if a["name"] == "Switch")
    near, far = sorted((a for a in scene["actors"] if a["role"] == "Pickup"), key=lambda a: a["pos"][0])
    assert near["pos"][0] < plate["pos"][0] < 0 < far["pos"][0]
    # Start on the plate in this test only; timing and gate animation are stock.
    pilot["pos"] = [plate["pos"][0], pilot["pos"][1], plate["pos"][2]]
    near["pos"] = pilot["pos"][:]
    assert "timer + 0.000001 >= 2.0" in plate["script"] and "emit = true" in plate["script"]
    plate["script"] += '\nif state == 1 { hint = "DELAY SIGNAL"; }\n'
target.write_text(json.dumps(project, ensure_ascii=False), encoding="utf-8")
PYFIX
else
    "$binary" --demo "$project"
fi
cp "$project/project.json" "$root/before.json"
"$binary" --edit "$project" >"$out/editor.log" 2>&1 &
pid=$!
wid=$(window "^Bevy Editor.*$title")
xdotool windowfocus --sync "$wid"
capture 01-editor File Project
xdotool key F5
capture 02-f5 Pause Restart
case "$title" in
    Skyline) skyline_jump 02a-f5 ;;
    Delay) delay_cross 02a-f5 ;;
esac
xdotool key Escape
capture 03-escape File Project

# Save uses egui's frame-level modifier state. Keep Ctrl down across frames
# instead of submitting all four synthetic key events at once.
timeout 5s xdotool windowfocus --sync "$wid"
focus_id=$(xdotool getwindowfocus)
if [[ "$focus_id" != "$wid" ]]; then
    printf 'Ctrl+S: expected focus %s, observed %s\n' "$wid" "$focus_id" | tee -a "$out/checks.txt" >&2
    exit 1
fi
printf 'Ctrl+S: editor window %s has X11 focus\n' "$focus_id" | tee -a "$out/checks.txt"
# Force a stale mtime so a successful write is observable when bytes match.
touch -t 200001010000 "$project/project.json"
touch -t 200001010001 "$root/save-marker"
ctrl_down=1
xdotool keydown Control_L
sleep 0.5
xdotool key s
for _ in {1..40}; do
    [[ "$project/project.json" -nt "$root/save-marker" ]] && break
    kill -0 "$pid" 2>/dev/null || break
    sleep 0.25
done
xdotool keyup Control_L
ctrl_down=0
if [[ ! "$project/project.json" -nt "$root/save-marker" ]]; then
    echo 'Ctrl+S: project.json was not rewritten with editor focus' | tee -a "$out/checks.txt" >&2
    stat -c '%y %s %n' "$project/project.json" "$root/save-marker" >>"$out/checks.txt"
    exit 1
fi
"$binary" --check "$project" | tee -a "$out/checks.txt"
python3 - "$root/before.json" "$project/project.json" <<'PY'
import json
import sys
from pathlib import Path
before, after = (json.loads(Path(path).read_text(encoding="utf-8")) for path in sys.argv[1:])
assert before["scenes"] == after["scenes"], "F5/Escape/save changed the project scenes"
print("Scenes unchanged after F5/Escape and Ctrl+S")
PY
echo 'Ctrl+S updated project.json; scene data preserved' | tee -a "$out/checks.txt"
stop_game

"$binary" --edit "$project" >"$out/reopen.log" 2>&1 &
pid=$!
wid=$(window "^Bevy Editor.*$title")
capture 04-reopened File Project
stop_game

"$binary" --export "$project" "$root/Export"
mv "$project" "$root/MovedSource"
mv "$root/Export" "$root/RelocatedGame"
mkdir "$root/unrelated-cwd"
(cd "$root/unrelated-cwd" && exec "$root/RelocatedGame/Game") >"$out/exported-game.log" 2>&1 &
pid=$!
wid=$(window "^$title$")
capture 05-exported-game Restart Quit
case "$title" in
    Skyline) skyline_jump 05a-exported ;;
    Delay) delay_cross 05a-exported ;;
esac
if [[ -n "$fixture" ]]; then
    # Reading a game stage may overwrite the OCR crop; get a fresh header for Quit.
    if [[ "$title" == Delay ]]; then
        capture 05-exported-game Restart Quit delay-topbar
    else
        capture 05-exported-game Restart Quit
    fi
fi

click_quit() {
    local phase=${1:-05-exported-game} scale=${2:-2} quit_x quit_y quit_status
    # The captured header starts at the window origin; undo its OCR scaling.
    # Click the English test fixture's Quit label by OCR position.
    if ! read -r quit_x quit_y < <(
        tesseract "$root/header.png" stdout --psm 11 -l eng tsv 2>/dev/null |
            awk -F '\t' -v scale="$scale" '$1 == 5 && $9 > 0 && $10 > 0 {
                word = $12
                gsub(/^[^[:alnum:]]+|[^[:alnum:]]+$/, "", word)
                if (word == "Quit") {
                    x = int(($7 + $9 / 2) / scale)
                    y = int(($8 + $10 / 2) / scale)
                    count++
                }
            }
            END { if (count == 1) print x, y; else exit 1 }'
    ); then
        printf '%s: could not locate one Quit button\n' "$phase" | tee -a "$out/checks.txt" >&2
        exit 1
    fi
    timeout 5s xdotool windowfocus --sync "$wid"
    timeout 5s xdotool mousemove --window "$wid" "$quit_x" "$quit_y" click 1
    for _ in {1..60}; do
        kill -0 "$pid" 2>/dev/null || break
        sleep 0.25
    done
    if kill -0 "$pid" 2>/dev/null; then
        printf '%s: still running after clicking Quit\n' "$phase" | tee -a "$out/checks.txt" >&2
        exit 1
    fi
    quit_status=0
    wait "$pid" || quit_status=$?
    pid=
    if (( quit_status != 0 )); then
        printf '%s: Quit exited with status %s\n' "$phase" "$quit_status" |
            tee -a "$out/checks.txt" >&2
        exit 1
    fi
    printf '%s: clicked Quit; standalone process exited cleanly\n' "$phase" | tee -a "$out/checks.txt"
    rm -f -- "$out/last-frame.png"
}
click_quit

if [[ -n "${BEVY_SMOKE_NATIVE:-}" ]]; then
    [[ -z "$fixture" ]] || { echo 'Native smoke uses the default 3D demo' >&2; exit 2; }
    native=$(realpath "$BEVY_SMOKE_NATIVE")
    mkdir "$root/native launch"
    cp -a "$root/MovedSource/." "$root/native launch/"
    mv "$root/MovedSource" "$root/Archived editor source"
    marker='RILL_NATIVE_WINDOW_SMOKE: scene counter advanced'
    if grep -Fxq "$marker" "$out/exported-game.log"; then
        echo "Ordinary export unexpectedly ran the native plugin" >&2
        exit 1
    fi
    export RILL_NATIVE_WINDOW_SMOKE=1

    native_probe() {
        local phase=$1 executable=$2
        shift 2
        (cd "$root/unrelated-cwd" && exec "$executable" "$@") >"$out/$phase.log" 2>&1 &
        pid=$!
        wid=$(window "^$title$")
        capture "$phase" Restart Quit native-topbar native
        for _ in {1..40}; do
            grep -Fxq "$marker" "$out/$phase.log" && break
            kill -0 "$pid" 2>/dev/null || break
            sleep 0.25
        done
        [[ $(grep -Fxc "$marker" "$out/$phase.log") == 1 ]]
        # Exclude the header and look for a rendered scene, not only UI.
        local colors
        if ! colors=$(native_scene_colors "$out/$phase.png"); then
            echo "$phase: scene was not rendered" >&2
            exit 1
        fi
        printf '%s: native system advanced on an authored scene node; %s scene colors\n' \
            "$phase" "$colors" | tee -a "$out/checks.txt"
        click_quit "$phase" 3
    }

    native_probe 06-native-project "$native" "$root/native launch"
    "$native" --export "$root/native launch" "$root/NativeExport"
    cmp "$native" "$root/NativeExport/Game"
    mv "$root/native launch" "$root/Archived native source"
    mv "$root/NativeExport" "$root/Relocated native game"
    test ! -e "$root/native launch"
    test ! -e "$root/NativeExport"
    native_probe 07-native-exported "$root/Relocated native game/Game"
fi
