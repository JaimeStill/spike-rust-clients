# The trust store's test builds no more than the tests before it (M4)

`scripts/check/trust.sh` runs one test, which has the system trust an authority and takes it out again. It built every package of `mikoshi/`, as the step before it did. Since pull
requests leave `mikoshi-screens` and `mikoshi-preview` out on Windows and macOS, that was the only thing that still built their tests there: 4m30s on Windows and 6m43s on macOS, for a
test of a few seconds (run 52423650874).

**Now** `CHECK_EXCLUDE` stands at the job, once, and the step leaves out what the tests before it do. The test itself runs on each system as before, and the night and Linux leave nothing out. Where a plan names
only some crates, one small crate is built again, in 0.3 s here (`mikoshi-fixture`).
