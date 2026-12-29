#!/bin/bash
# For Claude's cloud workspace (Linux): build the real app, open it on a virtual screen and take a picture of it.
#
#     tools/cloud-window.sh OUT.png [X,Y ...]
#
# Each X,Y is a click (window pixels, 1280x800) made before the picture. SUL is a Windows program: this shows the interface
# and the Rust side working together, and says nothing about Windows-only parts (finding games, Steam, the registry).
# First time in a new workspace (as root):
#     apt-get update && apt-get install -y --no-install-recommends \
#       libwebkit2gtk-4.1-dev librsvg2-dev libxdo-dev xvfb xauth imagemagick xdotool dbus-x11
set -euo pipefail
out=$(realpath -m "${1:?say where the picture goes, for example shot.png}"); shift
cd "$(dirname "$0")/.."
[ -d node_modules ] || npm ci
npm run ui:build
cargo build -p sul-tauri --locked --features tauri/custom-protocol

data=$(mktemp -d); touch "$data/portable.marker"
export SUL_APP_ROOT="$data" HOME="$data" DISPLAY=:77
# The picture is drawn without a graphics card, and the page engine's own sandbox cannot start as root in a container.
export LIBGL_ALWAYS_SOFTWARE=1 WEBKIT_DISABLE_COMPOSITING_MODE=1 WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS=1
Xvfb :77 -screen 0 1280x800x24 >/dev/null 2>&1 & screen=$!
trap 'pkill -P "${app:-0}" 2>/dev/null; kill "${app:-0}" "$screen" 2>/dev/null; rm -rf "$data"' EXIT
sleep 1
dbus-run-session -- target/debug/sul-tauri > "$data/log.txt" 2>&1 & app=$!
for _ in $(seq 60); do grep -q 'the interface is connected' "$data/log.txt" && break; sleep 0.5; done
grep -q 'the interface is connected' "$data/log.txt" || { cat "$data/log.txt"; echo 'SUL did not open'; exit 1; }
sleep 3
for spot in "$@"; do xdotool mousemove "${spot%,*}" "${spot#*,}" click 1; sleep 1; done
import -window root "$out"
echo "picture: $out"
