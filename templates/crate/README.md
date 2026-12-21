# The crate template

Every new crate is born from this directory: `mise run crate:new -- WORKSPACE NAME "DESCRIPTION"` copies it into
`native/` or `mikoshi/`, as `NAME`, and names it in that workspace's table. Its `lib.rs` opens with the sections
every crate's documentation fills in, its tests are one binary in `tests/it/` with what they share in `support/`,
and every dependency takes its version from the workspace's table.
