"""Says what a diff touches, in whole crates, so that each check runs on what its inputs changed.

usage: python3 -I scripts/check/touched.py BASE | --all

CI's plan job, by plan.sh, and the agent's check:fast both read what this prints. The diff is the work as it stands,
with what isn't committed yet and new files not ignored, against BASE; a rename is its old path deleted and its new one
added. Each path is one of these, and one that is none of them plans everything:

- a file in a crate's folder: that crate, and every crate that depends on it, in any workspace;
- a workspace's own manifest or lock file: every crate of it, and those that depend on them;
- the workflow of one of the three samples, for the desktop, Android and iOS (BUILDS): that sample. Before a merge a sample is
  built only for that and for a change in its own folder: what it stands on is checked by itself, and the night builds all
  three on it. So until the night nothing compiles the platform's code for Android, checks a sample with cargo deny, or
  builds the Android sample on a changed bakeoff/egui;
- a script, a task, or a workspace's deny.toml, and of scripts/check/ the steps that CI's policy job alone runs, with
  the scripts' own tests: the policy steps alone (POLICY);
- a record or a document that no Rust source includes: nothing (NOTHING).

The crates and their path dependencies, normal, build and dev, are from `cargo metadata --no-deps`, which reads the
manifests alone. The lines printed are:
  all                          check everything. With --all every build is named beside it
  crate WORKSPACE PACKAGE      a crate that changed
  dependent WORKSPACE PACKAGE  a crate that depends on one that did
  policy                       the policy steps have something to check: anything but documents changed
  build WORKFLOW               the workflow or its sample changed
"""

import json
import os
import re
import subprocess
import sys

WORKSPACES = ("native", "mikoshi", "bakeoff/egui")
# The workflow that builds each sample, by the sample's folder.
BUILDS = {"bakeoff/egui": "bakeoff", "bakeoff/egui-android": "android", "bakeoff/egui-ios": "ios"}
POLICY = re.compile(
    r"(\.agent/(scripts|mise-tasks)|scripts/hooks|mise-tasks/crate)/.+|scripts/[^/]+\.sh|\w+/deny\.toml"
    r"|scripts/check/((test_\w+|\w+_names|ignored)\.py|(deps|format|keys|names|private|scripts|sound|targets)\.sh)"
)
NOTHING = re.compile(r"(docs|context|templates|\.claude)/.+|(bakeoff/)?[^/]+\.md|LICENSE|\.gitignore")


def run(*args):
    return subprocess.run(args, check=True, capture_output=True).stdout


def listed(*args):
    """The paths a git command lists with -z, each as the file system names it, whatever bytes it holds."""
    return {os.fsdecode(path) for path in run("git", *args, "-z").split(b"\0") if path}


def packages(workspace, top):
    """Each crate of a workspace, by folder: its name and the folders of its path dependencies."""
    manifest = os.path.join(workspace, "Cargo.toml")
    out = run("cargo", "metadata", "--no-deps", "--format-version", "1", "--manifest-path", manifest)
    return {
        os.path.relpath(os.path.dirname(package["manifest_path"]), top): (
            package["name"],
            {os.path.relpath(d["path"], top) for d in package["dependencies"] if d.get("path")},
        )
        for package in json.loads(out)["packages"]
    }


def included():
    """The Rust sources' lines that include a file, with the two after each, since rustfmt may break one."""
    found = subprocess.run(["git", "grep", "--untracked", "-hE", "-A2", r"\binclude(_str|_bytes)?!", "--", "*.rs"],
                           capture_output=True, check=False)
    if found.returncode > 1:  # 1 is that no line matched.
        sys.exit("touched: " + os.fsdecode(found.stderr))
    return os.fsdecode(found.stdout)


def plan(base):
    """The plan's lines for the work against `base`."""
    top = os.getcwd()
    crates = {workspace: packages(workspace, top) for workspace in WORKSPACES}
    depends = {folder: deps for found in crates.values() for folder, (_, deps) in found.items()}
    includes = included()
    changed, builds, policy, unknown = set(), set(), False, False
    paths = listed("diff", "--no-renames", "--name-only", base) | listed("ls-files", "--others", "--exclude-standard")
    for path in paths:
        folder, name = os.path.split(path)
        owner = next((crate for crate in depends if path.startswith(crate + "/")), None)
        workflow = re.fullmatch(r"\.github/workflows/(\w+)\.yml", path)
        if owner:
            changed.add(owner)
            builds |= {BUILDS[owner]} if owner in BUILDS else set()
        elif folder in crates and name in ("Cargo.toml", "Cargo.lock"):
            changed.update(crates[folder])
        elif workflow and workflow[1] in BUILDS.values():
            builds.add(workflow[1])
        elif NOTHING.fullmatch(path) and name not in includes:
            continue
        elif not POLICY.fullmatch(path):
            print("touched: everything, for", ascii(path), file=sys.stderr)
            unknown = True
        policy = True

    if unknown:
        return ["all", *(f"build {workflow}" for workflow in sorted(builds))]

    reached, before = set(changed), None
    while reached != before:
        before = set(reached)
        reached |= {folder for folder, deps in depends.items() if deps & before}
    return [
        *(f"build {workflow}" for workflow in sorted(builds)),
        *(["policy"] if policy else []),
        *(
            f"{'crate' if folder in changed else 'dependent'} {workspace} {name}"
            for workspace in WORKSPACES[:2]  # A sample's own workspace is checked by the workflow that builds it.
            for folder, (name, _) in sorted(crates[workspace].items())
            if folder in reached
        ),
    ]


def main():
    (base,) = sys.argv[1:]
    os.chdir(os.fsdecode(run("git", "rev-parse", "--show-toplevel")).rstrip("\n"))
    everything = ["all", *(f"build {workflow}" for workflow in sorted(BUILDS.values()))]
    lines = everything if base == "--all" else plan(base)
    for line in lines:
        print(line)


main()
