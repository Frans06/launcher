#!/usr/bin/env bash
# Starts the Worker (port 8787), the frontend dev server (port 3000) and the tray app.
# Ctrl-C, or the exit of any one process, stops all three.
set -euo pipefail
cd "$(dirname "$0")/.."

if [ ! -f crates/server/.dev.vars ]; then
  echo "crates/server/.dev.vars is missing. Run 'just setup' first." >&2
  exit 1
fi

for port in 8787 3000; do
  if lsof -nP -iTCP:$port -sTCP:LISTEN >/dev/null 2>&1; then
    echo "port $port is in use:" >&2
    lsof -nP -iTCP:$port -sTCP:LISTEN >&2
    echo "stop that process, then run 'just dev' again." >&2
    exit 1
  fi
done

trap 'trap - EXIT INT TERM; kill 0 2>/dev/null' EXIT INT TERM

wait_for() { # wait_for <url> <name>
  for _ in $(seq 1 300); do
    curl -fsS -o /dev/null "$1" 2>/dev/null && return 0
    sleep 1
  done
  echo "$2 did not start at $1" >&2
  exit 1
}

(cd crates/server && npx wrangler dev 2>&1 | sed -u 's/^/[server] /') &
(cd crates/app/ui && bun run dev 2>&1 | sed -u 's/^/[ui]     /') &

wait_for http://127.0.0.1:8787/health server
wait_for http://localhost:3000 ui

(cargo run -p luncher-app 2>&1 | sed -u 's/^/[app]    /') &

# Stop when any one process exits (portable to the bash 3.2 that macOS ships).
while [ "$(jobs -rp | wc -l)" -eq 3 ]; do sleep 1; done
echo "one process stopped; stopping the others" >&2
