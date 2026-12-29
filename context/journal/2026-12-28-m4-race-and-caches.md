# A race that every machine shows, and caches on main alone (M4, 0019)

**A race that a fast machine never showed** (issue 313): a video's stress test looks for an error that ends a start while GStreamer's threads are at work, which 3 to 6 starts of
100 have on a busy computer. It made four starts at once, whatever the machine, and with 24 processors none ended so. Now it makes as many at once as there are processors, and four at least. GitHub's
own machines have few processors, so there it is four at once and 800 starts, as before: 45 of them ended so in main's run of tonight (52406847548).
On the build machine, where the test had failed, 751, 774 and 827 of 4,800 starts ended so in three runs, each of 30 s (8e9c8c52).

**The samples' caches.** GitHub keeps 10 GB for the repository. On 2026-12-28 it held 11.9, and 5.7 GB of those were what the samples had saved for single pull requests, 823 MB for each APK. The
stress tests' own had been pushed out. The samples save on `main` alone now, as `ci` does.
