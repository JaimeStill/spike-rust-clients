#!/usr/bin/env bash
# The check's step for the other targets that share the platform's crates. The web client is to resolve the same
# token sets, so the resolver builds for it; the iOS sample is checked so that a change to the toolkit's crates that
# breaks it is seen here; native-core is checked for the web too, so that a transport there can stand on it, and
# native-interface since a page is declared on any host. Android needs its NDK, and stays in its own workflow.
set -euo pipefail
# shellcheck source=scripts/check/workspaces.sh
source "$(dirname "$0")/workspaces.sh"
(cd native && cargo check -p native-tokens -p native-core -p native-picture -p native-interface --target wasm32-unknown-unknown --locked)
cargo check --manifest-path bakeoff/egui-ios/Cargo.toml --target aarch64-apple-ios-sim --locked
