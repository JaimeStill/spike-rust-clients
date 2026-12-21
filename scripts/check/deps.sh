#!/usr/bin/env bash
# The check's step for each workspace's dependencies: licenses, sources, advisories, and the bans that refuse a
# crossing between layers, all in the one deny.toml at the top, which cargo-deny finds above each workspace. Then
# that the platform's graph holds no crate of this repository from outside native/, test edges included: its own
# table can't name an app crate, but a path written in a manifest could.
set -euo pipefail
# shellcheck source=scripts/check/workspaces.sh
source "$(dirname "$0")/workspaces.sh"
each_workspace cargo deny --locked check
(cd native && cargo metadata --locked --format-version 1) | python3 -I -c '
import json, os, sys
graph = json.load(sys.stdin)
root = os.path.join(graph["workspace_root"], "")
outside = sorted(p["manifest_path"] for p in graph["packages"] if p["source"] is None and not p["manifest_path"].startswith(root))
for path in outside:
    print(f"deps: the platform depends on {path}, outside native/", file=sys.stderr)
sys.exit(1 if outside else 0)
'
