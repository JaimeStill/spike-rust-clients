# M3: one large recording no longer empties the cache of files (issue 261)

- **A large file has a place of its own.** Of the files over an eighth of the cache's room only the newest stays, and it doesn't count. So a
  recording of 1 GB takes nothing from the pages and pictures that were kept. The most that can lie there is the 1 GiB of the room, one such file
  of up to 1 GB, and what is being written. Browsers draw a line at an eighth too, but keep nothing over it.
- **What was used longest ago goes first.** Until now it was what was *put* there longest ago, whatever the issue said: to be found is a use now,
  and is noted by the file's own time. Nothing is weighed by its size.
- **A clock that was set back:** a time that is still to come was before the change, and so before all others.

**A file that is open as it goes** is read to its end, on Linux and on Windows, by the test that CI runs on each. A path that was handed out and
isn't opened yet may be gone, if another window puts a large one in that moment. Then the client says that it can't be opened, and to try again
fetches it.

**Evidence.** `cache::*` in `native-http` (8), eleven planted faults, each seen, one of them only after its test was mended. 30 runs one after the
other of all eight, with the one of two clients among them.

**Left:** a way for a person to see what is kept and to clear it. It needs a place in the settings, and isn't M3's.
