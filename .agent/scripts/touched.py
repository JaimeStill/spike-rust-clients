"""Says what the work's diff against a base touches, for the checks that run on that alone.

usage: python3 -I .agent/scripts/touched.py BASE

The diff is the work as it stands, with what isn't committed yet and new files not ignored, against BASE. Each line it
prints is one of:
  crate WORKSPACE PACKAGE      a package of the workspace whose own files changed
  test WORKSPACE PACKAGE       a package whose tests run: one that changed, or one that depends on one that did,
                               normally or for its tests alone, in this workspace or across from the other
  scripts                      a script, a task or a workflow changed
  deps                         a manifest, a lock or a deny.toml changed
  other PATH                   a file of a sample in bakeoff/, which no fast check covers
A change to what both workspaces build with (the toolchain, .cargo/, nextest's settings) or to a workspace's own
manifest or lock makes every package of the workspaces it reaches a crate and a test.
"""

import json
import os
import subprocess
import sys

WORKSPACES = ("native", "mikoshi")
EVERYWHERE = ("mise.toml", ".cargo/", ".config/nextest.toml", "rust-toolchain")
SCRIPTED = ("scripts/", "mise-tasks/", ".agent/scripts/", ".agent/mise-tasks/", ".github/")


def git(*args):
    return subprocess.run(["git", *args], check=True, capture_output=True, text=True).stdout.splitlines()


def metadata(workspace):
    out = subprocess.run(
        ["cargo", "metadata", "--locked", "--format-version", "1"],
        cwd=workspace,
        check=True,
        capture_output=True,
        text=True,
    ).stdout
    return json.loads(out)


def main():
    base = sys.argv[1]
    os.chdir(git("rev-parse", "--show-toplevel")[0])
    paths = sorted(set(git("diff", "--name-only", base)) | set(git("ls-files", "--others", "--exclude-standard")))

    changed = {workspace: set() for workspace in WORKSPACES}
    whole = set()
    flags = set()
    for path in paths:
        top, _, rest = path.partition("/")
        if path.startswith(EVERYWHERE):
            whole.update(WORKSPACES)
        if path.startswith(SCRIPTED):
            flags.add("scripts")
        if path.endswith(("Cargo.toml", "Cargo.lock", "deny.toml")):
            flags.add("deps")
        if top in WORKSPACES:
            folder = rest.partition("/")[0]
            if rest in ("Cargo.toml", "Cargo.lock"):
                whole.add(top)
            elif os.path.isfile(os.path.join(top, folder, "Cargo.toml")):
                changed[top].add(os.path.join(top, folder))
        elif top == "bakeoff":
            print("other", path)
    for flag in sorted(flags):
        print(flag)

    # A package is known by its folder, from the top, since the same package is a member of one workspace and a
    # dependency of the other.
    top = os.getcwd()
    seeds = set().union(*changed.values())
    for workspace in WORKSPACES:
        graph = metadata(workspace)
        folder = {p["id"]: os.path.relpath(os.path.dirname(p["manifest_path"]), top) for p in graph["packages"]}
        name = {p["id"]: p["name"] for p in graph["packages"]}
        members = set(graph["workspace_members"])
        if workspace in whole:
            for member in sorted(members, key=name.get):
                print("crate", workspace, name[member])
                print("test", workspace, name[member])
            continue
        dependents = {}
        for node in graph["resolve"]["nodes"]:
            for dep in node["deps"]:
                dependents.setdefault(dep["pkg"], set()).add(node["id"])
        reached = [p for p in folder if folder[p] in seeds]
        seen = set(reached)
        while reached:
            for dependent in dependents.get(reached.pop(), ()):
                if dependent not in seen:
                    seen.add(dependent)
                    reached.append(dependent)
        for member in sorted(members, key=name.get):
            if folder[member] in changed[workspace]:
                print("crate", workspace, name[member])
            if member in seen:
                print("test", workspace, name[member])


main()
