#!/usr/bin/env bash
# The client's tests against this experiment's own Mikoshi and no other, one at a time, which the suite leaves out: they
# need it running. The first that fails ends the run. Each makes what it changes, and removes that again.
# See the modules `live` of mikoshi-domain, mikoshi-state and mikoshi-app.
#
# usage: scripts/live.sh [--agent] [ARGS...]   mise run live; ARGS go to nextest; a filter picks
#   among the tests that would run, and adds none.
#   --agent runs those that put a question to the service's agent too, the modules `live_*`. That is free only while the
#   agent's own machine answers, and nothing that the client is told says which did.
set -euo pipefail
cd "$(dirname "$0")/.."
profile=live
if [ "${1:-}" = --agent ]; then
  profile=live-agent
  shift
fi
scripts/stack.sh status >&2
# Without it a live test refuses to run (mikoshi-fixture's own.rs).
export MIKOSHI_LIVE=1
cd mikoshi
exec cargo nextest run --workspace --locked --config-file ../.config/nextest.toml --run-ignored only \
  --profile "$profile" "$@"
