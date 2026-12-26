#!/usr/bin/env bash
# Refuses a commit whose Cargo.lock, in native/ or in mikoshi/, isn't what its manifests ask for: every step of the check
# is --locked and would fail, after its wait. The push hook asks, once for each commit pushed. It asks of the commit and
# not of the folder, where a lock file may be updated and not committed. Where the crates' index isn't on this machine,
# or another cargo keeps this one waiting, it isn't known; that is said, and refuses nothing.
#
# usage: scripts/locks.sh COMMIT
set -euo pipefail
cd "$(dirname "$0")/.."
sha=$(git rev-parse --verify "${1:?locks takes a commit}^{commit}")
mkdir -p .agent/tmp
tree=$(mktemp -d "$PWD/.agent/tmp/locks.XXXXXX")
trap 'rm -rf "$tree"' EXIT
# Without mise's settings, which it wouldn't trust in a new folder.
git archive "$sha" . ':(exclude,glob)**/mise*.toml' | tar x -C "$tree"
failed=0
for workspace in native mikoshi; do
  [ -f "$tree/$workspace/Cargo.toml" ] || continue
  said=$(cd "$tree/$workspace" && timeout 60 cargo metadata --locked --offline --format-version 1 2>&1 >/dev/null) && continue
  code=$?
  case "$code $said" in
    # Where another cargo holds the package cache for long.
    "124 "*) echo "locks: whether $workspace/Cargo.lock is up to date isn't known, for cargo gave no answer in 60 seconds" >&2 ;;
    *"because --locked was passed"*)
      echo "locks: $workspace/Cargo.lock of ${sha:0:8} isn't up to date: run cargo metadata in $workspace/, and commit the lock file" >&2
      failed=1
      ;;
    *--offline*) echo "locks: whether $workspace/Cargo.lock is up to date isn't known, for this machine hasn't fetched its crates: $(head -n 1 <<<"$said")" >&2 ;;
    *)
      echo "locks: cargo can't read $workspace/ of ${sha:0:8}:"$'\n'"$said" >&2
      failed=1
      ;;
  esac
done
exit "$failed"
