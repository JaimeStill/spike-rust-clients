# 2026-12-24: how a program starts and stops, in a crate of its own

**`native-lifecycle` holds what any program's root is run by** (m3-lifecycle), in layer 2, on the standard library
alone: the coordinator, the claim on being the one copy, and the inbox that Reactors send orders to. It is the first
crate of the interface's plan, and touches no file of the toolkit's. It has one user, by Jaime's decision, and not the
rule's two.

The move is in three commits. The coordinator and the instance moved whole, with their tests. The inbox takes any
program's order. The instance is told what its program is called, so the words a person reads are the same; its thread
is called `native-instance` now. The two watchers and the root stay in the app.

**A subsystem has a time to shut down in, which changes behavior.** The standard library was tried first:

- It can't wait for a thread with a limit. A channel that the thread holds one end of closes however the thread ends,
  and a wait on that has one. `Worker` is that, for the catalog's watcher and the instance's listener.
- It can't stop a thread that hangs. It is let go of, and ends with the process.
- A call can't be left from outside: subsystems aren't `Send`, and one that blocks the main thread can't be skipped.
  So each is given the moment by which it has to have stopped, as Go's `Shutdown(ctx)` does. **One that ignores it and
  blocks still holds up the rest.** No watchdog ends the process, since that could cut a save short.

The common time is 2 seconds, and the state states 5, which is what it had. What is late is named, and the rest are
shut down, but for what the late one needs. That stays, and isn't dropped, until the process ends. So the claim isn't
let go while something may still write: the coordinator holds that by what each subsystem says it needs, and the disk
can't be opened without reading what the claim tells, so the app can't leave that need out.

What a person could notice:

- A folder of sets that hangs, as on a network share that is gone, held the app's end up without limit. It is 2
  seconds now, the app says so on standard error, and its exit code is a failure's.
- A place (where the person was) that couldn't be written in 5 seconds is said to be late in the same way, where
  nothing was said before. It has to be, since it is a write that the claim guards.

**Not covered, found on the way:**

- An upload's note that is being written as the app closes isn't waited for, as before, so the claim can be let go in
  the moment before the process ends while that write ends. To wait for it as for a choice would hold each close with
  an upload under way for the whole 5 seconds, since the upload goes on meanwhile and may write the next note. The
  uploads would have to be stopped first.
- Waking the listener connects to its socket, which could block if a listener that hangs had a full queue of launches
  waiting; the standard library has no limit for that.

**Evidence.** `mise run check` passed whole: 648 tests in `native/`, 1,054 in `mikoshi/`. Fourteen planted faults were each
seen by the test meant for them, in the end: two of the worker's passed at first, since a stop that wakes nobody went
unseen where the thread hadn't begun to wait. Their tests wait for that now. An edge from `native-markdown` up to this
crate, and one from this crate to the toolkit, are each refused by `mikoshi/deny.toml`. Tested on Linux alone. That the
claim stays is tested with the app's real state, disk and instance, composed in a test, and not through `root::run`,
which would need a window.

- `instance::the_claim_is_let_go_only_once_what_writes_has_ended` and
  `instance::a_listener_that_hangs_is_late_and_the_next_launch_runs_all_the_same`
- `lifecycle::a_late_one_is_named_and_only_what_it_needs_stays` and `lifecycle::each_has_the_common_time_or_the_one_it_states`
- `worker::*` and `orders::*`
- in the app, `shutdown::no_other_copy_may_start_while_the_state_may_still_write` and
  `shutdown::what_is_still_being_written_when_the_time_is_over_is_late_and_not_cancelled`
