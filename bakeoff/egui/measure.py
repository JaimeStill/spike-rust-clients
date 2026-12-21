#!/usr/bin/env python3
"""Measures the sample from outside, through `look`, and prints tables in Markdown.

usage: python3 bakeoff/egui/measure.py length|headline [--runs N]

An agent's tool: it runs the agent's `mise run look`, so it needs MISE_ENV=agent.

`length` streams `live` after 5, 50, and 200 earlier copies of the answer, as one message and as
messages of their own, with the skipping prototype off and on, on the Intel GPU. `headline` scrolls the
list and streams `live` on the Intel GPU and on software rendering, and gives memory too.

Processor time is the whole process's, user and system, from /proc/PID/stat, between the sample's
`begin` and `end` lines, over the frames it drew between them. `begin` comes a second after an answer
starts to stream, and two seconds after the window opens for the list, so startup is left out.

It builds first. Then it holds the build lock through each run and lets go between them, so it needs a
look target that doesn't build, which belongs in this machine's .agent/look-targets.sh:

  target egui-built '' 'exec bakeoff/egui/target/release/bakeoff-egui'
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
PROGRAM = "bakeoff/egui/target/release/bakeoff-egui"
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
    command = ["mise", "run", "look", "--", "egui-built", screen, "--name", name, "--width", "1280"]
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
    text = (ROOT / f".state/shots/egui-built/{name}/1280-light.log").read_text()
    own = re.search(r"^end .*frames (\d+), ([\d.]+) per second, work median ([\d.]+) ms, p95 ([\d.]+)", text, re.M)
    memory = dict(re.findall(r"^(at rest|after \w+): Rss: (\d+) kB", text, re.M))
    return {
        "time": (result["end"] - result["begin"]) / int(own[1]) * 1000,
        "rate": float(own[2]),
        "median": float(own[3]),
        "p95": float(own[4]),
        "rest": int(memory.get("at rest", 0)) / 1000,
        "after": next((int(size) / 1000 for when, size in memory.items() if when != "at rest"), 0),
        "adapter": re.search(r"^adapter (.*)$", text, re.M)[1],
    }


def spread(runs, key, digits):
    """The middle run, and the lowest and highest."""
    values = [run[key] for run in runs]
    middle, low, high = (f"{value:.{digits}f}" for value in (statistics.median(values), min(values), max(values)))
    return middle if low == high else f"{middle} ({low} to {high})"


def length(count):
    print("| Earlier copies | Shape | Skipping | Processor time per frame, ms | Frames per second |")
    print("| --- | --- | --- | --- | --- |")
    for copies in (5, 50, 200):
        for split in (False, True):
            for skip in (False, True):
                variables = {**intel(), "SAMPLE_MEASURE": "live", "LOOK_EARLIER": copies}
                variables |= {"LOOK_SPLIT": 1} if split else {}
                variables |= {"SAMPLE_SKIP": 1} if skip else {}
                runs = [measure("measure-length", "live", variables, 3) for _ in range(count)]
                shape = "messages of their own" if split else "one message"
                cells = [copies, shape, "on" if skip else "off", spread(runs, "time", 2), spread(runs, "rate", 1)]
                print("|", " | ".join(map(str, cells)), "|", flush=True)
    print("\nadapter:", runs[0]["adapter"])


def headline(count):
    print("| | Processor time per frame, ms | Frames per second | eframe's own median, ms | Its 95th percentile | Memory at rest, MB | After, MB |")
    print("| --- | --- | --- | --- | --- | --- | --- |")
    adapters = []
    for adapter, variables in (("Intel", intel()), ("software", {})):
        for screen, kind, wait in (("main", "scroll", 14), ("live", "live", 3)):
            runs = [measure("measure-" + kind, screen, {**variables, "SAMPLE_MEASURE": kind}, wait) for _ in range(count)]
            cells = [f"{kind}, {adapter}", spread(runs, "time", 2), spread(runs, "rate", 1)]
            cells += [spread(runs, "median", 2), spread(runs, "p95", 2)]
            cells += [spread(runs, "rest", 0) if runs[0]["rest"] else "", spread(runs, "after", 0)]
            print("|", " | ".join(cells), "|", flush=True)
        adapters.append(runs[0]["adapter"])
    print("\nadapters:", "; ".join(adapters))


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n", maxsplit=1)[0])
    parser.add_argument("what", choices=("length", "headline"))
    parser.add_argument("--runs", type=int, default=3)
    arguments = parser.parse_args()
    common = output("git", "rev-parse", "--git-common-dir")
    build = ["cargo", "build", "--locked", "--release", "-j", "8"]
    lock = str(pathlib.Path(ROOT, common) / "mikoshi-build.lock")
    subprocess.run(["flock", lock, *build], cwd=ROOT / "bakeoff/egui", check=True)
    print("commit", output("git", "rev-parse", "--short", "HEAD"), "load", os.getloadavg(), "\n", flush=True)
    {"length": length, "headline": headline}[arguments.what](arguments.runs)


main()
