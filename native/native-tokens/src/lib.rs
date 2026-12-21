//! Token sets, read from TOML, and the shade arithmetic that resolves and checks a palette. No UI
//! framework and no platform code, so that it can compile to WebAssembly for the web client,
//! which is to apply a resolved set to its CSS tokens at runtime as the native client does.
//!
//! A set is a named file of values that says which set it `extends` and states only what
//! differs; see `context/tokens.md` §3, and the shipped sets in `sets/`. A person's sets are read
//! by the same parser as the shipped ones, and a damaged or missing set never fails: the default
//! stands in, and a [`Notice`] names the file and line.
//!
//! What this crate owns, derives, and keeps (C14):
//!
//! - **Owns** the rules: the schema of a set file (`context/tokens.md` §3), the order in which unstated steps
//!   are worked out ([`resolve`]), and the read-against table the check is generated from
//!   ([`READ`], [`APART`], [`HUES_APART`]), with each hue's band ([`BANDS`], measured by the
//!   script from reference palettes). Also the shipped set files, though not their values'
//!   making: `native/native-tokens/tools/palettes.py --emit` authors the palettes, making missing hues, and
//!   writes them into the files, which then state the results. Each set file owns the values it
//!   states.
//! - **Derives** a [`Resolved`] from [`Sets`] and a [`Choice`]: the merged chain, `bg.hover`,
//!   each hue's tint, stroke, ink, and on, the roles, and the check's findings. Only [`resolve`]
//!   makes a [`Palette`].
//! - **Keeps** nothing it derives. [`Sets`] keeps each set as parsed, and the shipped default
//!   complete, which go stale only when a caller inserts a set again.

mod catalog;
mod check;
mod color;
mod names;
mod palette;
mod set;
mod sets;

pub use catalog::{Catalog, Listed, MAX_FILES, Source, Warnings};
pub use check::{
    APART, Against, BANDS, Fault, Finding, HUES_APART, Measure, READ, Rule, Subject, TONES, band,
    check, in_band,
};
pub use color::Color;
pub use names::{Hue, Neutral, Role, Scheme, Step, Token};
pub use palette::{Character, Palette, Roles, Stated, StatedHue, resolve};
pub use set::{FORMAT, MAX_BYTES, MAX_NOTICES, Notice, Problem};
pub use sets::{
    Choice, DEFAULT, DEFAULT_PALETTE, Families, Leading, Letters, MAX_DEPTH, Resolved, Sets, Space,
};
