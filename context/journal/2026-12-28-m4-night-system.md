# What needs a real sound server runs at night (M4, 0019)

The five tests of `pipewire.rs`, in `native-sound`, play to a real PipeWire in a sandbox and record what it was given. CI's machines lack its programs, so there they had left
themselves out. Only a change to `native-sound` ran them, on the development laptop, by hand.

**Now** the night installs those programs and runs the five by `scripts/check/sound.sh`, which fails where one leaves itself out. On the laptop they pass in 6.5 s. With a program's
name changed, so that it is missing, the script ends with 1.

**Ubuntu's own lock:** it lets no program make a namespace of its own until `kernel.apparmor_restrict_unprivileged_userns` is 0, which `bwrap` needs. The job sets that on its own
machine, which is thrown away after.

**A race that a fast machine never showed** (issue 313): a video's stress test looks for an error that ends a start while GStreamer's threads are at work, which 3 to 6 starts of
100 have on a busy computer. It made four starts at once, whatever the machine, and with 24 processors none ended so. Now it makes as many at once as there are processors, and four at least.
On the build machine, where the test had failed, 751, 774 and 827 of 4,800 starts ended so in three runs, each of 30 s (8e9c8c52).

**The samples' caches.** GitHub keeps 10 GB for the repository. On 2026-12-28 it held 11.9, and 5.7 GB of those were what the samples had saved for single pull requests, 823 MB for each APK. The
stress tests' own had been pushed out. The samples save on `main` alone now, as `ci` does.
