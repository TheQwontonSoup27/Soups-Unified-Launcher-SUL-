#!/bin/bash
# For Claude's cloud workspace (Linux): build the real app, open it on a virtual screen and take a picture of it.
#
#     [MADE_UP=1] [MORE=300] tools/cloud-window.sh OUT.png [STEP ...]
#
# Steps are done before the picture, in window pixels (1280x800; the picture is twice as sharp): X,Y is a click, X,Y,5 turns the
# wheel five notches down there, X,Y,-5 up, and any other text is typed. After each step a picture is taken too (OUT-1.png, ...).
# With MADE_UP=1 SUL gets a made-up Steam with games, hours, pictures and crashes (tools/made-up-steam.mjs), and MORE adds that many
# games.
# SUL is a Windows program: this shows the interface and the Rust side working together, and says nothing about Windows-only parts
# (finding games, starting them, the registry). What the window looks like on Windows: the workflow "Speed", look-at-window.
# First time in a new workspace (as root):
#     apt-get update && apt-get install -y --no-install-recommends \
#       libwebkit2gtk-4.1-dev librsvg2-dev libxdo-dev xvfb xauth imagemagick xdotool dbus-x11
set -euo pipefail
out=$(realpath -m "${1:?say where the picture goes, for example shot.png}"); shift
cd "$(dirname "$0")/.."
[ -d node_modules ] || npm ci
npm run ui:build
touch src-tauri/src/lib.rs   # or Cargo would not notice a new page
cargo build -p sul-tauri --locked --features tauri/custom-protocol

data=$(mktemp -d); touch "$data/portable.marker"
if [ -n "${MADE_UP:-}" ]; then node tools/made-up-steam.mjs "$data" "${MORE:-0}"; export SUL_CRASH_NOTES="$data/crash-notes.txt"; fi
export SUL_APP_ROOT="$data" HOME="$data" ProgramFiles="$data" DISPLAY=:77 GDK_SCALE=2
# The picture is drawn without a graphics card, and the page engine's own sandbox cannot start as root in a container.
export LIBGL_ALWAYS_SOFTWARE=1 WEBKIT_DISABLE_COMPOSITING_MODE=1 WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS=1
Xvfb :77 -screen 0 2560x1600x24 >/dev/null 2>&1 & screen=$!
trap 'pkill -P "${app:-0}" 2>/dev/null; kill "${app:-0}" "$screen" 2>/dev/null; rm -rf "$data"' EXIT
sleep 1
dbus-run-session -- target/debug/sul-tauri > "$data/log.txt" 2>&1 & app=$!
for _ in $(seq 60); do grep -q 'the interface is connected' "$data/log.txt" && break; sleep 0.5; done
grep -q 'the interface is connected' "$data/log.txt" || { cat "$data/log.txt"; echo 'SUL did not open'; exit 1; }
sleep 3
n=0
for step in "$@"; do
  if [[ $step =~ ^([0-9]+),([0-9]+)(,(-?)([0-9]+))?$ ]]; then
    xdotool mousemove $((2 * BASH_REMATCH[1])) $((2 * BASH_REMATCH[2]))
    if [ -z "${BASH_REMATCH[3]}" ]; then xdotool click 1; else xdotool click --repeat "${BASH_REMATCH[5]}" "$([ -n "${BASH_REMATCH[4]}" ] && echo 4 || echo 5)"; fi
  else
    xdotool type --delay 20 "$step"
  fi
  sleep 1; n=$((n + 1)); import -window root "${out%.png}-$n.png"
done
import -window root "$out"
echo "picture: $out"
