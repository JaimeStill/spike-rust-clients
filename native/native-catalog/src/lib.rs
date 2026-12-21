//! The catalog of what a program draws with that a person or the system may add to: for now its fonts; the token
//! sets' folders and the theme state are to move here from `native-tokens` and `native-components` (decision 0008,
//! step 3), and icons to join them.
//!
//! # Purpose
//!
//! Layer 2, platform services (`docs/layers.md`): it reads the system's and the person's folders, and asks the
//! desktop, so that the layers above stay free of input and output. The composition root asks it for a [`Feed`] and
//! hands that to the backend.
//!
//! # Owns, derives, keeps
//!
//! - **Owns** the shipped faces, Inter and JetBrains Mono (`fonts/`, OFL-1.1, each licence beside it).
//! - **Derives** a [`Fallback`] for each family stack a token set states, resolved as CSS resolves `font-family`:
//!   the first family the machine has, a generic by what the system and the desktop say, else the shipped face of
//!   the stack's kind. It says which family drew the stack and which it lacked, so the result is stated.
//! - **Keeps** the font collection's index of the system's families and the faces it read by name, for as long as
//!   a [`Fonts`] lives; it goes stale when fonts are installed, and nothing reads it again yet.
//!
//! # Queries, commands, events, reactors
//!
//! - **Queries:** [`Fonts::resolve`] and [`Fonts::feed`] (they read the system's collection lazily, so they take
//!   `&mut`), and [`desktop`], which asks the XDG desktop portal for the desktop's monospace face.
//! - **Commands:** none; [`Fonts::read`] and [`Fonts::shipped`] make one.
//! - **Events and reactors:** none yet.
//!
//! # Lets through
//!
//! Nothing of fontique or zbus: a [`Face`] is its bytes, index, weight and style.
//!
//! # Limits
//!
//! A face over [`MAX_FACE_BYTES`] is passed over, and a family is held to [`MAX_FACES`]. Looking for a family's
//! files by name looks at most 20,000 entries of the system's font folders. The portal is waited for at most
//! [`PORTAL_TIME`].

mod desktop;
mod fonts;

pub use desktop::{MONOSPACE_VARIABLE, PORTAL_TIME, desktop, family};
pub use fonts::{Desktop, Face, Fallback, Feed, Fonts, MAX_FACE_BYTES, MAX_FACES};
