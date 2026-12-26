# Follow-on: compute for tasks

A project of its own, for after this one (Jaime, 2026-12-26). Nothing here is built in this effort. What is said below of other
products is general knowledge, not looked up.

## Objective, in Jaime's words

"An orchestration platform that ties compute targets and their outputs. It would allow us to connect a single compute task to a single
compute target, and would manage the local state of […] that target segment (cache and storage features), remote execution, downloads, and
any other important elements for task-driven compute orchestration (anything that has a clear invocation, execution sequence, and
completion; has associated outputs, metadata, and artifacts)."

**Language:** Go or Rust. Jaime leans towards Rust.

Everything below is the lead's proposal.

## The parts

Each is a closed system with a public interface (C15).

| Part | What it owns |
|---|---|
| Task | What runs, on which exact version of the code; what it needs of a machine, with its limits of time and memory; what it leaves |
| Target | One machine: what it can do, its slots, its cache and storage, its running processes, and clearing up after them. One task to a slot |
| Record | What ran, where, for how long and how it ended, with its logs and artifacts, kept with the version that they came from |

## Why, from this effort

- Agents that build side by side wait for one laptop. `bounded.sh` already owns slots, time and memory there, and every heavy command goes
  through it, so it is the place where another target would join. It knows one machine and keeps no record of its runs.
- What was tested, on which commit and with what result, passes from agent to agent by hand, as hashes and paths of logs.
- More machines help only as far as somebody can direct and review the work.

**To measure first:** how long a build waits for its turn, against how long it runs, by the script itself. What exists is engineers' own
notes ([costs](costs.md)): before the light lane, two waited about 71 of 100 and 100 of 115 minutes; with a light lane and one
builder at work, 26 heavy runs waited 50 s in all; with two builders, one reckoned 20 to 30 minutes in two hours.

## Build little

Placing jobs on machines (Nomad, Slurm), sending them to machines of one's own (Buildkite, GitHub's runners), and a protocol for remote
execution with its cache (Bazel's) exist. Whether one of them serves, and under which licence, is the first thing to find out (C16). What
we know of none is the layer for agents: who asked for a run, which claim it proves, and whether an earlier result still counts.

Stages, each useful by itself:

1. One kind of task, one remote Linux machine, and the record.
2. A target by role: macOS, which iOS builds need, and Windows, where the test job on GitHub's runners
   takes 13 to 21 minutes (`gh run view`, macOS and Windows in five runs that passed, 2026-12-25).
3. More kinds of task, and several projects on the same targets, when a second project needs it.

**The risk** is a factory that builds nothing. A stage begins only for a project that waits for it: the first may be the
[drone's ground station](follow-on-drone.md), and marathon the workflow that uses it.

## To settle

- How a target is trusted: whose keys it may hold, and what a task may reach from it.
- Whether an earlier result may stand for a new run, and what decides that.
- Whether the record is a service of its own or part of Mikoshi, which already keeps files and answers questions about them.
