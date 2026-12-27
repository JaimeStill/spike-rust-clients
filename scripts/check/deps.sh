#!/usr/bin/env bash
# The check's step for each workspace's dependencies: licenses, sources, advisories, and the bans that refuse a
# crossing between layers, in each workspace's deny.toml. Then the refusals cargo-deny can't make alone:
# - a normal dependency that crosses where only a test edge may: the app's bans again, without dev-dependencies and
#   without the wrappers marked `# test edge:`;
# - native-interface depending on anything; native-surface on anything but it, AccessKit with its consumer for what a
#   test hears, and url with Unicode's letter kinds, by which it reads a web address; native-interaction on anything but
#   the two; the view, the frame and the contract on anything but these and each other, upwards, and the frame on
#   native-interface, whose keys and kinds it has no say in;
#   native-design on anything but the surface, the tokens, and taffy, which works the layouts out;
# - native-surface naming more of native-interface than a press and ARIA's words (surface_names.py);
# - the rules of a window, native-interaction, naming a backend or what shows them (rules_names.py);
# - a crate of either workspace, other than native-contract, turning on the feature `contract` of the interaction, the
#   view or the frame, but for the view and the frame by that feature of their own; and an app shipped with it on;
# - the app shipped with the feature `testing` of any crate of this repository, which is what is made up;
# - a crate depending on an app, which cargo-deny can't ban, since it refuses a banned crate with no parent;
# - a platform crate reaching a crate of this repository outside native/, by a path a manifest writes;
# - a file in native/ naming mikoshi/ by a path, include!, #[path], or a link;
# - a build in which what opens a link would open a file too;
# - a JPEG's decoder built with other routines than decision 0011 says, for each system;
# - a sound file's reader built with its reader of ID3 tags;
# - an advisory on a crate that is patched here, which cargo-deny doesn't look for, since it comes from no registry.
# A wrapper that no crate uses yet is allowed: each list names every crate its layer admits, not only today's.
set -euo pipefail
# shellcheck source=scripts/check/workspaces.sh
source "$(dirname "$0")/workspaces.sh"
mkdir -p .state/deny
each_workspace cargo deny --locked check -A unused-wrapper

# By the advisories that cargo-deny has just fetched. One that is answered is named in the crate's PATCHED.md.
echo "== native: no advisory on a crate that is patched here" >&2
advisories=("${CARGO_HOME:-$HOME/.cargo}"/advisory-dbs/*/crates)
if [ ! -d "${advisories[0]}" ]; then
  echo "deps: cargo-deny's advisories aren't where they were: ${advisories[0]}" >&2
  exit 1
fi
for patched in native/patched/*/; do
  for advisory in "${advisories[@]/%//$(basename "$patched")}"/*.md; do
    id=$(basename "$advisory" .md)
    if [ -e "$advisory" ] && ! grep -qw "$id" "$patched/PATCHED.md"; then
      echo "deps: $id is on $(basename "$patched"), which is patched here: mend it, and say so in its PATCHED.md" >&2
      exit 1
    fi
  done
done

# Only the app's graph: it holds every platform crate the app builds on and their normal dependencies, and in the
# platform's own graph a crate that only tests use has no parent left, which cargo-deny refuses.
echo "== mikoshi: the bans, on normal dependencies alone" >&2
sed '/# test edge:/d' mikoshi/deny.toml >.state/deny/mikoshi.toml
(cd mikoshi && cargo deny --locked --exclude-dev --config ../.state/deny/mikoshi.toml check -A unused-wrapper bans)

# What a person starts. Nothing depends on one, and each is built as it ships by its own name, `-p`: a build of the whole
# workspace beside its tests has the contract's doors open in it.
apps=(mikoshi-app mikoshi-preview)

echo "== native: the interface's, the surface's, the interaction's, the design's, the view's, the frame's and the contract's own dependencies, and nothing from outside native/" >&2
(cd native && cargo metadata --locked --format-version 1) | python3 -I -c '
import json, os, sys
graph = json.load(sys.stdin)
root = os.path.join(graph["workspace_root"], "")
alone = {
    "native-interface": set(),
    "native-surface": {"accesskit", "accesskit_consumer", "icu_properties", "native-interface", "url"},
    "native-design": {"native-surface", "native-tokens", "taffy"},
    "native-interaction": {"native-interface", "native-surface"},
    "native-view": {"native-interaction", "native-interface", "native-surface"},
    "native-frame": {"native-interaction", "native-surface", "native-view"},
    "native-contract": {"native-frame", "native-interaction", "native-interface", "native-surface", "native-view"},
}
failed = False
for package in graph["packages"]:
    # The phone samples are in the graph too, as members outside native/, which nothing in it may name.
    if package["manifest_path"].startswith(root):
        for path in sorted({d["path"] for d in package["dependencies"] if d.get("path")}):
            if not os.path.join(path, "").startswith(root):
                print("deps:", package["name"], "depends on", path, "outside native/", file=sys.stderr)
                failed = True
    if package["name"] in alone:
        allowed = alone[package["name"]]
        extra = sorted({d["name"] for d in package["dependencies"]} - allowed)
        if extra:
            name = package["name"]
            print(f"deps: {name} may depend on {sorted(allowed)} alone, not {extra}", file=sys.stderr)
            failed = True
    read = {"native-surface": "native-interface", "native-interaction": "native-surface"}.get(package["name"])
    for renamed in [d["rename"] for d in package["dependencies"] if d["name"] == read and d["rename"]]:
        print("deps:", package["name"], "calls", read, renamed, "which its names are not read by", file=sys.stderr)
        failed = True
sys.exit(1 if failed else 0)
'

# A build that includes the contract has these open in every crate of it, since features unify; no other may ask for them.
echo "== both: the doors that are for the contract alone" >&2
for workspace in native mikoshi; do
  (cd "$workspace" && cargo metadata --locked --format-version 1) | python3 -I -c '
import json, sys
doors = {"native-frame", "native-interaction", "native-view"}
failed = False
for package in json.load(sys.stdin)["packages"]:
    if package["name"] == "native-contract":
        continue
    behind = [d for d in package["dependencies"] if d["name"] in doors]
    opened = {d["name"] for d in behind if "contract" in d["features"]}
    # A feature of its own can ask too, by what the dependency is called there.
    keys = {(d["rename"] or d["name"]) + mark for d in behind for mark in ("/contract", "?/contract")}
    # The view and the frame pass on their own feature of that name, and by no other.
    passes = {"contract"} if package["name"] in ("native-frame", "native-view") else set()
    opened |= {it for name, its in package["features"].items() if name not in passes for it in its if it in keys}
    if opened:
        print("deps:", package["name"], "opens what is for the contract alone:", sorted(opened), file=sys.stderr)
        failed = True
sys.exit(1 if failed else 0)
'
done

# What is declared may be right and what is shipped still be open, by a crate that a program needs for its tests alone.
echo "== mikoshi: no program is shipped with those doors open" >&2
for app in "${apps[@]}"; do
  for door in native-frame native-interaction native-view; do
    # A door that isn't in the program's graph fails too, as cargo's own error: then this list is to be mended.
    found=$(cd mikoshi && cargo tree --locked --package "$app" --target all --edges normal,build \
      --invert "$door" --depth 0 --prefix none --format '{f}')
    if [[ ",$found," == *,contract,* ]]; then
      echo "deps: $app is built with $door's feature contract, which is for tests alone" >&2
      exit 1
    fi
  done
done

# A feature `testing` puts in what is made up, such as a player that plays nothing. The preview is made of that; the app that a
# person is given has none of it. By that name in every crate of this repository, so that a new one is held to it too.
# This holds for a build of `-p mikoshi-app` alone. One of the whole workspace has the preview's features in the app's crates
# as well, so nothing is shipped from that.
echo "== mikoshi: the app is shipped with no feature testing" >&2
tree=$(cd mikoshi && cargo tree --locked --package mikoshi-app --target all --edges normal,build --prefix none \
  --format '{p}|{f}')
found=$(grep -E '^(native|mikoshi)-.*\|([^ ]*,)?testing(,| |$)' <<<"$tree" | sed 's/ .*//' | sort -u || true)
if [ -n "$found" ]; then
  printf 'deps: mikoshi-app is built with the feature testing, which is for tests and the preview alone, of:\n%s\n' "$found" >&2
  exit 1
fi

echo "== native: the surface knows no page" >&2
python3 -I scripts/check/surface_names.py native/native-surface/src

echo "== native: the rules of a window name no backend and nothing that shows them" >&2
python3 -I scripts/check/rules_names.py native/native-interaction/src

echo "== mikoshi: nothing depends on an app" >&2
(cd mikoshi && cargo metadata --locked --format-version 1) | python3 -I -c '
import json, sys
apps = set(sys.argv[1:])
graph = json.load(sys.stdin)
found = [(p["name"], d["name"]) for p in graph["packages"] for d in p["dependencies"] if d["name"] in apps]
for package, app in found:
    print(f"deps: {package} depends on the app {app}, which only composes", file=sys.stderr)
sys.exit(1 if found else 0)
' "${apps[@]}"

echo "== native: no file names mikoshi/" >&2
named=$(grep -rnIE '\.\./mikoshi|mikoshi/|include(_str|_bytes)?!\([^)]*mikoshi|#\[path[^]]*mikoshi' native || true)
links=$(find native -type l -lname '*mikoshi*')
if [ -n "$named$links" ]; then
  printf 'deps: a platform file names the app'"'"'s folder:\n%s\n%s\n' "$named" "$links" >&2
  exit 1
fi

# eframe opens a link with webbrowser, which takes what it can't read as an address for a file and opens that, unless
# `hardened` is on. native-egui turns it on for the version it names; an update of eframe could bring another, without.
echo "== mikoshi: what opens a link refuses all but http and https" >&2
(cd mikoshi && cargo metadata --locked --format-version 1) | python3 -I -c '
import json, sys
graph = json.load(sys.stdin)
names = {p["id"]: p["name"] + " " + p["version"] for p in graph["packages"] if p["name"] == "webbrowser"}
found = {names[n["id"]]: "hardened" in n["features"] for n in graph["resolve"]["nodes"] if n["id"] in names}
if not found:
    print("deps: webbrowser is gone: say here what opens a link now, and what it refuses", file=sys.stderr)
for name in sorted(name for name, is_hardened in found.items() if not is_hardened):
    print("deps:", name, "is built without its feature hardened, and would open a file", file=sys.stderr)
sys.exit(0 if found and all(found.values()) else 1)
'

# zune-jpeg's features x86 and neon build its routines of unsafe code, which native-picture never calls (decision 0011).
# hayro turns them on for every system: native-pdf runs them in a process of its own (decision 0016). On macOS arboard
# asks for the rest too, by tiff, since egui-winit asks for its pictures. This holds what is built for each system; that
# no picture is read by them, native-picture asserts in its own tests.
echo "== both: which routines a JPEG's decoder is built with, for each system" >&2
for workspace in native mikoshi; do
  for target in x86_64-unknown-linux-gnu x86_64-pc-windows-msvc aarch64-linux-android aarch64-apple-ios \
    aarch64-apple-darwin; do
    expected=neon,std,x86
    [ "$target" != aarch64-apple-darwin ] || expected=default,neon,std,x86
    # What only tests use isn't in what is shipped, and theirs has them all, by the encoder of native-picture's.
    found=$(cd "$workspace" && cargo tree --locked --workspace --target "$target" --edges normal,build \
      --invert zune-jpeg --depth 0 --prefix none --format '{f}')
    if [ "$found" != "$expected" ]; then
      echo "deps: $workspace on $target builds zune-jpeg with '$found', where decision 0011 says '$expected'" >&2
      exit 1
    fi
  done
done

# symphonia's reader of ID3 tags follows chapters in chapters without an end: a full stack ends the app, and nothing catches
# that (decision 0012). Its `aiff` would turn it on too.
echo "== both: what reads a sound file reads no ID3" >&2
for workspace in native mikoshi; do
  # On its own, so that its failure ends the check: grep's is that nothing was found.
  tree=$(cd "$workspace" && cargo tree --locked --workspace --target all --edges normal,build,dev --prefix none \
    --format '{p} {f}')
  found=$(grep -E '^symphonia-metadata .*[ ,]id3v2(,| |$)' <<<"$tree" | sort -u || true)
  if [ -n "$found" ]; then
    printf 'deps: %s builds symphonia with its reader of ID3 tags:\n%s\n' "$workspace" "$found" >&2
    exit 1
  fi
done

# On Linux sound goes to the person's sound server over its socket, and a system without ALSA's library still starts the
# app (decision 0012). cpal, which is for macOS and Windows, would link it.
echo "== both: no ALSA in what is built for Linux" >&2
for workspace in native mikoshi; do
  tree=$(cd "$workspace" && cargo tree --locked --workspace --target x86_64-unknown-linux-gnu --edges normal,build,dev \
    --prefix none --format '{p}')
  found=$(grep -E '^(alsa|alsa-sys|cpal) ' <<<"$tree" | sort -u || true)
  if [ -n "$found" ]; then
    printf 'deps: %s builds for Linux what links ALSA:\n%s\n' "$workspace" "$found" >&2
    exit 1
  fi
done
