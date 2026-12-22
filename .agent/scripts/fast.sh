#!/usr/bin/env bash
# The check while working: each step of the full check, run on what its inputs changed in the work's diff against
# origin/main, and nothing else. touched.py says what changed:
# - a crate that changed: formatting, Clippy and its docs, and its tests and those of every crate that depends on it,
#   in either workspace; with --own, its own tests alone;
# - a test file alone, tests/NAME.rs: formatting, Clippy and the tests of that binary;
# - scripts, tasks and workflows: shellcheck, Python's parse, actionlint, on those that changed;
# - a manifest, a lock or a deny.toml: the deps step; what native-tokens builds: the web check; what bakeoff/egui-ios
#   builds: the iOS check.
# The private lint runs whole, since it takes under a second. The full check, `mise run check`, still runs once before
# a push, and CI runs it whole.
#
# usage: .agent/scripts/fast.sh [--own] [BASE]   BASE defaults to origin/main.
set -euo pipefail
kinds="crate|dependent"
if [ "${1:-}" = --own ]; then
  kinds=crate
  shift
fi
top=$(git rev-parse --show-toplevel)
cd "$top"
base=$(git merge-base "${1:-origin/main}" HEAD)
lock="$(git rev-parse --git-common-dir)/mikoshi-build.lock"
config="$top/.config/nextest.toml"
touched=$(python3 -I .agent/scripts/touched.py "$base")
field() { awk -v k="$1" '$1 == k { print $2 }' <<<"$touched"; }
has() { grep -qx "$1" <<<"$touched"; }
step() { echo "== $*" >&2; }

scripts/check/private.sh
mapfile -t shell < <(field shell)
mapfile -t python < <(field python)
if [ ${#shell[@]} -gt 0 ]; then
  step "shellcheck ${shell[*]}"
  shellcheck "${shell[@]}"
fi
if [ ${#python[@]} -gt 0 ]; then
  step "python parses ${python[*]}"
  python3 -c 'import ast, sys; [ast.parse(open(f).read(), f) for f in sys.argv[1:]]' "${python[@]}"
fi
if has workflows; then
  step actionlint
  actionlint
fi
if has deps; then
  step "deps, since a manifest, a lock or a deny.toml changed"
  timeout 600 flock "$lock" scripts/check/deps.sh
fi
if has wasm; then
  step "native-tokens for the web"
  (cd native && timeout 600 flock "$lock" cargo check -p native-tokens --target wasm32-unknown-unknown --locked)
fi
if has ios; then
  step "bakeoff/egui-ios for the iOS simulator"
  timeout 900 flock "$lock" cargo check --manifest-path bakeoff/egui-ios/Cargo.toml --target aarch64-apple-ios-sim --locked
fi
if grep -q '^other ' <<<"$touched"; then
  echo "check:fast: another bakeoff sample changed, which its own CI builds:" >&2
  sed -n 's/^other /  /p' <<<"$touched" >&2
fi

ran=0
for workspace in native mikoshi; do
  mapfile -t crates < <(awk -v w="$workspace" '$1 == "crate" && $2 == w { print "-p"; print $3 }' <<<"$touched")
  mapfile -t tests < <(awk -v w="$workspace" -v k="$kinds" '$1 ~ "^(" k ")$" && $2 == w { print "-p"; print $3 }' <<<"$touched")
  mapfile -t files < <(awk -v w="$workspace" '$1 == "testfile" && $2 == w { print $3, $4 }' <<<"$touched")
  [ ${#crates[@]} -gt 0 ] || [ ${#tests[@]} -gt 0 ] || [ ${#files[@]} -gt 0 ] || continue
  ran=1
  cd "$top/$workspace"
  if [ ${#crates[@]} -gt 0 ]; then
    step "$workspace: fmt, clippy and docs of ${crates[*]}"
    cargo fmt --check "${crates[@]}"
    timeout 1200 flock "$lock" cargo clippy --locked --all-targets "${crates[@]}" -- -D warnings
    timeout 600 flock "$lock" cargo doc --no-deps --locked "${crates[@]}"
  fi
  for file in "${files[@]}"; do
    read -r package name <<<"$file"
    step "$workspace: fmt, clippy and the tests of $package's tests/$name.rs"
    cargo fmt --check -p "$package"
    timeout 1200 flock "$lock" cargo clippy --locked -p "$package" --test "$name" -- -D warnings
    timeout 1800 flock "$lock" cargo nextest run --locked --config-file "$config" -p "$package" --test "$name"
  done
  if [ ${#tests[@]} -gt 0 ]; then
    step "$workspace: tests of ${tests[*]}"
    timeout 1800 flock "$lock" cargo nextest run --locked --config-file "$config" --no-tests=pass "${tests[@]}"
  fi
  cd "$top"
done
[ "$ran" -eq 1 ] || echo "check:fast: no crate changed against $base" >&2
