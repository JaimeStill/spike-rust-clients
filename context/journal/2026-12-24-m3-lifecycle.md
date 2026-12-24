# 2026-12-24: how a program starts and stops, in a crate of its own

**`native-lifecycle` holds what any program's root is run by** (m3-lifecycle), in layer 2, on the standard library
alone: the coordinator, the claim on being the one copy, and the inbox that Reactors send orders to. It is the first
crate of the interface's plan, and touches no file of the toolkit's. It has one user, by Jaime's decision, and not the
rule's two.

The move is in three commits. The coordinator and the instance moved whole, with their tests. The inbox takes any
program's order. The instance hands out what is wrong with a claim as data, and the app words it (`claim.rs`), so what
a person reads is the same; its thread is called `native-instance` now. The two watchers and the root stay in the app.

**A subsystem has a time to shut down in, which changes behavior.** The standard library was tried first:

- It can't wait for a thread with a limit. A channel that the thread holds one end of closes however the thread ends,
  and a wait on that has one. `Worker` is that, for the catalog's watcher and the instance's listener.
- It can't stop a thread that hangs. It is let go of, and ends with the process.
- A call can't be left from outside: subsystems aren't `Send`, and one that blocks the main thread can't be skipped.
  So each is given the moment by which it has to have stopped, as Go's `Shutdown(ctx)` does. **One that ignores it and
  blocks still holds up the rest.** No watchdog ends the process, since that could cut a save short.

The common time is 2 seconds, and the state states 5, which is what it had. What is late is named, and the rest are
shut down, but for what the late one needs. That stays, and isn't dropped, until the process ends.

**The claim is held until the process ends,** as 0006 has it, and the system lets go of it then. Before, shutting down
let go of it while the process still ran, and an upload's note could still be being written: the next copy would have
skipped the uploads' folder, whose own lock was still held, and the unfinished uploads would have been missing until
the launch after. The first form on this branch let go of it once every subsystem that says it needs it had ended,
which a note's write doesn't say. Its review asked for this, which holds whatever a subsystem leaves unsaid.

What a person could notice:

- A folder of sets that hangs, as on a network share that is gone, held the app's end up without limit. It is 2
  seconds now, the app says so on standard error, and its exit code is a failure's.

**Not covered, found on the way:**

- An upload's note that is being written as the app closes still isn't waited for, and may be cut off by the process's
  end. It is written whole or not at all.
- To connect to the instance's socket has no limit, neither for a launch nor for the copy that wakes its own listener.
  It could wait where a listener that hangs has a full queue of launches; the standard library has no limit to set.

**Evidence.** `mise run check` passed whole on the branch with m3-choosing merged: 658 tests in `native/`, 1,058 in
`mikoshi/`. Every new or changed test saw a planted fault. Two of the worker's passed at first, since a stop that
wakes nobody went unseen where the thread hadn't begun to wait; they wait for that now. An edge from `native-markdown`
up to this crate, and one from this crate to the toolkit, are each refused by `mikoshi/deny.toml`. The tests ran on
Linux alone. Those of the lock alone are no longer kept to Unix, and the crate was linted without its Unix half, for
WebAssembly.

- `instance::the_claim_outlasts_the_run_and_goes_with_the_process`, in a process of its own
- `handover::a_listener_that_hangs_is_late_and_the_next_launch_runs_all_the_same`
- `lifecycle::a_late_one_is_named_and_only_what_it_needs_stays` and
  `lifecycle::each_has_the_common_time_or_the_one_it_states`
- `worker::*` and `orders::*`
- in the app, `claim::each_trouble_with_the_claim_says_what_it_means_for_the_person` and
  `shutdown::a_choice_still_being_written_when_the_time_is_over_is_late_and_not_cancelled`
