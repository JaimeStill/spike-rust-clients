# Windows and the Mac test what meets the system (M4, 0019)

In a pull request, Windows and macOS lint every crate, and build and run the tests of all but `mikoshi-screens` and `mikoshi-preview`. Those two draw, by
code that is the same on each system; Linux tests them, and the night does on all three. No critical base rests on them alone: files, uploads, the
network and the keyboard are held in `mikoshi-state`, `mikoshi-app` and the platform's crates.

`CHECK_EXCLUDE` names the two for `test.sh` and `layered.sh`, and `ci.yml` alone sets it. Clippy still reads their tests on each system, so that what doesn't
compile there is found before the merge.

**CI's cache has to fit.** Cargo gives a dependency the features that the chosen crates ask for. Without the two, `serde_core`, `toml`, `egui_kittest` and
others had fewer, so that all that stands on them would have been built again beside the cache. `cargo tree --workspace -e normal,build,dev -f "{p} [{f}]"`, for each
system with and without the two, showed it. `native-egui`'s `testing` as a dev-dependency of `mikoshi-app` brings them back: what still differs is `read-fonts`
beneath `fontique`, and `rustix` on macOS. Cargo's own way, `resolver.feature-unification`, isn't stable in 1.100.1.

**What is given up:** a fault of drawing or layout that only Windows or a Mac shows is found at night. In nine days there were two such runs, both on the Mac.
