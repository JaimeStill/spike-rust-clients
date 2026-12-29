# The process that reads a PDF does its work and nothing else, on Linux and macOS (M4)

Issue 315. The process could read, write and send whatever the person can, and a PDF can come from anyone. [0016](../../docs/decisions/0016-pdf.md) has the choice, what the process may still do on each
system, and what it costs; [396](https://github.com/JaimeStill/spike-rust-clients/issues/396) has Windows, where nothing confines it yet, as a condition of the first package there.

**One list for every child.** The video's helper had a list of system calls of its own. What every child takes is `native_lifecycle::child::Calls::least` now, 27 calls, and the helper adds what decoding by GStreamer
takes. The PDF's process has the least alone.

**The helper may do what it could before, and nothing more.** By a comparison of the two sources: the same 48 calls with whatever they are given (`clone3` among them, which is answered as not there), and the same eight for some of it alone (`clone`, `fcntl`, `mmap`, `prctl`,
`prlimit64`, `sendto`, `socketpair`, `tgkill`), by the same conditions.

**It plays as before.** The helper of main and this one gave the same pictures at the same places, and the same first second of sound, to the bit, for the eight films of the tests and two recordings in AAC: to the end,
at each 40 ms by a seek, and from the middle to the end. The tests of films and of the player passed on a machine with a real graphics card, 69 of 69 on 2026-12-28: `cargo nextest run -p native-egui -p native-surface -p native-video
-p native-video-helper -E 'test(film) or test(card) or package(native-video) or package(native-video-helper)'`.

**Each refusal was seen to fail once.** Holes in the list, one at a time: 17 on Linux, and 13 rules on macOS 26.7.3 and 27.0.1 ([one run](https://github.com/JaimeStill/spike-rust-clients/actions/runs/52442696925), and [another](https://github.com/JaimeStill/spike-rust-clients/actions/runs/52445685584) that
names every try that got through). The PDF's program: its answer not heeded, not asked for, and no limit of memory.

## What its reviews left, in a second pull request

- **The filter holds every thread,** by the kernel's own way (`SECCOMP_FILTER_FLAG_TSYNC`, which `seccompiler` gives): that the child calls `confine` before it starts one was all that held them.
- **The least of a person's limits of memory is kept,** the one that can be raised again too, and a page that takes more is told by that number and not by 1 GiB.
- **Two more tries on Linux:** `execve` itself, since a start by the standard library fails before it, at a pipe; and `tgkill` at the starter. Two older tries in the video helper's test were blind: they asked about process 1, which the kernel guards
  by itself. They ask about the process that started the test now.
- **Nothing asks for "read implies exec",** which the review wanted refused: it doesn't outlive the start of a program (0016).
- Each was seen to fail once: six faults, one at a time.

**The docs step runs right after lint in CI.** Twice, of the 252 runs of CI that failed or were cancelled since 2026-12-19 (695 in all), a job failed by a broken link in a page, after all its tests: on Linux after 25.6 minutes (a link to a private function, 2026-12-28), and on macOS
after 12.4 (a link to what only Linux has, this change's own). The step takes 16 to 25 s at the median. The tests and the trust store's step run after a broken page too, as a trial of the steps showed for the tests
([run](https://github.com/JaimeStill/spike-rust-clients/actions/runs/52449032906)). `check:fast` stays as it is: the order catches both kinds, for every crate, at no cost.
By one run of each order: the pages took the same 12 s on Linux and 18 on macOS, and the tests then built the same 142 and 84 packages. The jobs were 2.2 and 1.1 minutes slower, by how fast those machines were: that build alone took from
340 to 651 s on Linux, and from 334 to 698 on macOS, in the runs before.

**A change that differs by system can be linted for the others here, tests included.** CI's Windows job found an import that only a test for Unix used. What had stood in the way was a C library beneath `native-http`, which the tests stand on; Cargo can be given what its build script
would say ([overriding build scripts](https://doc.rust-lang.org/cargo/reference/build-scripts.html#overriding-build-scripts)), since a lint links nothing. It then found the same import in 13.6 s. Seven crates of the platform took 13 s for Windows and 12 for macOS. The command is in
[leading](../leading.md), under the machine. Mikoshi's crates weren't tried to the end.
