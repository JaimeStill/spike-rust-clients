# M3: two tests that failed on a busy machine

At a load of 34 on 22 processors, two tests failed that passed in the next two runs.

- **The gate at which clients open one after the other was waited for one second at the most.** Eight threads at once took longer. What a person
  loses there: uploads go, but aren't noted, so none goes on after a restart, and those that were left wait on the disk for another start.
  Nothing is sent twice or removed. Who waits is the person, before there is a window. The system frees the lock as its holder ends, however that
  ends, so a limit is only for one that is stuck. The wait is 5 seconds now, by the one constant beside `lock`, which the settings' lock had
  already. At the worst a client opens after ten, since it waits at two such gates.
- **Its test raced eight threads on the disk's speed.** Now the test holds the gate, two wait there, and one gets all that was left
  (`records::of_two_that_open_at_once_one_gets_all_that_was_left`).
- **The recorder's test took gaps of the sandbox's own sound server for the player's.** That server has no priority over other work, and misses a
  cycle of 512 frames now and then. Its recording has silence there, and the sound mostly goes on in its place. `pacat`, with two seconds of sound
  at the server, is recorded with the same gaps (5 runs each). In 13 runs the server never said that it had run out of the player's sound before
  its end.
- **The test passes over whole cycles of silence after which the sound goes on,** and nothing else. It reads the server's log, and fails where the
  server had to wait for the player. An end is played three times, since after the last cycle nothing shows who missed it.

**Under load,** with three spinners for each processor: 8 of 12 runs failed before. With six on two processors, all 14 of the mended test passed; a
cycle was missed in one of them. So the mended test met the heavy load only in its drafts.

**Left:** once in some hundred loaded runs a stretch was missing without silence, and whose fault that is isn't known
([issue 288](https://github.com/JaimeStill/spike-rust-clients/issues/288)). The test fails there still, since a person would hear it if it were the player's.
