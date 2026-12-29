# What needs a real sound server runs at night (M4, 0019)

The five tests of `pipewire.rs`, in `native-sound`, play to a real PipeWire in a sandbox and record what it was given. CI's machines lack its programs, so there they had left
themselves out. Only a change to `native-sound` ran them, on the development laptop, by hand.

**Now** the night installs those programs and runs the five by `scripts/check/sound.sh`, which fails where one leaves itself out. With a program's name changed, so that it is
missing, the script ends with 1.

**On GitHub's machine all five pass, in 6.4 s** (run 52411676993, by hand on 392b5b9a, Ubuntu 26.04), as on the laptop. Before anyone had tried, this piece held a line that
switched off Ubuntu's lock on namespaces for the whole machine, by sudo, since Ubuntu may refuse `bwrap` one. The lead had it taken out until a refusal was seen. None came, so it was
never needed.

**Two small things with it.** `mise-action` saves its tools on `main` alone, as the Rust caches are saved. And the video's race makes 24 starts at once at most, as many as were tried.

**For the record of the downloads:** the job that a broken Android archive cost, which that page tells of without its number, is 161880909981, the first attempt of run
52339344702.
