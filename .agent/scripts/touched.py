"""Says what the work's diff against a base touches, so that each check runs on what its inputs changed and no more.

usage: python3 -I .agent/scripts/touched.py BASE

The diff is the work as it stands, with what isn't committed yet and new files not ignored, against BASE. A package is
known by its folder, since one workspace's member is the other's dependency; the graphs come from `cargo metadata`.
Each line it prints is one of:
  crate WORKSPACE PACKAGE           a package whose own files changed, other than its tests/ alone
  testfile WORKSPACE PACKAGE NAME   tests/NAME.rs changed, and nothing else of its package: that binary alone
  dependent WORKSPACE PACKAGE       a package that didn't change but depends on one that did, normally or for its
                                    tests alone, in this workspace or across from the other
  shell PATH | python PATH          a script that changed and still exists
  workflows                         a workflow changed: actionlint
  deps                              a manifest, a lock or a deny.toml changed: cargo deny and the bans
  wasm                              what native-tokens builds changed: its check for the web
  ios                               what bakeoff/egui-ios builds changed: its check for the iOS simulator
  other PATH                        a file of another bakeoff/ sample, which only its own CI builds
A change to what both workspaces build with (the toolchain, .cargo/, nextest's settings) or to a workspace's own
manifest or lock makes every member of the workspaces it reaches a crate.
"""

import json
import os
import re
import subprocess
import sys

WORKSPACES = ("native", "mikoshi")
EVERYWHERE = ("mise.toml", ".cargo/", ".config/nextest.toml", "rust-toolchain")
SHELL = re.compile(r"^(scripts/[^/]+\.sh|scripts/check/[^/]+\.sh|scripts/hooks/[^/]+|(\.agent/)?mise-tasks/.+|\.agent/scripts/[^/]+\.sh)$")
PYTHON = re.compile(r"^(\.agent/scripts/(tokens/)?[^/]+\.py|native/native-tokens/tools/[^/]+\.py)$")
TEST_FILE = re.compile(r"^tests/([^/]+)\.rs$")


def git(*args):
    return subprocess.run(["git", *args], check=True, capture_output=True, text=True).stdout.splitlines()


class Graph:
    """The packages one manifest builds, by `cargo metadata`, with the edges both ways."""

    def __init__(self, manifest_dir, top):
        graph = json.loads(
            subprocess.run(
                ["cargo", "metadata", "--locked", "--format-version", "1"],
                cwd=manifest_dir,
                check=True,
                capture_output=True,
                text=True,
            ).stdout
        )
        local = [p for p in graph["packages"] if p["source"] is None]
        self.folder = {p["id"]: os.path.relpath(os.path.dirname(p["manifest_path"]), top) for p in local}
        self.name = {p["id"]: p["name"] for p in graph["packages"]}
        self.members = sorted(graph["workspace_members"], key=self.name.get)
        self.deps = {node["id"]: {dep["pkg"] for dep in node["deps"]} for node in graph["resolve"]["nodes"]}
        self.dependents = {}
        for node, deps in self.deps.items():
            for dep in deps:
                self.dependents.setdefault(dep, set()).add(node)

    @staticmethod
    def walk(start, edges):
        seen, left = set(start), list(start)
        while left:
            for nxt in edges.get(left.pop(), ()):
                if nxt not in seen:
                    seen.add(nxt)
                    left.append(nxt)
        return seen

    def folders(self, root=None):
        """The local packages' folders: all of them, or those `root` is built from."""
        ids = self.walk([i for i, n in self.name.items() if n == root], self.deps) if root else self.folder
        return {self.folder[i] for i in ids if i in self.folder}


def main():
    base = sys.argv[1]
    os.chdir(git("rev-parse", "--show-toplevel")[0])
    top = os.getcwd()
    paths = sorted(set(git("diff", "--name-only", base)) | set(git("ls-files", "--others", "--exclude-standard")))

    whole, crates, tests, flags = set(), set(), {}, set()
    for path in paths:
        parts = path.split("/")
        if path.startswith(EVERYWHERE):
            whole.update(WORKSPACES)
        if SHELL.match(path) and os.path.isfile(path):
            print("shell", path)
        if PYTHON.match(path) and os.path.isfile(path):
            print("python", path)
        if path.startswith(".github/workflows/"):
            flags.add("workflows")
        if parts[-1] in ("Cargo.toml", "Cargo.lock", "deny.toml"):
            flags.add("deps")
        if parts[0] in WORKSPACES:
            if len(parts) == 2 and parts[1] in ("Cargo.toml", "Cargo.lock"):
                whole.add(parts[0])
            elif len(parts) > 2 and os.path.isfile(os.path.join(parts[0], parts[1], "Cargo.toml")):
                folder = os.path.join(parts[0], parts[1])
                test = TEST_FILE.match("/".join(parts[2:]))
                if test:
                    tests.setdefault(folder, set()).add(test.group(1))
                else:
                    crates.add(folder)
        elif parts[0] == "bakeoff" and len(parts) > 1 and parts[1] == "egui-ios":
            flags.add("ios")
        elif parts[0] == "bakeoff":
            print("other", path)

    graphs = {workspace: Graph(workspace, top) for workspace in WORKSPACES}
    if "native" in whole or crates & graphs["native"].folders("native-tokens"):
        flags.add("wasm")
    if "native" in whole or crates & Graph("bakeoff/egui-ios", top).folders():
        flags.add("ios")
    for flag in sorted(flags):
        print(flag)

    for workspace, graph in graphs.items():
        if workspace in whole:
            for member in graph.members:
                print("crate", workspace, graph.name[member])
            continue
        reached = graph.walk([i for i in graph.folder if graph.folder[i] in crates], graph.dependents)
        for member in graph.members:
            folder = graph.folder[member]
            if folder in crates:
                print("crate", workspace, graph.name[member])
            elif member in reached:
                print("dependent", workspace, graph.name[member])
            else:
                for test in sorted(tests.get(folder, ())):
                    print("testfile", workspace, graph.name[member], test)


main()
