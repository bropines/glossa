#!/usr/bin/env bash
# Exercise Glossa on a private compositor, even on machines running WSLg.
set -euo pipefail
bin=${1:?usage: wayland-smoke.sh path/to/glossa [OUT_DIR]}
out=${2:-target/screenshots/wayland}
runtime=$(mktemp -d)
export XDG_RUNTIME_DIR="$runtime" XDG_SESSION_TYPE=wayland WAYLAND_DISPLAY=glossa-test
export LIBGL_ALWAYS_SOFTWARE=1
unset DISPLAY WAYLAND_SOCKET
weston --no-config --backend=headless-backend.so --socket="$WAYLAND_DISPLAY" \
    --width=1600 --height=1000 --idle-time=0 > "$runtime/weston.log" 2>&1 &
pid=$!
cleanup() {
    kill "$pid" 2>/dev/null || true
    wait "$pid" || true
    rm -rf "$runtime"
}
trap cleanup EXIT
for _ in {1..100}; do
    [[ -S "$runtime/$WAYLAND_DISPLAY" ]] && break
    kill -0 "$pid" 2>/dev/null || break
    sleep 0.1
done
if [[ ! -S "$runtime/$WAYLAND_DISPLAY" ]]; then
    cat "$runtime/weston.log" >&2
    exit 1
fi
# A normal main window and a popup opening while the main window stays
# hidden exercise both the visible and coordinator-only startup paths.
for window in main popup; do
    GLOSSA_SMOKE_ONLY=$window dbus-run-session -- bash "$(dirname "$0")/screenshot-smoke.sh" "$bin" "$out"
done
