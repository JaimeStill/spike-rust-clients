# 2026-12-28: downloads in CI that crawl or fail

Twice in a day a job was lost to a download. `scripts/ci/linux.sh` took 18 minutes against 29 s in another run, 142 MB of packages at
143 kB/s, and the job was cut off at its limit. The emulator failed at 34 s with "Error on ZipFile unknown archive", a broken Android
system image.

- **Packages:** `scripts/ci/apt.sh` tries three times, with a limit of 60 s for the lists and 120 s for the packages. What an attempt has
  fetched is kept, so the next goes on from there. GitHub's runners list Azure's mirror first and Ubuntu's own after it, and apt turns to the
  second only where the first fails, not where it crawls. So after a try that failed, Azure's line goes from that list. Everything is fetched
  before anything is installed (`--download-only`, then `--no-download`), so no limit cuts off an installation. In that slow run the packages
  from Microsoft's own server came quickly, so the mirror was slow and not the runner.
- **The Android system image:** `bakeoff/egui-android/ci/sdk.sh` tries `sdkmanager` three times, 300 s each, and removes what it left half
  fetched in between.
- **CI's cache was considered and left:** it is full, 10.1 GB of 10, so an image of a gigabyte in it would push out the Rust caches,
  which save more.
- **No check is weaker:** apt and `sdkmanager` still check the signature or the checksum of all that they install.
- **Beside it:** cargo-deny began to refuse `zbus` 5.19.0 in `bakeoff/egui` for RUSTSEC-2026-0724, so its lock has 5.19.1.

**Tested:** `scripts/check/test_downloads.py`, by stand-ins for `apt-get` and `sdkmanager`: that crawl, that fail, that fail each time, and that
leave a broken archive. Six faults were planted, and each failed its test. In CI itself, by a commit that cut the first try off on purpose and was
reverted (run 52347038056): apt, cut off after 1 s with 83 of 116 MB still to get, was finished by the second try from Ubuntu's own server in
23 s; `sdkmanager`, cut off after 20 s, was installed whole by the second in 35 s.

**What the tests didn't hold** was found by the review (issue 354), and has a test each now: the number of tries, the limit of each call by its
number, a list that hangs, and that no other script or workflow names `apt-get` or `sdkmanager`. Nine faults were planted, among them the review's
six tries and no limit on the lists, and each failed a test. apt's message said that a package came too late also where there is no such package; it
says only that the try failed.

**`sdkmanager` does fail on a broken archive,** which the remedy rests on. The log of the job that was lost shows it
(`android` run 52339344702, first attempt, job 161880909981): the script then ran
`yes | sdkmanager --install …` under `set -e`, and ended with 1 a tenth of a second after the warning "Error on ZipFile unknown archive", without a
word of `avdmanager`, which comes next.

**Left:** no archive has come broken in CI since, so that the second try mends it there is shown only by the stand-in.
