#!/usr/bin/env bash
# The check's step for the other targets that share the platform's crates. The web client is to resolve the same
# token sets, so the resolver builds for it; the iOS sample is checked so that a change to the toolkit's crates that
# breaks it is seen here; native-core is checked for the web too, so that a transport there can stand on it, and
# native-interface since a page is declared on any host. Android needs its NDK, and stays in its own workflow.
#
# Clippy runs for macOS and Windows as well, since what only one system compiles leaves something unused on another. In CI
# each lints itself.
#
# usage: scripts/check/targets.sh [CRATE...]   Crates of either workspace: only that lint, and on them alone.
set -euo pipefail
# shellcheck source=scripts/check/workspaces.sh
source "$(dirname "$0")/workspaces.sh"
crates=("$@")
stands() { [ ! -f "$1/Cargo.toml" ] || echo "$1"; }
for crate in "$@"; do
  [ -n "$(each_workspace stands "$crate" 2>/dev/null)" ] || { echo "targets: no workspace has a crate $crate" >&2; exit 2; }
done
# In the workspace at hand: all of it, or those of the crates named that stand in it.
lint() {
  local crate which=(--workspace)
  if [ "${#crates[@]}" -gt 0 ]; then
    which=()
    for crate in "${crates[@]}"; do [ -z "$(stands "$crate")" ] || which+=(-p "$crate"); done
    [ "${#which[@]}" -gt 0 ] || return 0
  fi
  cargo clippy --all-targets --locked --target "$target" "${which[@]}" -- -D warnings
}
if [ $# -eq 0 ]; then
  (cd native && cargo check -p native-tokens -p native-core -p native-picture -p native-interface --target wasm32-unknown-unknown --locked)
  cargo check --manifest-path bakeoff/egui-ios/Cargo.toml --target aarch64-apple-ios-sim --locked
  [ -z "${CI:-}" ] || { echo "targets: CI skips the lint for macOS and Windows here, since their own jobs lint"; exit 0; }
fi
[ $# -eq 0 ] || compgen -G "./*/$1" >/dev/null || { echo "targets: no workspace has a crate $1" >&2; exit 2; }
for target in aarch64-apple-darwin x86_64-pc-windows-msvc; do
  for tool in CC CXX AR; do export "${tool}_${target//-/_}=$PWD/scripts/check/no_c.sh"; done
  each_workspace lint
done
