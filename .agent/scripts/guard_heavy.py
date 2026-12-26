"""Refuses a heavy command that doesn't run by bounded.sh: a Claude Code hook, asked before each Bash call.

.claude/settings.json runs it with the call as JSON on standard input; it answers a refusal, or nothing. It reads what
a command line starts, through `cd x &&`, `timeout`, `bash -c` and the like, and not what it only mentions. It can't
see inside a script: one that builds goes through bounded.sh itself. It guards against a slip, not against intent.
"""

import json
import os
import re
import shlex
import sys

LIGHT_CARGO = {"add", "clean", "deny", "fetch", "fmt", "generate-lockfile", "help", "info", "locate-project", "login",
               "metadata", "new", "pkgid", "remove", "search", "tree", "update", "vendor", "verify-project", "version"}
HEAVY_TASKS = {"build", "check", "live", "stress"}
HEAVY_STEPS = {"docs.sh", "layered.sh", "lint.sh", "live.sh", "stress.sh", "targets.sh", "test.sh"}
SHELLS = {"bash", "sh", "zsh"}
WRAPPERS = {"command", "env", "exec", "flock", "ionice", "nice", "nohup", "setsid", "stdbuf", "sudo", "systemd-run",
            "taskset", "time", "timeout", "xargs"}
KEYWORDS = {"!", "{", "do", "elif", "else", "if", "then", "until", "while"}
HEREDOC = re.compile(r"<<-?\s*(['\"]?)(\w+)\1([^\n]*)\n.*?^\s*\2\s*$", re.S | re.M)
ASSIGNMENT = re.compile(r"\w+=")
# What stands between a wrapper and its command: options, assignments, numbers, durations and processor lists.
FILLER = re.compile(r"-.*|\w+=.*|[\d.,x-]+[a-z]?|\{\}")
WRAPPER_VALUES = {"-I", "-f", "-o", "-s", "-u", "--signal", "--user"}  # Options whose value is the next word.
CARGO_VALUES = {"-C", "-Z", "--color", "--config", "--explain"}
ONLY_TELL = {"--help", "--list", "--version", "-V", "-h"}


def simple_commands(line):
    """The words of each simple command in a command line."""
    lexer = shlex.shlex(line, posix=True, punctuation_chars=";&|()\n")
    lexer.whitespace, lexer.commenters, lexer.whitespace_split = " \t\r", "", True
    words = []
    for word in lexer:
        if word and set(word) <= set(";&|()\n"):
            yield words
            words = []
        else:
            words.append(word)
    yield words


def heavy(line):
    """The first heavy command that `line` starts outside bounded.sh, or None."""
    line = HEREDOC.sub(lambda found: found[3] + "\n", line).replace("\\\n", " ")
    try:
        commands = list(simple_commands(line))
    except ValueError:  # A quote with no end, as an apostrophe in a comment is: each line by its bare words.
        commands = [part.split() for part in re.split(r"[;&|()\n]+", line)]
    for words in commands:
        found = heavy_words(words)
        if found:
            return found
        for word in words:
            for inner in re.findall(r"\$\((.*)\)", word, re.S):
                found = heavy(inner)
                if found:
                    return found
    return None


def heavy_words(words):
    while words and (words[0] in KEYWORDS or ASSIGNMENT.match(words[0])):
        words = words[1:]
    if not words:
        return None
    name, rest = os.path.basename(words[0]), words[1:]
    if name in WRAPPERS:
        while rest and FILLER.fullmatch(rest[0]):
            rest = rest[2 if rest[0] in WRAPPER_VALUES else 1:]
        return heavy_words(rest[1:] if name == "flock" else rest)  # flock's own argument is the lock.
    if name in SHELLS:
        for i, word in enumerate(rest):
            if re.fullmatch(r"-\w*c", word):
                return heavy(rest[i + 1]) if i + 1 < len(rest) else None
            if word == "-n":  # It reads the script and runs nothing.
                return None
            if not word.startswith("-"):
                return heavy_words(rest[i:])
        return None
    if name == "cargo":
        while rest and rest[0].startswith(("-", "+")):
            rest = rest[2 if rest[0] in CARGO_VALUES else 1:]
        own = rest[:rest.index("--")] if "--" in rest else rest  # What follows is for the program it runs.
        light = not rest or rest[0] in LIGHT_CARGO or ONLY_TELL & set(own)
        return None if light else f"cargo {rest[0]}"
    if name == "mise" and "--" in rest and rest[0] in {"exec", "x"}:
        return heavy_words(rest[rest.index("--") + 1:])
    if name == "mise" and rest[:1] in (["run"], ["r"]):
        task = next((word for word in rest[1:] if not word.startswith("-")), "")
        return f"mise run {task}" if task in HEAVY_TASKS else None
    return words[0] if name in HEAVY_STEPS else None


def main():
    found = heavy(json.load(sys.stdin).get("tool_input", {}).get("command", ""))
    if found:
        runner = os.path.join(os.path.dirname(os.path.abspath(__file__)), "bounded.sh")
        reason = (f"`{found}` is heavy, and may take all of this machine's memory. Run it by {runner} "
                  "[--light] [--limit SECONDS] COMMAND, which runs one such job at a time, bounded in time and memory; "
                  "--light is a lane of its own for what ends within two minutes and 4 GiB, as one crate's tests do. "
                  "Don't go around it.")
        print(json.dumps({"hookSpecificOutput": {"hookEventName": "PreToolUse", "permissionDecision": "deny",
                                                 "permissionDecisionReason": reason}}))


if __name__ == "__main__":
    main()
