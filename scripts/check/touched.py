"""Says what a diff touches, layer by layer, so that each check runs on what its inputs changed and no more.

usage: python3 -I scripts/check/touched.py BASE | --all

The diff is the work as it stands, with what isn't committed yet and new files not ignored, against BASE. A rename is
read as what it is to a package: its old path deleted and its new one added. CI's plan job, by plan.sh, and the
agent's check:fast both read what this prints; --all prints the plan of a change to everything. The graph is every
local package of the two workspaces and the samples in bakeoff/, with the path dependencies of each, normal, build and
dev, and its test targets, from `cargo metadata --no-deps`, which reads the manifests alone and fetches nothing. A
package is known by its folder. A package also depends on each file outside its folder that its sources include, by
include_str!, include_bytes! or include!, found by reading them: a file that names an include by anything but a string
literal stops the plan. Each line is one of:
  all                               the check's own scripts or CI changed: check everything
  crate WORKSPACE PACKAGE           a package whose own files changed, other than its test targets' own files alone
  testfile WORKSPACE PACKAGE NAME [MODULE]
                                    a file of test target NAME changed, and the package isn't a crate: that binary,
                                    or, where MODULE is given, the tests of that module of it alone
  dependent WORKSPACE PACKAGE       a package that didn't change but depends on one that did, in either workspace
  policy                            something the policy steps check changed: a script, a workflow, a manifest, code,
                                    .gitattributes
  wasm                              native-tokens or native-core changed or depends on what did: their check for the web
  build WORKFLOW SAMPLE             the workflow builds bakeoff/SAMPLE, which changed, depends on what did, or which
                                    the workflow's own file changed
A change to what the workspaces build or are checked with (the toolchain, .cargo/, nextest's, Clippy's and rustfmt's
settings) or to a workspace's own manifest or lock makes every member of the workspaces it reaches a crate; a change to
what the samples build with too (the toolchain and .cargo/) builds every sample. Paths are read as git's NUL-separated
lists, so that a name git would quote, one with a byte outside ASCII, is read as itself. A test
file that no longer exists, or whose target has required-features, is a change to its crate: cargo can't build it
alone.

A crate's tests are one binary (STANDARDS C10): `tests/it/main.rs`, with each concern a module beside it. A file
under that folder is the binary's: a module's own file, `tests/it/NAME.rs` or under `tests/it/NAME/`, is its module
NAME alone, whose tests nextest names `NAME::`, unless another file of the binary names that module by a path
(`NAME::`, `crate::NAME`, `super::NAME`), as the support module is named; then, and for main.rs, which a module
deleted changes too, or a file the scan can't read as a module, it is the whole binary.
"""

import json
import os
import re
import subprocess
import sys

WORKSPACES = ("native", "mikoshi")
# What every crate and every sample is built with. The samples keep their own Clippy and rustfmt settings and test
# with cargo, not nextest.
TOOLCHAIN = ("mise.toml", ".cargo/", "rust-toolchain")
# What every crate is built or checked with.
EVERYWHERE = (*TOOLCHAIN, ".config/nextest.toml", "clippy.toml", "rustfmt.toml")
# What the check itself is: a change to it checks everything.
CHECK = ("scripts/check/", "mise-tasks/check", ".github/workflows/ci.yml")
# Where a binary's other files name one of its modules by a path, the module is shared and its change is the whole
# binary's. Read loosely, so that a doubt runs more tests and never fewer.
SHARED = r"\b(?:crate|super)::{0}\b|(?<![\w:]){0}::"
INCLUDE = re.compile(r"\binclude(?:_str|_bytes)?!\s*\(")
LITERAL = re.compile(r'\s*"([^"\\]*)"\s*,?\s*\)')


def workflows(sample):
    """The workflows that build a sample: bakeoff.yml on the desktops, android.yml and ios.yml on the phones."""
    return {"egui-android": ("android",), "egui-ios": ("bakeoff", "ios")}.get(sample, ("bakeoff",))


def git(*args):
    return subprocess.run(["git", *args], check=True, capture_output=True, text=True).stdout.splitlines()


def listed(*args):
    """The paths a git command lists with -z, each as the file system names it."""
    out = subprocess.run(["git", *args], check=True, capture_output=True).stdout
    return [os.fsdecode(path) for path in out.split(b"\0") if path]


def packages(root, top):
    """Each package `root`'s manifest holds, by folder: its name, the folders of its path dependencies, and its test
    targets by source file: each one's name and whether it has required-features."""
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
        tests = {
            os.path.relpath(t["src_path"], top): (t["name"], bool(t.get("required-features")))
            for t in package["targets"]
            if "test" in t["kind"]
        }
        found[folder] = (package["name"], deps, tests)
    return found


def binary_of(path, targets):
    """The test target that `path` is a file of, by the folder of a target's main.rs, and the module of it that
    `path` alone is, if any: (name, needs_features, module or None), or None where `path` is no test target's."""
    if path in targets:
        name, needs = targets[path]
        return name, needs, None
    for source, (name, needs) in targets.items():
        folder = os.path.dirname(source)
        if os.path.basename(source) != "main.rs" or not path.startswith(folder + "/"):
            continue
        rest = path[len(folder) + 1 :].split("/")
        module = rest[0][:-3] if len(rest) == 1 and rest[0].endswith(".rs") else rest[0]
        if len(rest) == 1 and not rest[0].endswith(".rs"):
            return name, needs, None
        if not re.fullmatch(r"[a-z_][a-z0-9_]*", module) or is_shared(folder, module):
            return name, needs, None
        return name, needs, module
    return None


def is_shared(folder, module):
    """Whether a file of the binary in `folder`, other than its main.rs and the module's own, names `module`."""
    pattern = re.compile(SHARED.format(re.escape(module)))
    own = (os.path.join(folder, module + ".rs"), os.path.join(folder, module) + "/")
    for top, _, names in os.walk(folder):
        for name in names:
            path = os.path.join(top, name)
            if not name.endswith(".rs") or path == os.path.join(folder, "main.rs") or path.startswith(own):
                continue
            with open(path, encoding="utf-8") as f:
                if pattern.search(f.read()):
                    return True
    return False


def reads(owner_of):
    """Each file outside a package that the package's sources include, with the packages that include it."""
    found = {}
    for path in listed("ls-files", "-z", "--cached", "--others", "--exclude-standard", "--", "*.rs"):
        folder = owner_of(path)
        if folder is None or not os.path.isfile(path):
            continue
        with open(path, encoding="utf-8") as f:
            text = f.read()
        for match in INCLUDE.finditer(text):
            literal = LITERAL.match(text, match.end())
            if literal is None:
                line = text.count("\n", 0, match.start()) + 1
                sys.exit(f"touched: {path}:{line} includes a file by other than a string literal, which the plan can't follow")
            target = os.path.normpath(os.path.join(os.path.dirname(path), literal.group(1)))
            if not target.startswith(folder + "/"):
                found.setdefault(target, set()).add(folder)
    return found


def every_sample():
    return sorted(n for n in os.listdir("bakeoff") if os.path.isfile(os.path.join("bakeoff", n, "Cargo.toml")))


def main():
    os.chdir(git("rev-parse", "--show-toplevel")[0])
    if sys.argv[1:] == ["--all"]:
        print("all")
        for name in every_sample():
            for workflow in workflows(name):
                print("build", workflow, name)
        return
    (base,) = sys.argv[1:]
    top = os.getcwd()
    paths = sorted(
        set(listed("diff", "-z", "--no-renames", "--name-only", base))
        | set(listed("ls-files", "-z", "--others", "--exclude-standard"))
    )
    samples = every_sample()

    roots = {workspace: packages(workspace, top) for workspace in WORKSPACES}
    roots.update({f"bakeoff/{name}": packages(f"bakeoff/{name}", top) for name in samples})
    root_of = {folder: root for root, found in roots.items() for folder in found}
    folders = sorted(root_of, key=len, reverse=True)

    def owner_of(path):
        return next((f for f in folders if path.startswith(f + "/")), None)

    readers = reads(owner_of)
    whole, changed, tests, flags, builds = set(), set(), {}, set(), set()
    for path in paths:
        parts = path.split("/")
        if path.startswith(CHECK):
            flags.add("all")
        if path.startswith(EVERYWHERE):
            whole.update(WORKSPACES)
            flags.add("policy")
        if path.startswith(TOOLCHAIN):
            builds.update((workflow, name) for name in samples for workflow in workflows(name))
        if path.startswith((".github/", "scripts/", "mise-tasks/", ".agent/scripts/", ".agent/mise-tasks/", "native/", "mikoshi/")):
            flags.add("policy")
        if parts[-1] in ("Cargo.toml", "Cargo.lock", "deny.toml") or path == ".gitattributes":
            flags.add("policy")
        changed.update(readers.get(path, ()))
        for name in samples:
            for workflow in workflows(name):
                if path == f".github/workflows/{workflow}.yml":
                    builds.add((workflow, name))
        if parts[0] in WORKSPACES and len(parts) == 2 and parts[1] in ("Cargo.toml", "Cargo.lock"):
            whole.add(parts[0])
        if parts[0] == "bakeoff" and len(parts) > 2 and parts[1] in samples:
            builds.update((workflow, parts[1]) for workflow in workflows(parts[1]))
        folder = owner_of(path)
        if folder is None:
            continue
        name, _, targets = roots[root_of[folder]][folder]
        test, needs_features, module = binary_of(path, targets) or (None, False, None)
        if root_of[folder] in WORKSPACES and test is not None and not needs_features:
            tests.setdefault(folder, {}).setdefault(test, set()).add(module)
        else:
            changed.add(folder)

    for workspace in whole:
        changed.update(roots[workspace])
    dependents = {}
    for found in roots.values():
        for folder, (_, deps, _) in found.items():
            for dep in deps:
                dependents.setdefault(dep, set()).add(folder)
    reached, left = set(changed), list(changed)
    while left:
        for folder in dependents.get(left.pop(), ()):
            if folder not in reached:
                reached.add(folder)
                left.append(folder)

    if reached & {"native/native-tokens", "native/native-core"}:
        flags.add("wasm")
    for name in samples:
        if "all" in flags or reached & set(roots[f"bakeoff/{name}"]):
            builds.update((workflow, name) for workflow in workflows(name))
    for workflow, name in sorted(builds):
        print("build", workflow, name)
    for flag in sorted(flags):
        print(flag)
    for workspace in WORKSPACES:
        for folder, (name, _, _) in sorted(roots[workspace].items()):
            if folder in changed:
                print("crate", workspace, name)
                continue
            if folder in reached:
                print("dependent", workspace, name)
            for test, modules in sorted(tests.get(folder, {}).items()):
                # A change to the whole binary runs it whole, whatever else changed in it.
                for module in [None] if None in modules else sorted(modules):
                    print("testfile", workspace, name, test, *([module] if module else []))


main()
