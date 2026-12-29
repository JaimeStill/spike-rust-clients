# The process that reads a PDF does its work and nothing else, on Linux and macOS (M4)

Issue 315. The process could read, write and send whatever the person can, and a PDF can come from anyone. [0016](../../docs/decisions/0016-pdf.md) has the choice, what the process may still do on each
system, and what it costs; [396](https://github.com/JaimeStill/spike-rust-clients/issues/396) has Windows, where nothing confines it yet, as a condition of the first package there.

**One list for every child.** The video's helper had a list of system calls of its own. What every child takes is `native_lifecycle::child::Calls::least` now, 27 calls, and the helper adds what decoding by GStreamer
takes. The PDF's process has the least alone.

**The helper may do what it could before, and nothing more.** By a comparison of the two sources: the same 48 calls with whatever they are given (`clone3` among them, which is answered as not there), and the same eight for some of it alone (`clone`, `fcntl`, `mmap`, `prctl`,
`prlimit64`, `sendto`, `socketpair`, `tgkill`), by the same conditions.

**It plays as before.** The helper of main and this one gave the same pictures at the same places, and the same first second of sound, to the bit, for the eight films of the tests and two recordings in AAC: to the end,
at each 40 ms by a seek, and from the middle to the end. The tests that paint a film passed on a real graphics card.

**Each refusal was seen to fail once.** Holes in the list, one at a time: 17 on Linux, and 13 rules on macOS 26.7.3 and 27.0.1 ([one run](https://github.com/JaimeStill/spike-rust-clients/actions/runs/52442696925), and [another](https://github.com/JaimeStill/spike-rust-clients/actions/runs/52445685584) that
names every try that got through). The PDF's program: its answer not heeded, not asked for, and no limit of memory.
