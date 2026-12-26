//! A video played on Linux: its pictures as they fall due, its sound in time with them, and why it doesn't play.
//!
//! # Purpose
//!
//! It opens a file, starts a [`Helper`] for it that decodes, and gives the screen the picture for the place that is heard:
//! a platform service (layer 2 of `docs/layers.md`). The helper is a program of its own, `native-video-helper`, which the
//! kernel confines before it loads the system's GStreamer: a file is a stranger's, and that is much code that reads it.
//! What it is built from, and why, is in `docs/decisions/0012-media.md`. On macOS and Windows [`Video::open`] answers
//! [`Trouble::NotHere`], by the same types.
//!
//! # Owns, derives, keeps
//!
//! A [`Video`] owns one file from its opening until it is dropped: the helper, a thread that reads what it says, and a
//! [`native_sound::Player`] for its sound. It derives which picture is due from the place that is heard, since sound
//! leads. Without sound, without a decoder for it, or once the sound server is gone, the system's clock leads, and
//! [`Now::sound`] says so; the next play tries that server again. Once a video failed it plays no more, and its place may
//! still be moved, for whoever opens the file anew from there. It keeps nothing on the disk, nor what [`Helper::asks`]
//! answered: who asked does, and asks again when a person tries again.
//!
//! # Queries, commands, events, reactors
//!
//! - **Queries:** [`Video::open`] and [`Helper::asks`] block their thread for up to twice [`SLOWEST`], 20 seconds, so a worker calls
//!   them, and never the thread that draws.
//!   [`Video::now`] is asked for each frame of the screen that shows it. The second says, before there is a file, whether
//!   video plays here at all and which kinds ([`Answer`]); [`Kinds::of`] what that means for one media type.
//! - **Commands:** [`Video::play`], [`Video::pause`], [`Video::seek`] and [`Video::volume`]. Each returns at once.
//! - **Events:** what `wake` was given for: a picture that was waited for came, the video ended, or it failed.
//!   [`Video::now`] says which.
//!
//! # Lets through
//!
//! `native-sound`'s [`Speaker`](native_sound::Speaker) and [`Fault`](native_sound::Fault): what plays the sound is given
//! by the caller, and what its server did is told as it says it. Nothing of GStreamer's.
//!
//! # Limits
//!
//! | What | At the most | What a person meets past it |
//! |---|---|---|
//! | A file | [`LONGEST`](native_sound::LONGEST), 1 GB | [`Trouble::TooLong`] |
//! | A picture | [`LARGEST`] pixels, and [`WIDEST`] on a side | [`Trouble::TooLarge`] |
//! | Ahead of the eye and the ear | 4 pictures and 3.2 seconds of sound ([`wire::AHEAD`]) | The helper is ended if it sends more: [`Trouble::Broken`] |
//! | Without a word, though it was asked for more | [`SLOWEST`], 10 seconds | The helper is ended: [`Trouble::TooSlow`] |
//! | The helper's memory | 1 GB, set by itself | It ends: [`Trouble::Lost`] |
//! | A picture made for high brightness | Shown in 8 bits, with no tone mapping | [`Colours::is_hdr`] |
//!
//! **What is asked before there is a file** is which decoders are there, and not whether they work: a [`Kind`] that is there may
//! still fail with a file, and then [`Video::open`] says so.
//!
//! **A video that nobody looks at** goes on: a window that isn't in view draws nothing and asks for no picture. The thread that
//! reads the helper keeps the pictures at the place that is heard, and drops those that are past, so [`Video::now`] has the right one
//! at once when somebody looks again. They are decoded all the same.
//!
//! **A dropped video** returns at once. Its helper is ended within milliseconds, by the thread that reads it; one whose
//! program was killed ends by itself, since its socket closes.
//!
//! **The helper is found beside the program that runs,** never by the system's search for programs. What stands there and
//! says another version is refused. That is no guard against one who can write there: they could as well change the
//! program itself.

mod frame;
mod helper;
mod kinds;
mod now;
pub mod packages;
mod trouble;
#[cfg_attr(target_os = "linux", path = "video.rs")]
#[cfg_attr(not(target_os = "linux"), path = "elsewhere.rs")]
mod video;
pub mod wire;

#[cfg(target_os = "linux")]
mod clock;
#[cfg(target_os = "linux")]
mod held;
#[cfg(target_os = "linux")]
mod link;
#[cfg(target_os = "linux")]
mod track;

pub use frame::{Colours, Frame, Matrix, Turn, half};
pub use helper::Helper;
pub use kinds::{Answer, Kind, Kinds, Named, Outlook};
pub use now::{Now, Picture, Sound, State};
pub use trouble::{Missing, Trouble};
pub use video::Video;

use std::time::Duration;

/// The most pixels of a picture: 8K.
pub const LARGEST: u64 = WIDEST as u64 * LARGEST_HEIGHT as u64;
/// The most pixels on a side.
pub const WIDEST: u32 = 8_192;
const LARGEST_HEIGHT: u32 = 4_320;

/// How long the helper may show no sign, though something is asked of it. A slow disk that has the decoders is far from it.
pub const SLOWEST: Duration = Duration::from_secs(10);
