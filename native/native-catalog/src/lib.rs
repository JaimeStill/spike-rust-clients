//! The catalog of what a program draws with that a person or the system may add to: the token sets, read from the
//! shipped ones and the system's and the person's folders, the state that chooses among them ([`Themes`]), and the
//! fonts their family stacks name. Icons are to join them.
//!
//! # Purpose
//!
//! Layer 2, platform services (`docs/layers.md`): it reads the system's and the person's folders, and asks the
//! desktop, so that the layers above stay free of input and output. The composition root asks it for a [`Feed`] and
//! hands that to the backend.
//!
//! # Owns, derives, keeps
//!
//! - **Owns** the list of sets ([`Catalog`]), derived from the folders and the shipped sets, stale when a folder
//!   changes; [`Themes`] keeps the last resolved choice (see its module).
//! - **Owns** the shipped faces, Inter and JetBrains Mono (`fonts/`, OFL-1.1, each licence beside it).
//! - **Derives** a [`Fallback`] for each family stack a token set states, resolved as CSS resolves `font-family`:
//!   the first family the machine has, a generic by what the system and the desktop say, else the shipped face of
//!   the stack's kind. It says which family drew the stack and which it lacked, so the result is stated.
//! - **Keeps** the font collection's index of the system's families and the faces it read by name, for as long as
//!   a [`Fonts`] lives; it goes stale when fonts are installed, and nothing reads it again yet.
//!
//! # Queries, commands, events, reactors
//!
//! - **Queries:** [`Themes::resolved`], [`Themes::stacks`], [`Fonts::resolve`] and [`Fonts::feed`] (they read the system's collection lazily, so they take
//!   `&mut`), and [`desktop`], which asks the XDG desktop portal for the desktop's monospace face.
//! - **Commands:** [`Themes::choose`], [`Themes::state`], [`Themes::read_again`].
//! - **Events:** [`Event`], from the outbox [`Themes::events`]. **Reactors:** none; the app watches the folders, and follows the
//!   system's scheme by [`follow_scheme`], which asks the same portal and hears its changes.
//!
//! # Lets through
//!
//! `native-tokens`' types (a [`Resolved`](native_tokens::Resolved) set, its notices), which this reads the files
//! for. Nothing of fontique or zbus: a [`Face`] is its bytes, index, weight and style.
//!
//! # Limits
//!
//! A folder is read for at most [`MAX_FILES`] sets, each at most `native_tokens::MAX_BYTES`. A font folder is read for
//! at most [`MAX_FOLDER_FILES`] files and [`MAX_FOLDER_BYTES`] bytes, found among at most [`MAX_LOOKED_AT`] entries; only a regular file is opened, and
//! only one of at most [`MAX_FACE_BYTES`], measured first. A family is held to [`MAX_FACES`]. Looking for a family's
//! files by name looks at most [`MAX_LOOKED_AT`] entries of the system's font folders. Each limit reached is said in
//! [`Feed::notes`]. The portal is waited for at most [`PORTAL_TIME`], connecting included, and the faces at most
//! [`FONTS_TIME`] from the start, after which the shipped ones are drawn in. [`follow_scheme`] holds nothing up, so it
//! gives each of its calls the 25 seconds that D-Bus's own library does; only its connecting has no limit.

mod appearance;
mod catalog;
mod desktop;
mod fonts;
mod resolving;
mod themes;

pub use appearance::{Following, follow_scheme};
pub use catalog::{Catalog, Listed, MAX_FILES, Source, Warnings};
pub use resolving::{FONTS_TIME, Resolving};
pub use themes::{Event, Themes, Wanted};

pub use desktop::{MONOSPACE_VARIABLE, PORTAL_TIME, desktop, family};
pub use fonts::{
    Desktop, Face, Fallback, Feed, Fonts, MAX_FACE_BYTES, MAX_FACES, MAX_FOLDER_BYTES,
    MAX_FOLDER_FILES, MAX_LOOKED_AT,
};
