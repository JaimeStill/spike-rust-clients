"""Says what a diff touches, layer by layer, so that each check runs on what its inputs changed and no more.

usage: python3 -I scripts/check/touched.py BASE

The diff is the work as it stands, with what isn't committed yet and new files not ignored, against BASE. CI's plan
job and the agent's check:fast both read what this prints. The graph is every local package of the two workspaces and
the samples in bakeoff/, with the path dependencies of each, normal, build and dev, from `cargo metadata --no-deps`,
which reads the manifests alone and fetches nothing. A package is known by its folder. Each line is one of:
  all                               the check's own scripts or CI changed: check everything
  crate WORKSPACE PACKAGE           a package whose own files changed, other than its tests/ alone
  testfile WORKSPACE PACKAGE NAME   tests/NAME.rs changed, and nothing else of its package: that binary alone
  dependent WORKSPACE PACKAGE       a package that didn't change but depends on one that did, in either workspace
  policy                            something the policy steps check changed: a script, a workflow, a manifest, code
  wasm                              native-tokens changed or depends on what did: its check for the web
  sample NAME                       bakeoff/NAME changed or depends on what did: its build, and the phone's on CI
A change to what the workspaces build with (the toolchain, .cargo/, nextest's settings) or to a workspace's own
manifest or lock makes every member of the workspaces it reaches a crate.
"""

import json
import os
import subprocess
import sys

WORKSPACES = ("native", "mikoshi")
EVERYWHERE = ("mise.toml", ".cargo/", ".config/nextest.toml", "rust-toolchain")
# What the check itself is: a change to it checks everything.
CHECK = ("scripts/check/", "mise-tasks/check", ".github/workflows/ci.yml")
# Files outside any package that packages read with include_str!, and the packages that read them.
READS = {"bakeoff/fixture/": ("native/native-components", "native/native-markdown", "mikoshi/native-demo")}


def git(*args):
    return subprocess.run(["git", *args], check=True, capture_output=True, text=True).stdout.splitlines()


def packages(root, top):
    """Each package `root`'s manifest holds, by folder: its name and the folders of its path dependencies."""
    out = subprocess.run(
        ["cargo", "metadata", "--no-deps", "--format-version", "1", "--manifest-path", os.path.join(root, "Cargo.toml")],
        check=True,
        capture_output=True,
        text=True,
    ).stdout
    found = {}
    for package in json.loads(out)["packages"]:
        folder = os.path.relpath(os.path.dirname(package["manifest_path"]), top)
        deps = {os.path.relpath(d["path"], top) for d in package["dependencies"] if d.get("path")}
        found[folder] = (package["name"], deps)
    return found


def main():
    base = sys.argv[1]
    os.chdir(git("rev-parse", "--show-toplevel")[0])
    top = os.getcwd()
    paths = sorted(set(git("diff", "--name-only", base)) | set(git("ls-files", "--others", "--exclude-standard")))
    samples = sorted(n for n in os.listdir("bakeoff") if os.path.isfile(os.path.join("bakeoff", n, "Cargo.toml")))

    roots = {workspace: packages(workspace, top) for workspace in WORKSPACES}
    roots.update({f"bakeoff/{name}": packages(f"bakeoff/{name}", top) for name in samples})
    root_of = {folder: root for root, found in roots.items() for folder in found}
    folders = sorted(root_of, key=len, reverse=True)

    whole, changed, tests, flags, touched_samples = set(), set(), {}, set(), set()
    for path in paths:
        parts = path.split("/")
        if path.startswith(CHECK):
            flags.add("all")
        if path.startswith(EVERYWHERE):
            whole.update(WORKSPACES)
        if path.startswith((".github/", "scripts/", "mise-tasks/", ".agent/scripts/", ".agent/mise-tasks/", "native/", "mikoshi/")):
            flags.add("policy")
        if parts[-1] in ("Cargo.toml", "Cargo.lock", "deny.toml"):
            flags.add("policy")
        for shared, readers in READS.items():
            if path.startswith(shared):
                changed.update(readers)
                touched_samples.update(samples)
        if path == ".github/workflows/bakeoff.yml":
            touched_samples.update(s for s in samples if s not in ("egui-android", "egui-ios"))
        for name, workflow in (("egui-android", "android"), ("egui-ios", "ios")):
            if path == f".github/workflows/{workflow}.yml":
                touched_samples.add(name)
        if parts[0] in WORKSPACES and len(parts) == 2 and parts[1] in ("Cargo.toml", "Cargo.lock"):
            whole.add(parts[0])
        if parts[0] == "bakeoff" and len(parts) > 2 and parts[1] in samples:
            touched_samples.add(parts[1])
        folder = next((f for f in folders if path.startswith(f + "/")), None)
        if folder is None:
            continue
        rest = path[len(folder) + 1 :]
        if root_of[folder] in WORKSPACES and rest.startswith("tests/") and rest.count("/") == 1 and rest.endswith(".rs"):
            tests.setdefault(folder, set()).add(rest[len("tests/") : -len(".rs")])
        else:
            changed.add(folder)

    for workspace in whole:
        changed.update(roots[workspace])
    dependents = {}
    for found in roots.values():
        for folder, (_, deps) in found.items():
            for dep in deps:
                dependents.setdefault(dep, set()).add(folder)
    reached, left = set(changed), list(changed)
    while left:
        for folder in dependents.get(left.pop(), ()):
            if folder not in reached:
                reached.add(folder)
                left.append(folder)

    if "native/native-tokens" in reached:
        flags.add("wasm")
    for name in samples:
        if name in touched_samples or reached & set(roots[f"bakeoff/{name}"]):
            print("sample", name)
    for flag in sorted(flags):
        print(flag)
    for workspace in WORKSPACES:
        for folder, (name, _) in sorted(roots[workspace].items()):
            if folder in changed:
                print("crate", workspace, name)
            elif folder in reached:
                print("dependent", workspace, name)
            else:
                for test in sorted(tests.get(folder, ())):
                    print("testfile", workspace, name, test)


main()
