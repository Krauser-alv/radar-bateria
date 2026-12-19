#!/usr/bin/env bash
set -euo pipefail

export DBUS_SYSTEM_BUS_ADDRESS="$DBUS_SESSION_BUS_ADDRESS"
export GDK_BACKEND=x11
out="$PWD/audit-screenshots"
mkdir -p "$out"
openbox >"$out/openbox.log" 2>&1 &
wm=$!
npm run dev -- --host 127.0.0.1 --strictPort >"$out/vite.log" 2>&1 &
vite=$!
/usr/bin/python3 scripts/audit/upower-fixture.py >"$out/upower.log" 2>&1 &
upower=$!
tauri-driver >"$out/webdriver.log" 2>&1 &
driver=$!
trap 'kill "$driver" "$upower" "$vite" "$wm" 2>/dev/null || true' EXIT

for i in {1..60}; do
  if curl --silent --fail http://127.0.0.1:1420/ >/dev/null &&
     dbus-send --session --print-reply --dest=org.freedesktop.UPower /org/freedesktop/UPower org.freedesktop.UPower.EnumerateDevices >/dev/null 2>&1; then
    break
  fi
  sleep 1
done

pkg-config --modversion webkit2gtk-4.1 gtk+-3.0 >"$out/runtime-versions.txt"
for size in 1366x768 1920x1080 640x600; do
  fixture="$(mktemp -d)"
  cp "$PWD/src-tauri/target/debug/volt" "$fixture/volt"
  node scripts/audit/visual.mjs prepare - "$fixture/volt" "$out/$size"
  node scripts/audit/visual.mjs webkitgtk http://127.0.0.1:4444 "$fixture/volt" "$out/$size" "${size%x*}" "${size#*x}"
  # Reset the simulated topology before the next native instance.
  kill "$upower"
  wait "$upower" || true
  /usr/bin/python3 scripts/audit/upower-fixture.py >>"$out/upower.log" 2>&1 &
  upower=$!
  sleep 1
done
