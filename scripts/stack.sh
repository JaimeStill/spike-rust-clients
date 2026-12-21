#!/usr/bin/env bash
# Runs the experiment's own Mikoshi: its stack and service, from the clones in .agent/repos, on
# ports and volumes no other project uses.
# See context/README.md
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
repo="$root/.agent/repos/capstone-mikoshi"
state="$root/.state/stack"
pidfile="$state/mikoshi.pid"
mkdir -p "$state" "$root/.agent/tmp"

export TMPDIR="$root/.agent/tmp"
export COMPOSE_PROJECT_NAME=spike-rust-clients
export POSTGRES_PORT=15440 SEAWEEDFS_PORT=18336 NATS_PORT=14228 BUNREI_PORT=18082
export MIKOSHI_SERVER_PORT=18080
export MIKOSHI_DATABASE_PORT="$POSTGRES_PORT"
export MIKOSHI_STORAGE_ENDPOINT="http://127.0.0.1:$SEAWEEDFS_PORT"
export MIKOSHI_NATS_URL="nats://127.0.0.1:$NATS_PORT"
export MIKOSHI_INGEST_NATS_QUEUE_URL="$MIKOSHI_NATS_URL"
export MIKOSHI_BUNREI_NATS_URL="$MIKOSHI_NATS_URL"
export MIKOSHI_BUNREI_BASE_URL="http://127.0.0.1:$BUNREI_PORT/api"
export MIKOSHI_URL="http://127.0.0.1:$MIKOSHI_SERVER_PORT"

ready() { curl -fsS -m 3 "$MIKOSHI_URL/readyz" 2>/dev/null; }

running() {
  [ -s "$pidfile" ] && [ "$(readlink "/proc/$(cat "$pidfile")/exe" 2>/dev/null)" = "$repo/bin/server" ]
}

case "${1:-}" in
  up)
    [ -f "$repo/secrets.json" ] || cp "$repo/secrets.example.json" "$repo/secrets.json"
    mise -C "$repo" run stack:up
    mise -C "$repo" run client:build
    mise -C "$repo" run build
    if ! running; then
      # shellcheck disable=SC2016 # the inner shell expands the token, which is never printed
      (
        cd "$repo"
        exec setsid mise exec -- fnox exec -- bash -c '
        export MIKOSHI_EMBEDDING_TOKEN="$AI_GATEWAY_TOKEN" MIKOSHI_AGENT_TOKEN="$AI_GATEWAY_TOKEN"
        echo "$$" >"$1"
        exec ./bin/server' server "$pidfile"
      ) >"$state/mikoshi.log" 2>&1 </dev/null &
    fi
    for _ in $(seq 60); do
      if ready >/dev/null; then
        echo "ready at $MIKOSHI_URL"
        exit 0
      fi
      sleep 1
    done
    echo "stack: not ready; see .state/stack/mikoshi.log" >&2
    exit 1
    ;;
  load)
    mise -C "$repo" run dataset -- source fetch
    mise -C "$repo" run dataset -- tree load
    ;;
  down)
    if running; then kill "$(cat "$pidfile")"; fi
    rm -f "$pidfile"
    mise -C "$repo" run stack:down
    ;;
  status)
    ready || { echo "not ready at $MIKOSHI_URL" >&2; exit 1; }
    ;;
  *)
    echo "usage: scripts/stack.sh up | load | down | status" >&2
    exit 2
    ;;
esac
