#!/usr/bin/env bash
# The check's step for each workspace's dependencies: licenses, sources, advisories, and the bans that refuse a
# crossing between layers, in each workspace's deny.toml. Then four refusals cargo-deny can't make alone:
# - a normal dependency that crosses where only a test edge may: the app's bans again, without dev-dependencies and
#   without the wrappers marked `# test edge:`;
# - the toolkit depending on anything but accesskit, its consumer for the contract's reader, and native-controls;
# - a crate depending on an app, which cargo-deny can't ban, since it refuses a banned crate with no parent;
# - a platform crate reaching a crate of this repository outside native/, by a path a manifest writes;
# - a file in native/ naming mikoshi/ by a path, include!, #[path], or a link.
# A wrapper that no crate uses yet is allowed: each list names every crate its layer admits, not only today's.
set -euo pipefail
# shellcheck source=scripts/check/workspaces.sh
source "$(dirname "$0")/workspaces.sh"
mkdir -p .state/deny
each_workspace cargo deny --locked check -A unused-wrapper

# Only the app's graph: it holds every platform crate the app builds on and their normal dependencies, and in the
# platform's own graph a crate that only tests use has no parent left, which cargo-deny refuses.
echo "== mikoshi: the bans, on normal dependencies alone" >&2
sed '/# test edge:/d' mikoshi/deny.toml >.state/deny/mikoshi.toml
(cd mikoshi && cargo deny --locked --exclude-dev --config ../.state/deny/mikoshi.toml check -A unused-wrapper bans)

echo "== native: the toolkit's own dependencies, and nothing from outside native/" >&2
(cd native && cargo metadata --locked --format-version 1) | python3 -I -c '
import json, os, sys
graph = json.load(sys.stdin)
root = os.path.join(graph["workspace_root"], "")
failed = False
for package in graph["packages"]:
    # The phone samples are in the graph too, as members outside native/, which nothing in it may name.
    if package["manifest_path"].startswith(root):
        for path in sorted({d["path"] for d in package["dependencies"] if d.get("path")}):
            if not os.path.join(path, "").startswith(root):
                print("deps:", package["name"], "depends on", path, "outside native/", file=sys.stderr)
                failed = True
    if package["name"] == "native-toolkit":
        allowed = {"accesskit", "accesskit_consumer", "native-controls"}
        extra = sorted({d["name"] for d in package["dependencies"]} - allowed)
        if extra:
            print(f"deps: native-toolkit may depend on {sorted(allowed)} alone, not {extra}", file=sys.stderr)
            failed = True
sys.exit(1 if failed else 0)
'

echo "== mikoshi: nothing depends on an app" >&2
(cd mikoshi && cargo metadata --locked --format-version 1) | python3 -I -c '
import json, sys
apps = {"mikoshi-app", "mikoshi-preview"}
graph = json.load(sys.stdin)
found = [(p["name"], d["name"]) for p in graph["packages"] for d in p["dependencies"] if d["name"] in apps]
for package, app in found:
    print(f"deps: {package} depends on the app {app}, which only composes", file=sys.stderr)
sys.exit(1 if found else 0)
'

echo "== native: no file names mikoshi/" >&2
named=$(grep -rnIE '\.\./mikoshi|mikoshi/|include(_str|_bytes)?!\([^)]*mikoshi|#\[path[^]]*mikoshi' native || true)
links=$(find native -type l -lname '*mikoshi*')
if [ -n "$named$links" ]; then
  printf 'deps: a platform file names the app'"'"'s folder:\n%s\n%s\n' "$named" "$links" >&2
  exit 1
fi
