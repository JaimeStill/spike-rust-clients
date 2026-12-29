#!/usr/bin/env bash
# The tests of a player on a real sound server, in a sandbox of their own: CI's night runs them, with the server's programs
# installed. In the suite each leaves itself out where one of those is missing; here that fails.
set -euo pipefail
# shellcheck source=scripts/check/workspaces.sh
source "$(dirname "$0")/workspaces.sh"
begin_left_out
cd native
cargo nextest run --locked --config-file ../.config/nextest.toml --no-fail-fast -p native-sound --test it -E 'test(/^pipewire::/)' "$@"
[ ! -s "$CHECK_LEFT_OUT" ]
