//! A sound file decoded and played: its place, its pause, its seeks, its volume, and how loud it is all along, with no interface.
//!
//! # Purpose
//!
//! It opens a file, says how long it is and what is in it, and plays it on what the system plays sound by: a platform
//! service (layer 2 of `docs/layers.md`). A file is a stranger's: one that lies, is damaged, or is made to do harm ends its
//! own sound by a [`Fault`], and nothing else. What it is built from, and why, is in `docs/decisions/0012-media.md`.
//!
//! # Owns, derives, keeps
//!
//! A [`Player`] owns one sound from its beginning until it is dropped: two threads, the file, and its connection to the sound
//! server, made at the first play. It derives the place that is heard from what the server says that it played. It keeps
//! nothing on the disk.
//!
//! An [`Envelope`] owns a second reading of the same file, from its beginning to its end at once, and derives from it how loud
//! the sound is at each place. A player can't give that: it reads a little ahead of the ear, and nothing in a pause. The two know
//! nothing of each other. An envelope is kept for as long as somebody holds it, and is read anew after.
//!
//! The rules are [`transport::Transport`]'s, which does nothing itself: it is told what happened and the time, and says
//! what to do next. The player's thread does that, with an [`Output`]. The [`Source`] has the other thread, one piece ahead, so
//! that a file which holds it up for ever holds up nothing else.
//!
//! # Queries, commands, events, reactors
//!
//! - **Queries:** [`Decoder::at`] or [`Decoder::open`] read a file's head, off the thread that draws. [`Player::now`] is
//!   asked for each frame that shows it. [`Envelope::known`], [`Envelope::loudest`] and [`Envelope::scale`] may
//!   be, too.
//! - **Commands:** [`Player::play`], [`Player::pause`], [`Player::seek`] and [`Player::volume`]. Each returns at once, and
//!   [`Player::now`] shows it from then on.
//!   [`Envelope::read`] begins one.
//! - **Events:** [`Event::Ended`] and [`Event::Failed`], told once each from the player's own thread, to wake who looks.
//!   [`Player::now`] says the same for as long as it holds. An envelope tells nothing: who draws it looks again while it
//!   is [`Progress::Reading`].
//!
//! # How a video joins
//!
//! What plays takes its samples from a [`Source`], of which [`Decoder`] is one. A video's helper program is to be another:
//! its samples are pieces that carry the number of the seek that they answer and the place of their first frame.
//! [`Source::read`] may wait a moment for one, and says [`Read::Later`] while none has come. The picture then follows [`Player::now`], since sound leads. The number of
//! a seek is given to [`Source::seek`], and is the one that the helper's pictures carry too.
//!
//! [`is_aac_in`] tells by a file's first bytes that it wouldn't be opened, so that nobody fetches the rest.
//!
//! # Lets through
//!
//! Nothing: no type of a decoder's or a sound server's is in its interface.
//!
//! # How a quiet recording is seen
//!
//! [`Envelope::scale`] is what a sound's heights are multiplied by to be drawn, so that a meeting recorded quietly shows where
//! somebody speaks. Established players scale to the highest peak of the whole file: wavesurfer.js by its
//! [`normalize`](https://github.com/katspaugh/wavesurfer.js), and the BBC's audiowaveform by its
//! [`--amplitude-scale auto`](https://github.com/bbc/audiowaveform). Two things differ here, and are ours:
//!
//! - **The loudness is that which one hundredth of a second in a hundred exceeds,** and not the very highest. With the highest,
//!   a single click undoes it for the whole recording. At least one is left out, so in less than a second of sound a click
//!   of more than that one still counts. What is louder is cut off by who draws it.
//! - **It is 8 at the most,** so that the noise of an empty room isn't shown as speech.
//!
//! That one in a hundred is of those that aren't silent, so that a recording of long pauses is scaled by what is between them.
//! Silent is only what no sample of 16 bits but 0 is, under a 260,000th of the loudest there can be. A recording with a constant
//! hum or a room's noise has no silent hundredth: then all of it counts, and what is louder than the hum for less than a
//! hundredth of the recording, 36 seconds in an hour, is taken for a click. It is seen at its full height even so, but the hum
//! is lifted with it, by no more than 8.
//!
//! A recording shows its shape once it is read whole, or its first ten minutes are. A longer one may settle once more, at its
//! end, as much as the rest is louder or quieter than its beginning. Before that there is no factor, and nothing is drawn.
//!
//! # Limits
//!
//! | What | At the most | What a person meets past it |
//! |---|---|---|
//! | A file | [`LONGEST`], 1 GB | It isn't opened: [`Fault::TooLong`] |
//! | Kinds | MP3, FLAC of up to 24 bits, WAV, Vorbis and Opus, by themselves or in Ogg, Matroska, WebM or MP4 | [`Fault::Codec`] by its name, AAC and ALAC among them, or [`Fault::UnknownKind`] |
//! | Rates and channels | 1,000 to 384,000 a second; up to 8, played as 2 | [`Fault::Shape`] |
//! | Read for one piece | 64 MiB of the file, and for a seek twice the file and that | [`Fault::Damaged`] |
//! | What the heads of an MP4's fragments say of tracks | 64 MB in all | [`Fault::Damaged`]; they are counted once, however often they are read |
//! | A Vorbis file's code books | 4 million numbers in all | [`Fault::Damaged`], before they are made |
//! | One piece of work with a file: to open it, a seek, the next samples | [`SLOWEST`], 20 seconds | [`Fault::TooSlow`] |
//! | Without a sample, though it plays, or without an answer of the sound server that is asked to open | 1 second | `is_waiting` in [`Now`], until there is one or it fails |
//! | Files that are stuck at such work | [`MOST_STUCK`], 3 | [`Fault::Stuck`] for any other. A file that is stuck counts until its work ends, and until its player is dropped too, though the work ended late. A sound and its envelope count as two |
//! | A sound whose envelope is read | [`LONGEST_DRAWN`], 12 hours, in 4.4 MB | It plays. Its envelope isn't begun where the file tells its length, and else ends there |
//! | Failures in a row | 1,000 packets that give no sound | [`Fault::Damaged`]; fewer are left out |
//! | A length that is told | 1,000 hours | It is taken as unknown |
//! | Sound ahead of the ear | 200 ms on Linux, 250 ms elsewhere, and never a second | |
//! | What the server may take | 3 seconds to open, for each answer, and to take what is written | [`Fault::ServerGone`] |
//! | The place between two answers | 500 ms by the system's clock | It stands |
//!
//! **A dropped player,** or envelope, returns at once. Its threads end by themselves after the piece of work that each is in: milliseconds,
//! or those 3 seconds where the server hangs. **A decoder that never returns can't be stopped:** its thread, its file and what
//! it takes of the processor stay until the program ends. A person is told after 20 seconds, and past
//! [`MOST_STUCK`] such threads nothing more is begun: that is the third file, where each has an envelope too.
//!
//! **An envelope gives way to the ear.** On Linux its threads have the lowest priority there is, and everywhere they hand over
//! only each 20 ms, so that on one slow core too the sound has what it needs. On macOS, Windows and Android they are as any
//! other, where such a core has short gaps. An hour took 2 to 9 seconds of one core on the laptop that this was made on.
//!
//! **Those 20 seconds are looked at** ten times a second, and a look that comes late counts as a tenth of one: a computer that
//! slept isn't a file that took long, on any system. A disk that gives nothing for 20 seconds is told as the same fault,
//! which so blames neither.
//!
//! **A panic** in a decoder is [`Fault::Damaged`], and one elsewhere on the player's thread [`Fault::Broken`]. This rests on
//! unwinding, so a program that is built with `panic = "abort"` may not use this crate. No sound is ever louder than the
//! file's loudest can be, whatever numbers the file holds.
//!
//! On macOS and Windows a person is still to hear it: `docs/decisions/0012-media.md` has the five minutes that takes.

#[cfg(panic = "abort")]
compile_error!("a damaged sound is held to itself by unwinding: build with panic = \"unwind\"");

mod decoder;
mod desk;
mod envelope;
mod fault;
mod feed;
mod fit;
mod gain;
mod laid;
mod output;
mod player;
#[cfg(target_os = "linux")]
mod pulse;
#[cfg(any(target_os = "macos", target_os = "windows", test))]
mod ring;
mod shape;
mod source;
#[cfg(any(target_os = "macos", target_os = "windows"))]
mod system;
pub mod transport;

pub use decoder::{Decoder, is_aac_in};
pub use desk::{Ear, Now};
pub use envelope::{Envelope, Known, LONGEST_DRAWN, Progress};
pub use fault::Fault;
pub use feed::{MOST_STUCK, SLOWEST};
pub use fit::Fit;
pub use output::{Output, Speaker};
pub use player::{Player, Watch};
#[cfg(target_os = "linux")]
pub use pulse::System;
pub use shape::Shape;
pub use source::{Piece, Read, Source};
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub use system::System;

/// The longest file that is opened, in bytes: 1 GB.
pub const LONGEST: u64 = 1_000_000_000;

/// Whether a sound plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// It stands at its place.
    Paused,
    /// It plays, or is about to within milliseconds.
    Playing,
    /// It was heard to its end, and stands there.
    Ended,
    /// It stopped at its place, by this fault.
    Failed(Fault),
}

/// What a player tells of its own accord.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// The last of it was heard.
    Ended,
    /// It stopped.
    Failed(Fault),
}
