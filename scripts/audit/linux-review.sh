#!/usr/bin/env bash
set -euo pipefail
root="$(cd "$(dirname "$0")/../.." && pwd)"
binary="$root/src-tauri/target/debug/volt"
profile="$(dirname "$binary")/Volt-1.2-review"
output="$root/app-review-results"
mkdir -p "$output" "$profile"
server_pid=""
app_pid=""
display_pid=""
wm_pid=""
compositor_pid=""
probe_pid=""
cleanup() {
  for pid in "$probe_pid" "$app_pid" "$wm_pid" "$compositor_pid" "$display_pid" "$server_pid"; do
    if [ -n "$pid" ]; then kill "$pid" 2>/dev/null || true; wait "$pid" 2>/dev/null || true; fi
  done
}
trap cleanup EXIT

# The fixture is entirely synthetic and belongs to the dev executable.
cat >"$profile/settings.json" <<'JSON'
{"version":4,"language":"en","enabled":true,"shortcut_enabled":false,"startup":false,"show_internal_batteries":true,"tracked":["review:controller","review:headset","review:mouse","review:keyboard","review:offline"],"profiles":[{"id":"gaming","name":"General","style":1,"opacity":85,"controllers":false,"positions":{"group":{"monitor":"","x":{"near":16},"y":{"near":16}}}}]}
JSON
start_app() {
  local mode="$1"; shift
  rm -f "$profile/review-hud.json"
  "$binary" --app-review --review-hud-report --tray "$@" >"$output/$mode.log" 2>&1 &
  app_pid=$!
  for attempt in $(seq 1 60); do
    if [ -s "$profile/review-hud.json" ] && jq -e '.native_windows == 1 and .panel_open == false and .widgets[0].rows == 4' "$profile/review-hud.json" >/dev/null 2>&1; then
      cp "$profile/review-hud.json" "$output/$mode.json"
      return
    fi
    if ! kill -0 "$app_pid" 2>/dev/null; then cat "$output/$mode.log"; return 1; fi
    sleep 1
  done
  cat "$profile/review-hud.json" "$output/$mode.log" 2>/dev/null || true
  return 1
}
stop_app() {
  kill "$app_pid" 2>/dev/null || true
  wait "$app_pid" 2>/dev/null || true
  app_pid=""
}
mode="${1:?Pass x11, sway or weston}"
if [ "$mode" = x11 ]; then
  export DISPLAY=:97 GDK_BACKEND=x11
  Xvfb "$DISPLAY" -screen 0 1280x800x24 -nolisten tcp >"$output/xvfb.log" 2>&1 &
  display_pid=$!
  for i in $(seq 1 20); do if xdpyinfo >/dev/null 2>&1; then break; fi; sleep .5; done
  openbox >"$output/openbox.log" 2>&1 & wm_pid=$!
  picom --backend xrender --no-vsync >"$output/picom.log" 2>&1 & compositor_pid=$!
  sleep 2
  start_app x11
  jq -e '.capabilities.session == "x11" and .capabilities.floating and .capabilities.positioning and .capabilities.click_through' "$output/x11.json"
  HUD="$(xdotool search --onlyvisible --name '^Floating indicator$' | head -n1)"
  xwininfo -id "$HUD" >"$output/x11-window.txt"
  xprop -id "$HUD" WM_HINTS _NET_WM_STATE >"$output/x11-properties.txt"
  import -window "$HUD" "$output/x11-hud.png"
  grep -Eq 'Depth: +32' "$output/x11-window.txt"
  x="$(awk '/Absolute upper-left X:/ {print $NF}' "$output/x11-window.txt")"
  y="$(awk '/Absolute upper-left Y:/ {print $NF}' "$output/x11-window.txt")"
  test "$x" -eq 16
  test "$y" -eq 16
  stdbuf -oL xev -name 'Radar Click Probe' -geometry 640x400+0+0 -event button >"$output/x11-click-probe.txt" 2>&1 &
  probe_pid=$!
  for attempt in $(seq 1 25); do
    if xdotool search --onlyvisible --name '^Radar Click Probe
  stop_app
elif [ "$mode" = sway ]; then
  export XDG_RUNTIME_DIR="$(mktemp -d)" WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 WLR_RENDERER=pixman GDK_BACKEND=wayland
  chmod 700 "$XDG_RUNTIME_DIR"
  cat >"$output/sway.conf" <<'CONF'
output HEADLESS-1 resolution 1280x800
output * background #171a24 solid_color
seat seat0 hide_cursor 1000
CONF
  sway --config "$output/sway.conf" >"$output/sway.log" 2>&1 & compositor_pid=$!
  for i in $(seq 1 30); do
    socket="$(find "$XDG_RUNTIME_DIR" -maxdepth 1 -type s -name 'wayland-*' -print -quit)"
    if [ -n "$socket" ]; then export WAYLAND_DISPLAY="$(basename "$socket")"; break; fi
    sleep .5
  done
  test -n "${WAYLAND_DISPLAY:-}"
  start_app sway
  jq -e '.capabilities.session == "wayland" and .capabilities.layer_shell and .capabilities.floating and .capabilities.click_through' "$output/sway.json"
  grim "$output/sway-hud.png"
  SWAYSOCK="$(find "$XDG_RUNTIME_DIR" -maxdepth 1 -type s -name 'sway-ipc.*.sock' -print -quit)"
  export SWAYSOCK
  test -S "$SWAYSOCK"
  swo() { swaymsg -r "$@"; }
  swo create_output | jq -e '.[0].success'
  swo output HEADLESS-1 scale 1.5 | jq -e '.[0].success'
  for attempt in $(seq 1 20); do
    swo -t get_outputs >"$output/sway-outputs.json"
    if jq -e '([.[] | select(.active)] | length) >= 2 and any(.[]; .name == "HEADLESS-1" and .scale == 1.5)' "$output/sway-outputs.json"; then break; fi
    sleep .25
  done
  jq -e '([.[] | select(.active)] | length) >= 2 and any(.[]; .name == "HEADLESS-1" and .scale == 1.5)' "$output/sway-outputs.json"
  grim -o HEADLESS-1 "$output/sway-hud-scaled.png"
  swo output HEADLESS-2 disable | jq -e '.[0].success'
  swo -t get_outputs >"$output/sway-outputs-after-disable.json"
  jq -e 'all(.[]; .name != "HEADLESS-2" or (.active | not))' "$output/sway-outputs-after-disable.json"
  jq -e '.native_windows == 1 and .panel_open == false and .widgets[0].rows == 4' "$profile/review-hud.json"
  stop_app
elif [ "$mode" = weston ]; then
  export XDG_RUNTIME_DIR="$(mktemp -d)" GDK_BACKEND=wayland WAYLAND_DISPLAY=radar-wayland
  chmod 700 "$XDG_RUNTIME_DIR"
  export DISPLAY=:96
  Xvfb "$DISPLAY" -screen 0 1280x800x24 -nolisten tcp >"$output/weston-xvfb.log" 2>&1 &
  display_pid=$!
  for i in $(seq 1 20); do if xdpyinfo >/dev/null 2>&1; then break; fi; sleep .5; done
  weston --backend=x11-backend.so --socket="$WAYLAND_DISPLAY" --width=1280 --height=800 --idle-time=0 >"$output/weston-compositor.log" 2>&1 &
  compositor_pid=$!
  for i in $(seq 1 30); do if [ -S "$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY" ]; then break; fi; sleep .5; done
  test -S "$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY"
  start_app weston --review-compact
  jq -e '.capabilities.session == "wayland" and (.capabilities.layer_shell | not) and (.capabilities.floating | not) and .capabilities.compact and .compact' "$output/weston.json"
  stop_app
else
  echo "Unknown graphics environment: $mode" >&2
  exit 1
fi
 >/dev/null 2>&1; then break; fi
    sleep .2
  done
  xdotool mousemove --sync "$((x + 40))" "$((y + 40))" click 1
  for attempt in $(seq 1 10); do
    if grep -q 'ButtonPress event' "$output/x11-click-probe.txt"; then break; fi
    sleep .2
  done
  grep -q 'ButtonPress event' "$output/x11-click-probe.txt"
  stop_app
elif [ "$mode" = sway ]; then
  export XDG_RUNTIME_DIR="$(mktemp -d)" WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 WLR_RENDERER=pixman GDK_BACKEND=wayland
  chmod 700 "$XDG_RUNTIME_DIR"
  cat >"$output/sway.conf" <<'CONF'
output HEADLESS-1 resolution 1280x800
output * background #171a24 solid_color
seat seat0 hide_cursor 1000
CONF
  sway --config "$output/sway.conf" >"$output/sway.log" 2>&1 & compositor_pid=$!
  for i in $(seq 1 30); do
    socket="$(find "$XDG_RUNTIME_DIR" -maxdepth 1 -type s -name 'wayland-*' -print -quit)"
    if [ -n "$socket" ]; then export WAYLAND_DISPLAY="$(basename "$socket")"; break; fi
    sleep .5
  done
  test -n "${WAYLAND_DISPLAY:-}"
  start_app sway
  jq -e '.capabilities.session == "wayland" and .capabilities.layer_shell and .capabilities.floating and .capabilities.click_through' "$output/sway.json"
  grim "$output/sway-hud.png"
  stop_app
elif [ "$mode" = weston ]; then
  export XDG_RUNTIME_DIR="$(mktemp -d)" GDK_BACKEND=wayland WAYLAND_DISPLAY=radar-wayland
  chmod 700 "$XDG_RUNTIME_DIR"
  export DISPLAY=:96
  Xvfb "$DISPLAY" -screen 0 1280x800x24 -nolisten tcp >"$output/weston-xvfb.log" 2>&1 &
  display_pid=$!
  for i in $(seq 1 20); do if xdpyinfo >/dev/null 2>&1; then break; fi; sleep .5; done
  weston --backend=x11-backend.so --socket="$WAYLAND_DISPLAY" --width=1280 --height=800 --idle-time=0 >"$output/weston-compositor.log" 2>&1 &
  compositor_pid=$!
  for i in $(seq 1 30); do if [ -S "$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY" ]; then break; fi; sleep .5; done
  test -S "$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY"
  start_app weston --review-compact
  jq -e '.capabilities.session == "wayland" and (.capabilities.layer_shell | not) and (.capabilities.floating | not) and .capabilities.compact and .compact' "$output/weston.json"
  stop_app
else
  echo "Unknown graphics environment: $mode" >&2
  exit 1
fi
