//! A Rust port of the xiph Opus audio codec (fixed-point), bit-exact against the
//! reference implementation.
//!
//! # Stability
//!
//! The public API is:
//!
//! - the items re-exported at the crate root: the typed facade ([`Encoder`],
//!   [`Decoder`] and their option enums and error types), the libopus-style
//!   handles ([`OpusEncoder`], [`OpusDecoder`], [`OpusMSEncoder`],
//!   [`OpusMSDecoder`], [`OpusRepacketizer`]) and the `OPUS_*` constants;
//! - the modules `ropus::opus::{decoder, encoder, multistream, repacketizer,
//!   extensions, soft_clip, dred}`.
//!
//! These follow semver. The codec internals (`celt`, `silk`, `dnn`, `types` and
//! `opus::analysis`) are private to the crate.
//!
//! The `unstable-internals` Cargo feature makes them public again. It exists for
//! this repository's own crates (the C ABI shim and the differential harnesses)
//! and is unsupported: it carries no semver guarantee, and anything behind it may
//! change or vanish in any release. If you need something that only it exposes,
//! open an issue describing the use.
//!
//! # Example
//!
//! Encode 20 ms of silence at 48 kHz mono in VOIP mode and decode it back:
//!
//! ```
//! use ropus::{Application, Channels, DecodeMode, Decoder, Encoder};
//!
//! let mut encoder = Encoder::builder(48_000, Channels::Mono, Application::Voip)
//!     .build()
//!     .unwrap();
//! let pcm_in = [0i16; 960]; // 20 ms at 48 kHz mono
//! let mut packet = [0u8; 4000];
//! let len = encoder.encode(&pcm_in, &mut packet).unwrap();
//!
//! let mut decoder = Decoder::new(48_000, Channels::Mono).unwrap();
//! let mut pcm_out = [0i16; 960];
//! let samples = decoder.decode(&packet[..len], &mut pcm_out, DecodeMode::Normal).unwrap();
//! assert_eq!(samples, 960);
//! ```
//!
//! # API layering
//!
//! `ropus` exposes two public API tiers:
//!
//! - **High-level** ([`Encoder`], [`Decoder`]): typed enums ([`DecodeMode`],
//!   [`Channels`], [`Bitrate`], ...), `Result<_, …Error>` error types, hidden
//!   `i32` codes. Use this for new Rust code.
//! - **Low-level** (the `ropus::opus::*` modules listed above, including
//!   [`OpusDecoder`], [`OpusMSDecoder`]): mirrors the libopus C API
//!   verbatim — `bool decode_fec`, `Result<i32, i32>`, raw `i32` channel
//!   counts. Stable, and the basis of the `capi/` crate's byte-identical FFI.
//!
//! Codec-internal DSP helpers are not part of either tier. In particular,
//! callers cannot invoke the unchecked-indexing LPC implementation directly:
//!
//! ```compile_fail
//! let mut output = [0_i16; 2];
//! let signal = [0_i16; 1];
//! let coefficients = [0_i16; 1];
//! ropus::silk::common::silk_lpc_analysis_filter(
//!     &mut output,
//!     &signal,
//!     &coefficients,
//!     2,
//!     1,
//! );
//! ```
//!
//! The low-level layer intentionally retains `bool` for `decode_fec` and bare
//! `i32` errors. There is no high-level multistream facade today; if one is
//! added later it will live alongside [`Encoder`] / [`Decoder`] and use
//! [`DecodeMode`] like [`Decoder`] does.

// Fail the -D warnings gate if a public item exposes a crate-private type.
#![warn(unnameable_types)]
// Clippy allows for C-to-Rust codec port patterns.
// This is a bit-exact port of xiph/opus; these patterns are intentional.
#![allow(
    // C reference uses exact float literals (approximation coefficients, fixed-point
    // conversion inputs) that must be preserved for bit-exactness.
    clippy::excessive_precision,
    clippy::approx_constant,
    // C-style explicit casts kept for clarity and 1:1 correspondence with reference.
    clippy::unnecessary_cast,
    // Unrolled loops and table indexing use `+ 0`, `<< 0`, `0 * stride` for pattern
    // clarity with subsequent iterations.
    clippy::identity_op,
    clippy::erasing_op,
    // C codec functions have many parameters; matching the reference API exactly.
    clippy::too_many_arguments,
    // C-style operator precedence preserved for readability against reference.
    clippy::precedence,
    // C-style range checks and control flow preserved for 1:1 correspondence.
    clippy::manual_range_contains,
    clippy::collapsible_if,
    clippy::collapsible_else_if,
    // C-style manual slice copies with computed indices.
    clippy::manual_memcpy,
    // Port uses Result<_, ()> for C-style error returns.
    clippy::result_unit_err,
    // C-style indexed loops preserved for 1:1 reference correspondence.
    clippy::needless_range_loop,
    // C-style min/max chains preserved for bit-exactness verification.
    clippy::manual_clamp,
    // C-style variable declarations (declare then assign in branches).
    clippy::needless_late_init,
    // C-style assign patterns (x = x + y) preserved for reference readability.
    clippy::assign_op_pattern,
    // C-style boolean and comparison patterns.
    clippy::int_plus_one,
    clippy::nonminimal_bool,
    // C-style let-then-return for clarity in complex expressions.
    clippy::let_and_return,
    // Codec types have complex initialization; new() is preferred over Default.
    clippy::new_without_default,
    // C-style manual loop counters preserved for reference correspondence.
    clippy::explicit_counter_loop,
)]

pub(crate) mod allocation;
pub(crate) mod celt;
pub(crate) mod dnn;
pub mod opus;
pub(crate) mod silk;
pub(crate) mod types;

// Low-level libopus types and integer constants. These mirror the C API and are
// re-exported for advanced users who need finer control than the typed facade
// (`Encoder` / `Decoder` / `Application` / `Bitrate` / `Bandwidth` / `Signal`)
// at the crate root provides; for most callers, prefer those typed wrappers.
pub use opus::decoder::{
    OPUS_BAD_ARG, OPUS_BANDWIDTH_FULLBAND, OPUS_BANDWIDTH_MEDIUMBAND, OPUS_BANDWIDTH_NARROWBAND,
    OPUS_BANDWIDTH_SUPERWIDEBAND, OPUS_BANDWIDTH_WIDEBAND, OPUS_BUFFER_TOO_SMALL,
    OPUS_INTERNAL_ERROR, OPUS_INVALID_PACKET, OPUS_OK, OPUS_UNIMPLEMENTED, OpusDecoder,
};

// Unchecked-indexing hot-path macros.
//
// Used in provably-safe tight inner loops that the C reference has hand-tuned
// with SSE intrinsics:
//   - celt/fft.rs, celt/mdct.rs — FFT butterflies + MDCT rotations
//   - silk/encoder.rs, silk/common.rs — SILK inner loops (NSQ LPC, Burg,
//     autocorrelation, LPC analysis filter) for encoder performance
// Every call site operates under statically-known iteration bounds against
// a slice whose length is at least that bound, and has been fuzzed +
// differential-tested against the C reference with no OOB findings.
// See "2026.04.18 - JRN - restore-unchecked-indexing.md" and the
// encoder-perf follow-up journal.
macro_rules! uc {
    ($slice:expr, $idx:expr) => {
        unsafe { *$slice.get_unchecked($idx) }
    };
}

macro_rules! uc_set {
    ($slice:expr, $idx:expr, $val:expr) => {{
        let uc_idx = $idx;
        let uc_val = $val;
        unsafe { *$slice.get_unchecked_mut(uc_idx) = uc_val }
    }};
}

macro_rules! uc_mut {
    ($slice:expr, $idx:expr) => {
        unsafe { $slice.get_unchecked_mut($idx) }
    };
}

pub(crate) use uc;
pub(crate) use uc_mut;
pub(crate) use uc_set;
