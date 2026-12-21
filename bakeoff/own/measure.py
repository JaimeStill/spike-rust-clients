#!/usr/bin/env python3
"""Measures the sample from outside, through `look`, and prints a table in Markdown.

usage: python3 bakeoff/own/measure.py [--runs N] [--adapter intel|software|both]

An agent's tool: it runs the agent's `mise run look`, so it needs MISE_ENV=agent.

It streams `live` alone, and after 5, 50, and 200 earlier copies of the answer, as one message and as
messages of their own. On software rendering it streams `live` alone.

Processor time is the whole process's, user and system, from /proc/PID/stat, between the sample's
`begin` and `end` lines, over the frames it drew between them. `begin` comes a second after the window
opens, so startup is left out.

It builds first. Then it holds the build lock through each run and lets go between them, so it needs a
look target that doesn't build, which belongs in this machine's .agent/look-targets.sh:

  target own-built '' 'exec bakeoff/own/target/release/bakeoff-own'
"""

import argparse
import fcntl
import glob
import os
import pathlib
import re
import statistics
import subprocess
import sys
import threading
import time

ROOT = pathlib.Path(__file__).resolve().parents[2]
PROGRAM = "bakeoff/own/target/release/bakeoff-own"
TICK = os.sysconf("SC_CLK_TCK")


def output(*command):
    return subprocess.run(command, cwd=ROOT, check=True, capture_output=True, text=True).stdout.strip()


def intel():
    """The Intel GPU's render node: its number differs between machines, and between boots."""
    for vendor in sorted(glob.glob("/sys/class/drm/renderD*/device/vendor")):
        if pathlib.Path(vendor).read_text().strip() == "0x8086":
            return {
                "WLR_RENDERER": "gles2",
                "WLR_RENDER_DRM_DEVICE": "/dev/dri/" + vendor.split("/")[4],
                "LIBGL_ALWAYS_SOFTWARE": "0",
                "WGPU_BACKEND": "vulkan",
            }
    sys.exit("measure: no Intel GPU")


def processes():
    found = set()
    for path in glob.glob("/proc/[0-9]*/cmdline"):
        try:
            if pathlib.Path(path).read_bytes().split(b"\0")[0].decode(errors="replace") == PROGRAM:
                found.add(int(path.split("/")[2]))
        except OSError:
            pass
    return found


def processor_seconds(pid):
    fields = pathlib.Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()
    return (int(fields[11]) + int(fields[12])) / TICK


def log():
    text = ""
    for path in glob.glob(str(ROOT / ".agent/tmp/look.*/session/shots/*.log")):
        try:
            text += pathlib.Path(path).read_text()
        except OSError:
            pass
    return text


def watch(before, result, stop):
    """Notes the processor time at the sample's `begin` and `end` lines."""
    pid = None
    while not stop.is_set():
        if pid is None:
            pid = next(iter(processes() - before), None)
        else:
            text = log()
            try:
                now = processor_seconds(pid)
            except (OSError, IndexError):
                return
            if "begin" not in result and re.search(r"^begin$", text, re.M):
                result["begin"] = now
            if re.search(r"^end .*\n", text, re.M):
                result["end"] = now
                return
        time.sleep(0.005)


def measure(name, screen, variables, wait):
    """One run under the build lock."""
    command = ["mise", "run", "look", "--", "own-built", screen, "--name", name, "--width", "1280"]
    command += ["--theme", "light", "--timeout", "100", "--step", f"wait {wait}"]
    for key, value in variables.items():
        command += ["--env", f"{key}={value}"]
    common = pathlib.Path(ROOT, output("git", "rev-parse", "--git-common-dir"))
    environment = {**os.environ, "TMPDIR": str(ROOT / ".agent/tmp")}
    result, stop = {}, threading.Event()
    with open(common / "mikoshi-build.lock", "a", encoding="utf-8") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        watcher = threading.Thread(target=watch, args=(processes(), result, stop))
        watcher.start()
        done = subprocess.run(command, cwd=ROOT, env=environment, capture_output=True, text=True)
        stop.set()
        watcher.join()
    if done.returncode or "end" not in result or "begin" not in result:
        sys.exit(f"measure: {name} failed: {result}\n{done.stdout}{done.stderr}")
    text = (ROOT / f".state/shots/own-built/{name}/1280-light.log").read_text()
    own = re.search(r"^end .*frames (\d+), ([\d.]+) per second, work median ([\d.]+) ms, p95 ([\d.]+)", text, re.M)
    memory = dict(re.findall(r"^(at rest): Rss: (\d+) kB", text, re.M))
    return {
        "time": (result["end"] - result["begin"]) / int(own[1]) * 1000,
        "rate": float(own[2]),
        "median": float(own[3]),
        "p95": float(own[4]),
        "rest": int(memory.get("at rest", 0)) / 1000,
        "adapter": re.search(r"^adapter (.*)$", text, re.M)[1],
    }


def spread(runs, key, digits):
    """The middle run, and the lowest and highest."""
    values = [run[key] for run in runs]
    middle, low, high = (f"{value:.{digits}f}" for value in (statistics.median(values), min(values), max(values)))
    return middle if low == high else f"{middle} ({low} to {high})"


def table(count, adapters):
    print("| Adapter | Earlier copies | Shape | Processor time per frame, ms | Frames per second | Work, median, ms | Work, 95th percentile, ms | Memory at rest, MB |")
    print("| --- | --- | --- | --- | --- | --- | --- | --- |")
    names = []
    for adapter in adapters:
        shapes = [(0, False)]
        if adapter == "intel":
            shapes += [(copies, split) for copies in (5, 50, 200) for split in (False, True)]
        for copies, split in shapes:
            variables = {"SAMPLE_MEASURE": 1, "LOOK_EARLIER": copies, **(intel() if adapter == "intel" else {})}
            variables |= {"LOOK_SPLIT": 1} if split else {}
            runs = [measure("measure", "live", variables, 12) for _ in range(count)]
            cells = [adapter, copies, "messages of their own" if split else "one message", spread(runs, "time", 2)]
            cells += [spread(runs, "rate", 1), spread(runs, "median", 2), spread(runs, "p95", 2), spread(runs, "rest", 0)]
            print("|", " | ".join(map(str, cells)), "|", flush=True)
        names.append(runs[0]["adapter"])
    print("\nadapters:", "; ".join(names))


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n", maxsplit=1)[0])
    parser.add_argument("--runs", type=int, default=3)
    parser.add_argument("--adapter", choices=("intel", "software", "both"), default="both")
    arguments = parser.parse_args()
    common = output("git", "rev-parse", "--git-common-dir")
    build = ["cargo", "build", "--locked", "--release", "-j", "8"]
    lock = str(pathlib.Path(ROOT, common) / "mikoshi-build.lock")
    subprocess.run(["flock", lock, *build], cwd=ROOT / "bakeoff/own", check=True)
    print("commit", output("git", "rev-parse", "--short", "HEAD"), "load", os.getloadavg(), "\n", flush=True)
    table(arguments.runs, ("intel", "software") if arguments.adapter == "both" else (arguments.adapter,))


main()
