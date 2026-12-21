#!/usr/bin/env bash
set -euo pipefail
mkdir -p app-review-results/panel
openbox >app-review-results/panel/openbox.log 2>&1 & wm=$!
npm run dev >app-review-results/panel/vite.log 2>&1 & vite=$!
tauri-driver >app-review-results/panel/driver.log 2>&1 & driver=$!
trap 'kill "$driver" "$vite" "$wm" 2>/dev/null || true' EXIT
for i in $(seq 1 30); do if curl -fsS http://127.0.0.1:1420/ >/dev/null; then break; fi; sleep 1; done
node scripts/audit/panel-review.mjs
