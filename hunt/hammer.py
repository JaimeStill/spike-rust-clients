"""Runs a program many times and counts how it ends. usage: hammer.py leaving EXE N | hammer.py test EXE N"""
import collections
import subprocess
import sys

what, exe, n = sys.argv[1], sys.argv[2], int(sys.argv[3])
TEST = "shutdown::a_window_that_keeps_the_state_is_a_failure_and_not_a_quiet_end"


def hammer(name, line):
    ends, words = collections.Counter(), set()
    for i in range(n):
        try:
            ran = subprocess.run([exe, *line(i)], capture_output=True, timeout=20, creationflags=0x04000000 if sys.platform == "win32" else 0)
            ends[hex(ran.returncode & 0xFFFFFFFF)] += 1
            if ran.returncode:
                words.add(ran.stderr.decode(errors="replace")[:900])
        except subprocess.TimeoutExpired:
            ends["hang"] += 1
    print(name, dict(ends), *list(words)[:3], flush=True)


if what == "test":
    # The default error mode, set above, lets Windows write dumps; Git Bash's own children don't have it.
    hammer("kept", lambda i: ["--exact", TEST, "--nocapture"])
    listed = subprocess.run([exe, "--list"], capture_output=True, text=True).stdout.splitlines()
    for name in [it.removesuffix(": test") for it in listed if it.startswith(("shutdown::", "zone::", "keep::")) and TEST not in it and "one_process" not in it]:
        hammer(name, lambda i, name=name: ["--exact", name, "--nocapture"])
else:
    for how in ("closed", "kept"):
        for end in ("return", "exit"):
            hammer(f"{how} {end}", lambda i: [how, end, str((i * 37) % 3000)])
