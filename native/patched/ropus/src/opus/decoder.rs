//! Opus Decoder — top-level Opus decoding entry point.
//!
//! Ported from: reference/src/opus_decoder.c, reference/src/opus.c
//! Fixed-point path (non-RES24, non-QEXT).
//!
//! Neural PLC (LPCNet + FARGAN) is wired in here for Stage 7b. It only
//! activates on lost frames after `set_dnn_blob` has successfully loaded
//! weights; the classical (noise / periodic) PLC is still used for
//! frames where DNN synthesis isn't selected.

use crate::allocation::{try_box, try_vec_with_len};
use crate::celt::decoder::CeltDecoder;
use crate::celt::math_ops::celt_exp2;
use crate::celt::range_coder::RangeDecoder;
use crate::dnn::lpcnet::LPCNetPLCState;
use crate::silk::decoder::{SilkDecControl, SilkDecoder, silk_decode};
use crate::types::*;

use super::{checked_sample_count, max_frame_size};

// ===========================================================================
// Constants
// ===========================================================================

// Mode constants (from opus_private.h)
pub const MODE_SILK_ONLY: i32 = 1000;
pub const MODE_HYBRID: i32 = 1001;
pub const MODE_CELT_ONLY: i32 = 1002;

// Bandwidth constants (from opus_defines.h)
pub const OPUS_BANDWIDTH_NARROWBAND: i32 = 1101;
pub const OPUS_BANDWIDTH_MEDIUMBAND: i32 = 1102;
pub const OPUS_BANDWIDTH_WIDEBAND: i32 = 1103;
pub const OPUS_BANDWIDTH_SUPERWIDEBAND: i32 = 1104;
pub const OPUS_BANDWIDTH_FULLBAND: i32 = 1105;

// Error codes (from opus_defines.h)
pub const OPUS_OK: i32 = 0;
pub const OPUS_BAD_ARG: i32 = -1;
pub const OPUS_ALLOC_FAIL: i32 = -7;
pub const OPUS_BUFFER_TOO_SMALL: i32 = -2;
pub const OPUS_INTERNAL_ERROR: i32 = -3;
pub const OPUS_INVALID_PACKET: i32 = -4;
pub const OPUS_UNIMPLEMENTED: i32 = -5;

/// Maximum frames per packet (48 × 2.5ms = 120ms).
pub const MAX_FRAMES: usize = 48;

/// Gain conversion factor: ln(10)/(20*256*ln(2)) in Q25.
const GAIN_SCALE_Q25: i32 = qconst16(6.48814081e-4, 25);

// ===========================================================================
// Packet Utilities (from opus.c and opus_decoder.c)
// ===========================================================================

/// Parse a frame size field from the bitstream.
/// Returns `(bytes_consumed, frame_size)`. On error, returns `(-1, -1)`.
/// Matches C `parse_size`.
fn parse_size(data: &[u8], len: i32) -> (i32, i16) {
    if len < 1 {
        return (-1, -1);
    }
    if data[0] < 252 {
        (1, data[0] as i16)
    } else if len < 2 {
        (-1, -1)
    } else {
        (2, 4 * data[1] as i16 + data[0] as i16)
    }
}

/// Get the number of audio samples per frame from the TOC byte.
/// Matches C `opus_packet_get_samples_per_frame`; an empty `data` returns
/// `OPUS_BAD_ARG` (C would read out of bounds).
pub fn opus_packet_get_samples_per_frame(data: &[u8], fs: i32) -> i32 {
    let Some(&toc) = data.first() else {
        return OPUS_BAD_ARG;
    };
    if toc & 0x80 != 0 {
        // CELT-only: bits 4-3 select 2.5/5/10/20ms
        let audiosize = ((toc >> 3) & 0x3) as i32;
        (fs << audiosize) / 400
    } else if (toc & 0x60) == 0x60 {
        // Hybrid: bit 3 selects 10/20ms
        if toc & 0x08 != 0 { fs / 50 } else { fs / 100 }
    } else {
        // SILK-only: bits 4-3 select 10/20/40/60ms
        let audiosize = ((toc >> 3) & 0x3) as i32;
        if audiosize == 3 {
            fs * 60 / 1000
        } else {
            (fs << audiosize) / 100
        }
    }
}

/// Determine codec mode from the TOC byte.
/// Matches C `opus_packet_get_mode`.
fn opus_packet_get_mode(data: &[u8]) -> i32 {
    if data[0] & 0x80 != 0 {
        MODE_CELT_ONLY
    } else if (data[0] & 0x60) == 0x60 {
        MODE_HYBRID
    } else {
        MODE_SILK_ONLY
    }
}

/// Get bandwidth from the TOC byte.
/// Matches C `opus_packet_get_bandwidth`; an empty `data` returns
/// `OPUS_INVALID_PACKET` (C would read out of bounds).
pub fn opus_packet_get_bandwidth(data: &[u8]) -> i32 {
    let Some(&toc) = data.first() else {
        return OPUS_INVALID_PACKET;
    };
    if toc & 0x80 != 0 {
        // CELT-only
        let bw = OPUS_BANDWIDTH_MEDIUMBAND + ((toc >> 5) & 0x3) as i32;
        if bw == OPUS_BANDWIDTH_MEDIUMBAND {
            OPUS_BANDWIDTH_NARROWBAND
        } else {
            bw
        }
    } else if (toc & 0x60) == 0x60 {
        // Hybrid
        if toc & 0x10 != 0 {
            OPUS_BANDWIDTH_FULLBAND
        } else {
            OPUS_BANDWIDTH_SUPERWIDEBAND
        }
    } else {
        // SILK-only
        OPUS_BANDWIDTH_NARROWBAND + ((toc >> 5) & 0x3) as i32
    }
}

/// Get number of channels from the TOC byte.
/// Matches C `opus_packet_get_nb_channels`; an empty `data` returns
/// `OPUS_INVALID_PACKET` (C would read out of bounds).
pub fn opus_packet_get_nb_channels(data: &[u8]) -> i32 {
    let Some(&toc) = data.first() else {
        return OPUS_INVALID_PACKET;
    };
    if toc & 0x4 != 0 { 2 } else { 1 }
}

/// Get number of frames in a packet.
/// Matches C `opus_packet_get_nb_frames`.
pub fn opus_packet_get_nb_frames(packet: &[u8]) -> Result<i32, i32> {
    if packet.is_empty() {
        return Err(OPUS_BAD_ARG);
    }
    match packet[0] & 0x3 {
        0 => Ok(1),
        3 => {
            if packet.len() < 2 {
                Err(OPUS_INVALID_PACKET)
            } else {
                Ok((packet[1] & 0x3F) as i32)
            }
        }
        _ => Ok(2),
    }
}

/// Get total number of samples in a packet at the given sample rate.
/// Matches C `opus_packet_get_nb_samples`.
pub fn opus_packet_get_nb_samples(packet: &[u8], fs: i32) -> Result<i32, i32> {
    let count = opus_packet_get_nb_frames(packet)?;
    let samples = count * opus_packet_get_samples_per_frame(packet, fs);
    // Can't have more than 120 ms
    if samples * 25 > fs * 3 {
        Err(OPUS_INVALID_PACKET)
    } else {
        Ok(samples)
    }
}

/// Padding extraction output for `opus_packet_parse_impl_with_padding`.
///
/// `offset` is the byte index into the input `data` slice where the padding
/// region (after the final frame) begins; `len` is the padding length. When
/// `len == 0` the offset is meaningless and typically set to 0.
#[derive(Clone, Copy, Debug)]
pub struct PaddingInfo {
    pub offset: usize,
    pub len: i32,
}

/// Packet parse implementation. Returns frame count (positive) or negative
/// error code. On success, `out_toc` is set, `sizes[0..count]` are the frame
/// sizes, and `payload_offset` points to the first frame byte within `data`
/// (each subsequent frame follows at `payload_offset + sum(sizes[0..i])`).
///
/// Matches C `opus_packet_parse_impl`.
pub fn opus_packet_parse_impl(
    data: &[u8],
    len: i32,
    self_delimited: bool,
    out_toc: &mut u8,
    sizes: &mut [i16; MAX_FRAMES],
    payload_offset: &mut i32,
    packet_offset: Option<&mut i32>,
) -> i32 {
    opus_packet_parse_impl_with_padding(
        data,
        len,
        self_delimited,
        out_toc,
        sizes,
        payload_offset,
        packet_offset,
        None,
    )
}

/// As `opus_packet_parse_impl` but also emits the padding region offset/length
/// when `padding` is `Some`. Matches the full C signature documented in
/// `reference/src/opus_private.h:208-212`.
pub fn opus_packet_parse_impl_with_padding(
    data: &[u8],
    len: i32,
    self_delimited: bool,
    out_toc: &mut u8,
    sizes: &mut [i16; MAX_FRAMES],
    payload_offset: &mut i32,
    packet_offset: Option<&mut i32>,
    padding: Option<&mut PaddingInfo>,
) -> i32 {
    // Mirror C: zero padding output up-front so error paths see cleared values
    // (reference/src/opus.c:240-244).
    let padding = if let Some(p) = padding {
        p.offset = 0;
        p.len = 0;
        Some(p)
    } else {
        None
    };

    if len < 0 {
        return OPUS_BAD_ARG;
    }
    if len == 0 {
        return OPUS_INVALID_PACKET;
    }
    let len_usize = len as usize;
    if len_usize > data.len() {
        return OPUS_BAD_ARG;
    }
    let data = &data[..len_usize];

    let framesize = opus_packet_get_samples_per_frame(data, 48000);

    let mut pos: usize = 0;
    let mut remaining = len;
    let mut pad: i32 = 0;

    let toc = data[0];
    pos += 1;
    remaining -= 1;
    let mut last_size = remaining;
    let mut cbr = false;

    let count: i32;

    match toc & 0x3 {
        // One frame
        0 => {
            count = 1;
        }
        // Two CBR frames
        1 => {
            count = 2;
            cbr = true;
            if !self_delimited {
                if remaining & 0x1 != 0 {
                    return OPUS_INVALID_PACKET;
                }
                last_size = remaining / 2;
                // If last_size doesn't fit in size[0], we'll catch it later
                sizes[0] = last_size as i16;
            }
        }
        // Two VBR frames
        2 => {
            count = 2;
            let (bytes, sz) = parse_size(&data[pos..], remaining);
            if sz < 0 {
                return OPUS_INVALID_PACKET;
            }
            remaining -= bytes;
            pos += bytes as usize;
            if sz as i32 > remaining {
                return OPUS_INVALID_PACKET;
            }
            sizes[0] = sz;
            last_size = remaining - sz as i32;
        }
        // Multiple CBR/VBR frames (code 3)
        _ => {
            if remaining < 1 {
                return OPUS_INVALID_PACKET;
            }
            let ch = data[pos];
            pos += 1;
            remaining -= 1;
            count = (ch & 0x3F) as i32;
            if count <= 0 || framesize * count > 5760 {
                return OPUS_INVALID_PACKET;
            }
            // Padding flag (bit 6)
            if ch & 0x40 != 0 {
                loop {
                    if remaining <= 0 {
                        return OPUS_INVALID_PACKET;
                    }
                    let p = data[pos];
                    pos += 1;
                    remaining -= 1;
                    let tmp = if p == 255 { 254 } else { p as i32 };
                    remaining -= tmp;
                    pad += tmp;
                    if p != 255 {
                        break;
                    }
                }
            }
            if remaining < 0 {
                return OPUS_INVALID_PACKET;
            }
            // VBR flag (bit 7): cbr = !(ch & 0x80)
            cbr = (ch & 0x80) == 0;
            if !cbr {
                // VBR case
                last_size = remaining;
                for i in 0..count as usize - 1 {
                    let (bytes, sz) = parse_size(&data[pos..], remaining);
                    if sz < 0 {
                        return OPUS_INVALID_PACKET;
                    }
                    remaining -= bytes;
                    pos += bytes as usize;
                    if sz as i32 > remaining {
                        return OPUS_INVALID_PACKET;
                    }
                    sizes[i] = sz;
                    last_size -= bytes + sz as i32;
                }
                if last_size < 0 {
                    return OPUS_INVALID_PACKET;
                }
            } else if !self_delimited {
                // CBR case
                last_size = remaining / count;
                if last_size * count != remaining {
                    return OPUS_INVALID_PACKET;
                }
                for i in 0..count as usize - 1 {
                    sizes[i] = last_size as i16;
                }
            }
        }
    }

    // Self-delimited framing has an extra size for the last frame
    if self_delimited {
        let (bytes, sz) = parse_size(&data[pos..], remaining);
        if sz < 0 {
            return OPUS_INVALID_PACKET;
        }
        remaining -= bytes;
        pos += bytes as usize;
        if sz as i32 > remaining {
            return OPUS_INVALID_PACKET;
        }
        sizes[count as usize - 1] = sz;
        // For CBR packets, apply the size to all the frames
        if cbr {
            if sz as i32 * count > remaining {
                return OPUS_INVALID_PACKET;
            }
            for i in 0..count as usize - 1 {
                sizes[i] = sz;
            }
        } else if bytes + sz as i32 > last_size {
            return OPUS_INVALID_PACKET;
        }
    } else {
        // Because it's not encoded explicitly, it's possible the size of the
        // last packet (or all the packets, for the CBR case) is larger than
        // 1275. Reject them here.
        if last_size > 1275 {
            return OPUS_INVALID_PACKET;
        }
        sizes[count as usize - 1] = last_size as i16;
    }

    *payload_offset = pos as i32;
    *out_toc = toc;

    // Advance past all frames to compute packet_offset
    let mut frame_end = pos;
    for i in 0..count as usize {
        frame_end += sizes[i] as usize;
    }

    if let Some(pad_info) = padding {
        pad_info.offset = frame_end;
        pad_info.len = pad;
    }

    if let Some(pkt_off) = packet_offset {
        *pkt_off = pad + frame_end as i32;
    }

    count
}

/// Check if a packet contains LBRR (FEC) data.
/// Matches C `opus_packet_has_lbrr`.
pub fn opus_packet_has_lbrr(packet: &[u8], len: i32) -> Result<bool, i32> {
    if len < 0 {
        return Err(OPUS_BAD_ARG);
    }
    if len == 0 {
        return Err(OPUS_INVALID_PACKET);
    }
    let len_usize = len as usize;
    if len_usize > packet.len() {
        return Err(OPUS_BAD_ARG);
    }
    let packet = &packet[..len_usize];
    let packet_mode = opus_packet_get_mode(packet);
    if packet_mode == MODE_CELT_ONLY {
        return Ok(false);
    }
    let packet_frame_size = opus_packet_get_samples_per_frame(packet, 48000);
    let nb_frames = if packet_frame_size > 960 {
        packet_frame_size / 960
    } else {
        1
    };
    let packet_stream_channels = opus_packet_get_nb_channels(packet);

    let mut toc = 0u8;
    let mut sizes = [0i16; MAX_FRAMES];
    let mut payload_offset = 0i32;
    let count = opus_packet_parse_impl(
        packet,
        len,
        false,
        &mut toc,
        &mut sizes,
        &mut payload_offset,
        None,
    );
    if count <= 0 {
        return Err(count);
    }
    if sizes[0] == 0 {
        return Ok(false);
    }
    let frame0 = &packet[payload_offset as usize..];
    let mut lbrr = ((frame0[0] >> (7 - nb_frames)) & 0x1) != 0;
    if packet_stream_channels == 2 {
        lbrr = lbrr || ((frame0[0] >> (6 - 2 * nb_frames)) & 0x1) != 0;
    }
    Ok(lbrr)
}

// ===========================================================================
// smooth_fade helper
// ===========================================================================

/// Crossfade between two audio buffers using the squared MDCT window.
/// Matches C `smooth_fade` (fixed-point, non-RES24 path).
///
/// `in1` and `in2` must NOT alias `out`. Caller must copy if needed.
fn smooth_fade(
    in1: &[i16],
    in2: &[i16],
    out: &mut [i16],
    overlap: i32,
    channels: i32,
    window: &[i16],
    fs: i32,
) {
    let inc = (48000 / fs) as usize;
    for c in 0..channels as usize {
        for i in 0..overlap as usize {
            let w = window[i * inc] as i32;
            // Square the window: w² in Q15
            let w = mult16_16_q15(w, w);
            let idx = i * channels as usize + c;
            // out = w * in2 + (1-w) * in1, result >>15 back to Q0
            out[idx] = shr32(
                mac16_16(mult16_16(w, in2[idx] as i32), Q15ONE - w, in1[idx] as i32),
                15,
            ) as i16;
        }
    }
}

// ===========================================================================
// DRED FEC state (stub — full DRED decoder not yet ported)
// ===========================================================================

// ===========================================================================
// OpusDecoder struct
// ===========================================================================

/// Opus decoder state.
///
/// Wraps SILK and CELT sub-decoders, handling mode switching, redundancy,
/// PLC, FEC, and gain application.
pub struct OpusDecoder {
    // --- Immutable after init ---
    channels: i32,
    fs: i32,

    // --- Sub-decoders ---
    silk_dec: SilkDecoder,
    celt_dec: CeltDecoder,

    // --- SILK decoder control (persisted for prev_pitch_lag) ---
    dec_control: SilkDecControl,

    // --- Configuration ---
    decode_gain: i32,
    complexity: i32,
    ignore_extensions: bool,

    // --- Dynamic state (cleared on reset) ---
    stream_channels: i32,
    bandwidth: i32,
    mode: i32,
    prev_mode: i32,
    frame_size: i32,
    prev_redundancy: bool,
    last_packet_duration: i32,
    range_final: u32,

    // Reused by decode_float so the audio-thread wrapper does not allocate a
    // temporary integer PCM buffer for every packet.
    decode_float_scratch: Vec<i16>,

    // --- Neural PLC / DRED FEC state ---
    // Boxed so adding this field doesn't grow `OpusDecoder`'s stack
    // footprint by the full LPCNet state (several tens of KB of arrays
    // plus any loaded weights). A stack-sized decoder matters for
    // embedded callers and keeps `opus_decoder_create` equivalents cheap.
    lpcnet: Box<LPCNetPLCState>,
}

// ===========================================================================
// OpusDecoder implementation
// ===========================================================================

impl OpusDecoder {
    /// Like C `opus_decode`, accept any positive frame_size: a packet
    /// decodes to its own duration and PLC fills the request. The caller's
    /// slice is the only upper bound, checked against the returned count.
    fn validate_frame_size(&self, frame_size: i32) -> Result<usize, i32> {
        if frame_size <= 0 {
            return Err(OPUS_BAD_ARG);
        }
        checked_sample_count(frame_size, self.channels).ok_or(OPUS_BAD_ARG)
    }

    /// Create and initialize a new Opus decoder.
    /// `fs`: output sample rate (8000, 12000, 16000, 24000, or 48000).
    /// `channels`: 1 (mono) or 2 (stereo).
    /// Matches C `opus_decoder_create` + `opus_decoder_init`.
    pub fn new(fs: i32, channels: i32) -> Result<Self, i32> {
        if (fs != 48000 && fs != 24000 && fs != 16000 && fs != 12000 && fs != 8000)
            || (channels != 1 && channels != 2)
        {
            return Err(OPUS_BAD_ARG);
        }

        let mut celt_dec = CeltDecoder::try_new(fs, channels)?;
        // Keep the nested CELT decoder's PLC-quality gate in sync with the
        // public Opus decoder state. Without this, a fresh Opus decoder reports
        // complexity 0 while CELT starts at 5 and can take neural PLC by default.
        let _ = celt_dec.set_complexity(0);
        let silk_dec = SilkDecoder::try_new().map_err(|_| OPUS_ALLOC_FAIL)?;
        let max_frame_size = max_frame_size(fs).ok_or(OPUS_BAD_ARG)?;
        let scratch_samples = checked_sample_count(max_frame_size, channels).ok_or(OPUS_BAD_ARG)?;
        let decode_float_scratch =
            try_vec_with_len(scratch_samples, 0i16).map_err(|_| OPUS_ALLOC_FAIL)?;

        let dec_control = SilkDecControl {
            n_channels_api: channels as usize,
            n_channels_internal: channels as usize,
            api_sample_rate: fs,
            internal_sample_rate: 0,
            payload_size_ms: 0,
            prev_pitch_lag: 0,
            enable_deep_plc: false,
        };

        let mut dec = Self {
            channels,
            fs,
            silk_dec,
            celt_dec,
            dec_control,
            decode_gain: 0,
            complexity: 0,
            ignore_extensions: false,
            stream_channels: channels,
            bandwidth: 0,
            mode: 0,
            prev_mode: 0,
            frame_size: fs / 400, // 2.5 ms
            prev_redundancy: false,
            last_packet_duration: 0,
            range_final: 0,
            decode_float_scratch,
            lpcnet: try_box(LPCNetPLCState::try_new().map_err(|_| OPUS_ALLOC_FAIL)?)
                .map_err(|_| OPUS_ALLOC_FAIL)?,
        };

        // CELT signalling off (Opus handles framing)
        dec.celt_dec.set_signalling(false);

        // Auto-load the compile-time default weight blob if build.rs was
        // able to produce one from the xiph reference sources. Matches C
        // `opus_decoder_init` behaviour under `!USE_WEIGHTS_FILE`
        // (`reference/dnn/lpcnet_plc.c:58`), which runs
        // `init_plcmodel(..., plcmodel_arrays)` on the compile-time
        // tables and `celt_assert`s the return. A failure here means the
        // embedded blob is malformed — a build-config bug — or an allocation
        // failed while parsing it. Both errors use the same fallible seam;
        // the C ABI must receive OPUS_ALLOC_FAIL rather than a debug-build
        // panic from an assertion.
        if crate::dnn::embedded_weights::has_embedded_weights() {
            let ret = dec
                .lpcnet
                .try_load_model(crate::dnn::embedded_weights::WEIGHTS_BLOB);
            if ret.is_err() {
                return Err(OPUS_ALLOC_FAIL);
            }
        }

        Ok(dec)
    }

    /// Reset the decoder to initial state.
    /// Matches C `OPUS_RESET_STATE` in `opus_decoder_ctl`.
    pub fn reset(&mut self) {
        self.stream_channels = self.channels;
        self.bandwidth = 0;
        self.mode = 0;
        self.prev_mode = 0;
        self.frame_size = self.fs / 400;
        self.prev_redundancy = false;
        self.last_packet_duration = 0;
        self.range_final = 0;

        self.celt_dec.reset();
        self.silk_dec.init();
        // Clear runtime PLC history (FEC queue, analysis buffers, GRU
        // states, cont_features) but *preserve* loaded model weights.
        // Mirrors C `lpcnet_plc_reset` (`reference/dnn/lpcnet_plc.c:45`),
        // which only zeros from `LPCNET_PLC_RESET_START` onwards. A
        // user's `set_dnn_blob(custom)` therefore survives `reset()`,
        // and a decoder that started with embedded defaults keeps them —
        // matches the C ABI semantic that reset wipes stream state, not
        // model configuration.
        self.lpcnet.reset();
    }

    /// Load DNN model weights for neural PLC.
    ///
    /// Mirrors C's `OPUS_SET_DNN_BLOB_REQUEST` CTL
    /// (`reference/src/opus_decoder.c:1218`).
    ///
    /// On success, populates the three neural PLC sub-models — the PLC
    /// prediction network (`plc_dense_in`, two GRUs, `plc_dense_out`),
    /// the PitchDNN estimator, and FARGAN synthesis — and flips
    /// `LPCNetPLCState.loaded = true`. From that point on, lost frames
    /// in CELT-only or hybrid mode take the `FRAME_PLC_NEURAL` branch
    /// (provided `complexity >= 5`, which the C reference uses as the
    /// deep-PLC gate). Without a successful `set_dnn_blob`, every lost
    /// frame falls through to the classical pitch/noise PLC — exactly
    /// the C reference's `!st->loaded` branch.
    ///
    /// Unknown weight records in the blob (for example the DRED /
    /// OSCE tables that xiph's `write_lpcnet_weights` emits alongside
    /// PLC weights) are silently ignored. This matches the C
    /// `find_array_check` semantics and keeps the runtime path working
    /// against the superset blob the upstream tarball ships.
    ///
    /// Errors:
    /// - `OPUS_BAD_ARG` for a malformed blob, or one missing a required
    ///   weight name / size combination for any of the three
    ///   sub-models.
    pub fn set_dnn_blob(&mut self, data: &[u8]) -> Result<(), i32> {
        match self.lpcnet.load_model(data) {
            0 => Ok(()),
            _ => Err(OPUS_BAD_ARG),
        }
    }

    /// Add a DRED-decoded feature vector to the PLC's FEC queue.
    ///
    /// Stage 7b exposes the API surface only — the full DRED decoder
    /// (rdovae) ships with Stage 8. Passing `None` increments the skip
    /// counter so the queue stays aligned when the caller knows a slot
    /// exists but the features aren't reconstructible.
    ///
    /// Returns OPUS_BAD_ARG when a supplied vector is not exactly NB_FEATURES
    /// floats, or when the skip counter would overflow. Returns
    /// OPUS_BUFFER_TOO_SMALL when the fixed FEC queue is full. Rejected
    /// additions leave the queue unchanged.
    // TODO(stage-8): wire to the real DRED decoder once `rdovae` lands.
    pub fn fec_add(&mut self, features: Option<&[f32]>) -> Result<(), i32> {
        self.lpcnet.fec_add(features).map_err(|error| match error {
            -1 => OPUS_BAD_ARG,
            -2 => OPUS_BUFFER_TOO_SMALL,
            _ => OPUS_INTERNAL_ERROR,
        })
    }

    /// Drop all queued DRED features. Typically called after a good frame
    /// arrives, so stale predictions don't fire.
    // TODO(stage-8): keep in lockstep with DRED decoder's frame boundary.
    pub fn fec_clear(&mut self) {
        self.lpcnet.fec_clear();
    }

    // -----------------------------------------------------------------------
    // decode_frame — core single-frame decode
    // -----------------------------------------------------------------------

    /// Decode a single frame of audio.
    /// `data`: frame payload (None for PLC).
    /// `pcm`: output buffer (interleaved, length >= frame_size * channels).
    /// `frame_size`: max samples per channel the output buffer can hold.
    /// `decode_fec`: true to decode FEC (LBRR) data from this frame.
    /// Returns decoded sample count or error code.
    /// Matches C `opus_decode_frame`.
    fn decode_frame(
        &mut self,
        data: Option<&[u8]>,
        pcm: &mut [i16],
        frame_size: i32,
        decode_fec: bool,
    ) -> Result<i32, i32> {
        let f20 = self.fs / 50;
        let f10 = f20 >> 1;
        let f5 = f10 >> 1;
        let f2_5 = f5 >> 1;

        if frame_size < f2_5 {
            return Err(OPUS_BUFFER_TOO_SMALL);
        }
        // Limit frame_size to avoid excessive allocations (max 120ms)
        let mut frame_size = imin(frame_size, self.fs / 25 * 3);

        let audiosize: i32;
        let mode: i32;
        let bandwidth: i32;

        // Payloads of 1 byte or 0 bytes trigger PLC/DTX
        let data = match data {
            Some(d) if d.len() > 1 => Some(d),
            _ => {
                // In that case, don't conceal more than what the TOC says
                frame_size = imin(frame_size, self.frame_size);
                None
            }
        };

        if let Some(frame_data) = data {
            audiosize = self.frame_size;
            mode = self.mode;
            bandwidth = self.bandwidth;
            // Range decoder is initialized below when needed
            let _ = frame_data; // used below
        } else {
            // PLC mode: use previous mode (CELT if we ended with CELT redundancy)
            let plc_mode = if self.prev_redundancy {
                MODE_CELT_ONLY
            } else {
                self.prev_mode
            };

            if plc_mode == 0 {
                // No previous packet yet — output zeros
                let n = frame_size as usize * self.channels as usize;
                for s in &mut pcm[..n] {
                    *s = 0;
                }
                return Ok(frame_size);
            }

            mode = plc_mode;
            bandwidth = 0;

            // Avoids trying to run PLC on sizes other than 2.5, 5, 10, or 20ms
            if frame_size > f20 {
                let mut pcm_offset = 0usize;
                let mut remaining = frame_size;
                loop {
                    let chunk = imin(remaining, f20);
                    let ret = self.decode_frame(None, &mut pcm[pcm_offset..], chunk, false)?;
                    pcm_offset += ret as usize * self.channels as usize;
                    remaining -= ret;
                    if remaining <= 0 {
                        break;
                    }
                }
                return Ok(frame_size);
            }

            let mut plc_audiosize = frame_size;
            if plc_audiosize < f20 {
                if plc_audiosize > f10 {
                    plc_audiosize = f10;
                } else if mode != MODE_SILK_ONLY && plc_audiosize > f5 && plc_audiosize < f10 {
                    plc_audiosize = f5;
                }
            }
            audiosize = plc_audiosize;
        }

        // In fixed-point, CELT accumulates on top of SILK PCM buffer
        let celt_accum = mode != MODE_CELT_ONLY;

        // --- Detect mode transitions ---
        let mut transition = false;
        let mut pcm_transition: Option<Vec<i16>> = None;

        if data.is_some()
            && self.prev_mode > 0
            && ((mode == MODE_CELT_ONLY
                && self.prev_mode != MODE_CELT_ONLY
                && !self.prev_redundancy)
                || (mode != MODE_CELT_ONLY && self.prev_mode == MODE_CELT_ONLY))
        {
            transition = true;
        }

        // For CELT-only transition, pre-decode PLC into transition buffer
        if transition && mode == MODE_CELT_ONLY {
            let trans_size = f5 as usize * self.channels as usize;
            let mut trans_buf = vec![0i16; trans_size];
            self.decode_frame(None, &mut trans_buf, imin(f5, audiosize), false)?;
            pcm_transition = Some(trans_buf);
        }

        if audiosize > frame_size {
            return Err(OPUS_BAD_ARG);
        }
        let frame_size = audiosize;

        // --- Initialize range decoder ---
        // Use empty slice for PLC (SILK/CELT will do PLC without reading)
        let frame_data = data.unwrap_or(&[]);
        let mut len = frame_data.len() as i32;
        let mut dec = RangeDecoder::new(frame_data);

        // --- SILK processing ---
        if mode != MODE_CELT_ONLY {
            let pcm_too_small = frame_size < f10;
            let mut pcm_silk = if pcm_too_small {
                vec![0i16; f10 as usize * self.channels as usize]
            } else {
                Vec::new()
            };

            if self.prev_mode == MODE_CELT_ONLY {
                self.silk_dec.init();
            }

            // The SILK PLC cannot produce frames of less than 10 ms
            self.dec_control.payload_size_ms = imax(10, 1000 * audiosize / self.fs);

            // Mirror C `reference/src/opus_decoder.c:443`: deep PLC is gated
            // on complexity ≥ 5. The SILK neural branch still also checks
            // `lpcnet.loaded`, so when weights aren't populated this setting
            // is harmless — it just lets the branch be reachable for
            // loaded-weight builds without a second round of plumbing.
            self.dec_control.enable_deep_plc = self.complexity >= 5;

            if data.is_some() {
                self.dec_control.n_channels_internal = self.stream_channels as usize;
                if mode == MODE_SILK_ONLY {
                    self.dec_control.internal_sample_rate = match bandwidth {
                        OPUS_BANDWIDTH_NARROWBAND => 8000,
                        OPUS_BANDWIDTH_MEDIUMBAND => 12000,
                        _ => 16000, // WIDEBAND or unexpected
                    };
                } else {
                    // Hybrid mode
                    self.dec_control.internal_sample_rate = 16000;
                }
            }

            let lost_flag = if data.is_none() {
                1
            } else {
                2 * decode_fec as i32
            };

            let mut decoded_samples = 0i32;
            let mut silk_ptr_offset = 0usize;
            loop {
                let new_packet_flag = decoded_samples == 0;
                let mut silk_frame_size = 0usize;

                let silk_output = if pcm_too_small {
                    &mut pcm_silk[silk_ptr_offset..]
                } else {
                    &mut pcm[silk_ptr_offset..]
                };

                // Thread the LPCNet state through SILK decode so good frames
                // can `update()` its GRU history and lost frames (when the
                // blob is loaded) can `conceal()` in place of classical PLC.
                let silk_lpcnet: crate::silk::decoder::DnnPlcArg<'_> = Some(self.lpcnet.as_mut());

                let silk_ret = silk_decode(
                    &mut self.silk_dec,
                    &mut self.dec_control,
                    lost_flag,
                    new_packet_flag,
                    &mut dec,
                    silk_output,
                    &mut silk_frame_size,
                    silk_lpcnet,
                );
                if silk_ret != 0 {
                    if lost_flag != 0 {
                        // PLC failure should not be fatal — zero-fill
                        silk_frame_size = frame_size as usize;
                        let n = frame_size as usize * self.channels as usize;
                        let out = if pcm_too_small {
                            &mut pcm_silk[silk_ptr_offset..silk_ptr_offset + n]
                        } else {
                            &mut pcm[silk_ptr_offset..silk_ptr_offset + n]
                        };
                        for s in out.iter_mut() {
                            *s = 0;
                        }
                    } else {
                        return Err(OPUS_INTERNAL_ERROR);
                    }
                }
                silk_ptr_offset += silk_frame_size * self.channels as usize;
                decoded_samples += silk_frame_size as i32;
                if decoded_samples >= frame_size {
                    break;
                }
            }

            if pcm_too_small {
                let n = frame_size as usize * self.channels as usize;
                pcm[..n].copy_from_slice(&pcm_silk[..n]);
            }
        }

        // --- Parse redundancy info ---
        let mut redundancy = false;
        let mut redundancy_bytes = 0i32;
        let mut celt_to_silk = false;
        let mut start_band = 0;

        if !decode_fec
            && mode != MODE_CELT_ONLY
            && data.is_some()
            && dec.tell() + 17 + 20 * (mode == MODE_HYBRID) as i32 <= 8 * len
        {
            // Check if we have a redundant 0-8 kHz band
            if mode == MODE_HYBRID {
                redundancy = dec.decode_bit_logp(12);
            } else {
                redundancy = true;
            }
            if redundancy {
                celt_to_silk = dec.decode_bit_logp(1);
                // redundancy_bytes will be at least two, in the non-hybrid
                // case due to the ec_tell() check above
                redundancy_bytes = if mode == MODE_HYBRID {
                    dec.decode_uint(256) as i32 + 2
                } else {
                    len - ((dec.tell() + 7) >> 3)
                };
                len -= redundancy_bytes;
                // Sanity check — should never happen for valid packets
                if len * 8 < dec.tell() {
                    len = 0;
                    redundancy_bytes = 0;
                    redundancy = false;
                }
                // Shrink decoder because of raw bits
                dec.reduce_storage(redundancy_bytes as u32);
            }
        }

        if mode != MODE_CELT_ONLY {
            start_band = 17;
        }

        if redundancy {
            transition = false;
        }

        // For SILK→CELT transition (non-redundant), pre-decode PLC
        if transition && mode != MODE_CELT_ONLY && pcm_transition.is_none() {
            let trans_size = f5 as usize * self.channels as usize;
            let mut trans_buf = vec![0i16; trans_size];
            self.decode_frame(None, &mut trans_buf, imin(f5, audiosize), false)?;
            pcm_transition = Some(trans_buf);
        }

        // --- Configure CELT end band by bandwidth ---
        if bandwidth != 0 {
            let endband = match bandwidth {
                OPUS_BANDWIDTH_NARROWBAND => 13,
                OPUS_BANDWIDTH_MEDIUMBAND | OPUS_BANDWIDTH_WIDEBAND => 17,
                OPUS_BANDWIDTH_SUPERWIDEBAND => 19,
                OPUS_BANDWIDTH_FULLBAND => 21,
                _ => 21,
            };
            let _ = self.celt_dec.set_end_band(endband);
        }
        let _ = self.celt_dec.set_channels(self.stream_channels);

        // --- Allocate redundant audio buffer ---
        let mut redundant_audio = if redundancy {
            vec![0i16; f5 as usize * self.channels as usize]
        } else {
            Vec::new()
        };
        let mut redundant_rng: u32 = 0;

        // --- 5 ms redundant frame for CELT→SILK ---
        if redundancy && celt_to_silk {
            let _ = self.celt_dec.set_start_band(0);
            let redundancy_data =
                &frame_data[len as usize..len as usize + redundancy_bytes as usize];

            let _ = self.celt_dec.decode_with_ec(
                Some(redundancy_data),
                &mut redundant_audio,
                f5,
                None,
                false,
                None,
            );
            redundant_rng = self.celt_dec.rng;
        }

        // --- Set CELT start band (MUST be after PLC) ---
        let _ = self.celt_dec.set_start_band(start_band);

        // --- CELT processing ---
        let celt_ret;
        if mode != MODE_SILK_ONLY {
            let celt_frame_size = imin(f20, frame_size);
            // Make sure to discard any previous CELT state on mode change
            if mode != self.prev_mode && self.prev_mode > 0 && !self.prev_redundancy {
                self.celt_dec.reset();
            }
            // Decode CELT (pass None for data when doing FEC). Like C, pass
            // the length left after redundancy: len <= 1 makes CELT conceal.
            let celt_data = if decode_fec {
                None
            } else {
                data.map(|d| &d[..len as usize])
            };
            // Neural PLC on CELT lost frames. The CELT path will only
            // flip to FRAME_PLC_NEURAL when weights have been loaded.
            let celt_lpcnet: crate::celt::decoder::DnnPlcArg<'_> = Some(self.lpcnet.as_mut());

            celt_ret = self.celt_dec.decode_with_ec(
                celt_data,
                &mut pcm[..celt_frame_size as usize * self.channels as usize],
                celt_frame_size,
                Some(&mut dec),
                celt_accum,
                celt_lpcnet,
            );
            self.range_final = self.celt_dec.rng;
        } else {
            // SILK-only mode
            let silence: [u8; 2] = [0xFF, 0xFF];
            if !celt_accum {
                let n = frame_size as usize * self.channels as usize;
                for s in &mut pcm[..n] {
                    *s = 0;
                }
            }
            // For hybrid → SILK transitions, let the CELT MDCT do a fade-out
            if self.prev_mode == MODE_HYBRID
                && !(redundancy && celt_to_silk && self.prev_redundancy)
            {
                let _ = self.celt_dec.set_start_band(0);

                let _ = self.celt_dec.decode_with_ec(
                    Some(&silence),
                    &mut pcm[..f2_5 as usize * self.channels as usize],
                    f2_5,
                    None,
                    celt_accum,
                    None,
                );
            }
            self.range_final = dec.get_rng();
            celt_ret = Ok(0);
        }

        // --- Get the window for crossfades ---
        let window = self.celt_dec.get_mode().window;

        // --- 5 ms redundant frame for SILK→CELT ---
        if redundancy && !celt_to_silk {
            self.celt_dec.reset();
            let _ = self.celt_dec.set_start_band(0);
            let redundancy_data =
                &frame_data[len as usize..len as usize + redundancy_bytes as usize];

            let _ = self.celt_dec.decode_with_ec(
                Some(redundancy_data),
                &mut redundant_audio,
                f5,
                None,
                false,
                None,
            );
            redundant_rng = self.celt_dec.rng;

            // Crossfade: last 2.5ms of main output with first 2.5ms of redundancy
            let ch = self.channels as usize;
            let fade_offset = ch * (frame_size as usize - f2_5 as usize);
            let fade_n = f2_5 as usize * ch;
            // in1 aliases out (both pcm[fade_offset..]), so copy in1 to temp
            let temp: Vec<i16> = pcm[fade_offset..fade_offset + fade_n].to_vec();
            let red_offset = ch * f2_5 as usize;
            smooth_fade(
                &temp,
                &redundant_audio[red_offset..red_offset + fade_n],
                &mut pcm[fade_offset..fade_offset + fade_n],
                f2_5,
                self.channels,
                window,
                self.fs,
            );
        }

        // --- Apply CELT→SILK redundancy to output ---
        if redundancy && celt_to_silk && (self.prev_mode != MODE_SILK_ONLY || self.prev_redundancy)
        {
            let ch = self.channels as usize;
            let n_f2_5 = f2_5 as usize * ch;
            // Copy first 2.5ms from redundancy
            pcm[..n_f2_5].copy_from_slice(&redundant_audio[..n_f2_5]);
            // Crossfade next 2.5ms: in2 aliases out (both pcm[n_f2_5..]), copy in2 to temp
            let temp: Vec<i16> = pcm[n_f2_5..2 * n_f2_5].to_vec();
            smooth_fade(
                &redundant_audio[n_f2_5..2 * n_f2_5],
                &temp,
                &mut pcm[n_f2_5..2 * n_f2_5],
                f2_5,
                self.channels,
                window,
                self.fs,
            );
        }

        // --- Apply transition crossfade ---
        if transition {
            if let Some(ref trans) = pcm_transition {
                let ch = self.channels as usize;
                let n_f2_5 = f2_5 as usize * ch;
                if audiosize >= f5 {
                    // Copy first 2.5ms from transition buffer
                    pcm[..n_f2_5].copy_from_slice(&trans[..n_f2_5]);
                    // Crossfade next 2.5ms: in2 aliases out, copy to temp
                    let temp: Vec<i16> = pcm[n_f2_5..2 * n_f2_5].to_vec();
                    smooth_fade(
                        &trans[n_f2_5..2 * n_f2_5],
                        &temp,
                        &mut pcm[n_f2_5..2 * n_f2_5],
                        f2_5,
                        self.channels,
                        window,
                        self.fs,
                    );
                } else {
                    // Not enough time for a clean transition, but best we can do
                    let temp: Vec<i16> = pcm[..n_f2_5].to_vec();
                    smooth_fade(
                        trans,
                        &temp,
                        &mut pcm[..n_f2_5],
                        f2_5,
                        self.channels,
                        window,
                        self.fs,
                    );
                }
            }
        }

        // --- Apply decode gain ---
        if self.decode_gain != 0 {
            let gain = celt_exp2(mult16_16_p15(GAIN_SCALE_Q25, self.decode_gain));
            let n = frame_size as usize * self.channels as usize;
            for i in 0..n {
                let x = mult16_32_p16(pcm[i] as i32, gain);
                pcm[i] = saturate(x, 32767) as i16;
            }
        }

        // --- Compute final range ---
        if len <= 1 {
            self.range_final = 0;
        } else {
            self.range_final ^= redundant_rng;
        }

        // --- Update state ---
        self.prev_mode = mode;
        self.prev_redundancy = redundancy && !celt_to_silk;

        match celt_ret {
            Err(e) => Err(e),
            Ok(_) => Ok(audiosize),
        }
    }

    // -----------------------------------------------------------------------
    // decode_native — internal native decode entry point
    // -----------------------------------------------------------------------

    /// Internal decode function used by all public decode methods and the
    /// multistream decoder.
    /// Matches C `opus_decode_native` (without DRED/QEXT).
    pub(crate) fn decode_native(
        &mut self,
        data: Option<&[u8]>,
        pcm: &mut [i16],
        frame_size: i32,
        decode_fec: bool,
        self_delimited: bool,
        packet_offset: Option<&mut i32>,
    ) -> Result<i32, i32> {
        let max_frame_limit = max_frame_size(self.fs).ok_or(OPUS_BAD_ARG)?;
        let output_samples = self.validate_frame_size(frame_size)?;
        if pcm.len() < output_samples {
            return Err(OPUS_BUFFER_TOO_SMALL);
        }
        if !(0..=1).contains(&(decode_fec as i32)) {
            return Err(OPUS_BAD_ARG);
        }
        // For FEC/PLC, frame_size must be a multiple of 2.5 ms
        let is_plc_or_fec = decode_fec || data.is_none() || data.is_none_or(|d| d.is_empty());
        if is_plc_or_fec && frame_size % (self.fs / 400) != 0 {
            return Err(OPUS_BAD_ARG);
        }

        // --- PLC path (no data) ---
        let packet_data = match data {
            Some(d) if !d.is_empty() => d,
            _ => {
                // PLC: decode frames until frame_size is filled
                let mut pcm_count = 0i32;
                loop {
                    let pcm_offset =
                        checked_sample_count(pcm_count, self.channels).ok_or(OPUS_BAD_ARG)?;
                    let ret = self.decode_frame(
                        None,
                        &mut pcm[pcm_offset..],
                        frame_size - pcm_count,
                        false,
                    )?;
                    pcm_count += ret;
                    if pcm_count >= frame_size {
                        break;
                    }
                }
                self.last_packet_duration = pcm_count;
                return Ok(pcm_count);
            }
        };

        // --- Parse the packet ---
        if packet_data.len() > i32::MAX as usize {
            return Err(OPUS_BAD_ARG);
        }
        let packet_mode = opus_packet_get_mode(packet_data);
        let packet_bandwidth = opus_packet_get_bandwidth(packet_data);
        let packet_frame_size = opus_packet_get_samples_per_frame(packet_data, self.fs);
        if packet_frame_size <= 0 || packet_frame_size > max_frame_limit {
            return Err(OPUS_INVALID_PACKET);
        }
        let packet_stream_channels = opus_packet_get_nb_channels(packet_data);

        let mut toc = 0u8;
        let mut sizes = [0i16; MAX_FRAMES];
        let mut offset = 0i32;
        let count = opus_packet_parse_impl(
            packet_data,
            packet_data.len() as i32,
            self_delimited,
            &mut toc,
            &mut sizes,
            &mut offset,
            packet_offset,
        );
        if count < 0 {
            return Err(count);
        }

        let payload = &packet_data[offset as usize..];

        // --- FEC path ---
        if decode_fec {
            // If no FEC can be present, run the PLC (recursive call)
            if frame_size < packet_frame_size
                || packet_mode == MODE_CELT_ONLY
                || self.mode == MODE_CELT_ONLY
            {
                return self.decode_native(None, pcm, frame_size, false, false, None);
            }
            // Otherwise, run PLC on everything except the size for which we
            // might have FEC
            let duration_copy = self.last_packet_duration;
            if frame_size - packet_frame_size != 0 {
                let plc_size = frame_size - packet_frame_size;
                let ret = self.decode_native(None, pcm, plc_size, false, false, None);
                if let Err(e) = ret {
                    self.last_packet_duration = duration_copy;
                    return Err(e);
                }
            }
            // Complete with FEC
            self.mode = packet_mode;
            self.bandwidth = packet_bandwidth;
            self.frame_size = packet_frame_size;
            self.stream_channels = packet_stream_channels;
            let fec_offset = checked_sample_count(frame_size - packet_frame_size, self.channels)
                .ok_or(OPUS_BAD_ARG)?;
            let ret = self.decode_frame(
                Some(&payload[..sizes[0] as usize]),
                &mut pcm[fec_offset..],
                packet_frame_size,
                true,
            )?;
            let _ = ret;
            self.last_packet_duration = frame_size;
            return Ok(frame_size);
        }

        // --- Normal decode path ---
        let decoded_frame_size = count.checked_mul(packet_frame_size).ok_or(OPUS_BAD_ARG)?;
        if decoded_frame_size > frame_size {
            return Err(OPUS_BUFFER_TOO_SMALL);
        }

        // Update state as the last step to avoid updating on invalid packet
        self.mode = packet_mode;
        self.bandwidth = packet_bandwidth;
        self.frame_size = packet_frame_size;
        self.stream_channels = packet_stream_channels;

        let mut nb_samples = 0i32;
        let mut data_offset = 0usize;
        for i in 0..count as usize {
            // C passes (data, size[i]) as separate args; when size[i] <= 1,
            // opus_decode_frame sets data=NULL triggering PLC/DTX.  Match that
            // by passing None directly so decode_frame takes the PLC path.
            let frame_arg = if sizes[i] as i32 <= 1 {
                None
            } else {
                Some(&payload[data_offset..data_offset + sizes[i] as usize])
            };
            let pcm_offset = checked_sample_count(nb_samples, self.channels).ok_or(OPUS_BAD_ARG)?;
            let ret = self.decode_frame(
                frame_arg,
                &mut pcm[pcm_offset..],
                frame_size - nb_samples,
                false,
            )?;
            data_offset += sizes[i] as usize;
            nb_samples += ret;
        }
        self.last_packet_duration = nb_samples;

        // Fixed-point: no soft clipping needed

        Ok(nb_samples)
    }

    // -----------------------------------------------------------------------
    // Public decode API
    // -----------------------------------------------------------------------

    /// Decode an Opus packet to 16-bit PCM.
    /// `data`: compressed packet (None for PLC).
    /// `pcm`: output buffer, interleaved if stereo, length >= frame_size * channels.
    /// `frame_size`: max samples per channel the buffer can hold.
    /// `decode_fec`: true to decode FEC from this packet (recovers *previous* frame).
    /// Returns number of decoded samples per channel, or error.
    /// Matches C `opus_decode` (fixed-point, non-RES24 path).
    pub fn decode(
        &mut self,
        data: Option<&[u8]>,
        pcm: &mut [i16],
        frame_size: i32,
        decode_fec: bool,
    ) -> Result<i32, i32> {
        let output_samples = self.validate_frame_size(frame_size)?;
        if pcm.len() < output_samples {
            return Err(OPUS_BUFFER_TOO_SMALL);
        }
        self.decode_native(data, pcm, frame_size, decode_fec, false, None)
    }

    /// Decode an Opus packet to 32-bit PCM (24-bit in 32-bit container).
    /// Matches C `opus_decode24` (fixed-point, non-RES24 path: decode to i16, then <<8).
    pub fn decode24(
        &mut self,
        data: Option<&[u8]>,
        pcm: &mut [i32],
        frame_size: i32,
        decode_fec: bool,
    ) -> Result<i32, i32> {
        self.validate_frame_size(frame_size)?;
        // Determine actual frame count to minimize allocation
        let mut actual_frame_size = frame_size;
        if let Some(d) = data {
            if !d.is_empty() && !decode_fec {
                match opus_packet_get_nb_samples(d, self.fs) {
                    Ok(ns) if ns > 0 => actual_frame_size = imin(frame_size, ns),
                    Ok(_) | Err(_) => return Err(OPUS_INVALID_PACKET),
                }
            }
        }
        let sample_count = self.validate_frame_size(actual_frame_size)?;
        if pcm.len() < sample_count {
            return Err(OPUS_BUFFER_TOO_SMALL);
        }
        let mut out = try_vec_with_len(sample_count, 0i16).map_err(|_| OPUS_ALLOC_FAIL)?;
        let ret = self.decode_native(data, &mut out, actual_frame_size, decode_fec, false, None)?;
        // Convert i16 → i32 (24-bit): SHL32(EXTEND32(a), 8)
        let n = checked_sample_count(ret, self.channels).ok_or(OPUS_BAD_ARG)?;
        for i in 0..n {
            pcm[i] = shl32(out[i] as i32, 8);
        }
        Ok(ret)
    }

    /// Decode an Opus packet to floating-point PCM.
    /// Matches C `opus_decode_float` (fixed-point path: decode to i16, then /32768.0).
    pub fn decode_float(
        &mut self,
        data: Option<&[u8]>,
        pcm: &mut [f32],
        frame_size: i32,
        decode_fec: bool,
    ) -> Result<i32, i32> {
        self.validate_frame_size(frame_size)?;
        // Determine actual frame count to minimize allocation
        let mut actual_frame_size = frame_size;
        if let Some(d) = data {
            if !d.is_empty() && !decode_fec {
                match opus_packet_get_nb_samples(d, self.fs) {
                    Ok(ns) if ns > 0 => actual_frame_size = imin(frame_size, ns),
                    Ok(_) | Err(_) => return Err(OPUS_INVALID_PACKET),
                }
            }
        }
        let sample_count = self.validate_frame_size(actual_frame_size)?;
        if pcm.len() < sample_count {
            return Err(OPUS_BUFFER_TOO_SMALL);
        }
        if self.decode_float_scratch.len() < sample_count {
            self.decode_float_scratch =
                try_vec_with_len(sample_count, 0i16).map_err(|_| OPUS_ALLOC_FAIL)?;
        }
        let mut out = std::mem::take(&mut self.decode_float_scratch);
        // The old per-call Vec was zero-initialized. Clear the active region to
        // preserve that behavior for PLC, DTX, and partial decode paths.
        out[..sample_count].fill(0);
        let ret = match self.decode_native(
            data,
            &mut out[..sample_count],
            actual_frame_size,
            decode_fec,
            false,
            None,
        ) {
            Ok(ret) => {
                // Convert i16 → f32: a / 32768.0
                let n = checked_sample_count(ret, self.channels).ok_or(OPUS_BAD_ARG)?;
                for i in 0..n {
                    pcm[i] = out[i] as f32 * (1.0 / 32768.0);
                }
                Ok(ret)
            }
            Err(error) => Err(error),
        };
        self.decode_float_scratch = out;
        ret
    }

    // -----------------------------------------------------------------------
    // CTL getters and setters
    // -----------------------------------------------------------------------

    /// Get the bandwidth of the last decoded packet.
    pub fn get_bandwidth(&self) -> i32 {
        self.bandwidth
    }

    /// Get the output sample rate.
    pub fn get_sample_rate(&self) -> i32 {
        self.fs
    }

    /// Get the number of output channels.
    pub fn get_channels(&self) -> i32 {
        self.channels
    }

    /// Get the range coder final state (for bitstream verification).
    pub fn get_final_range(&self) -> u32 {
        self.range_final
    }

    /// Get the CELT decoder's old_band_e (for debug comparison).
    pub fn debug_get_old_band_e(&self) -> &[i32] {
        self.celt_dec.debug_old_band_e()
    }

    /// Get the CELT decoder's old_log_e (for debug comparison).
    pub fn debug_get_old_log_e(&self) -> &[i32] {
        self.celt_dec.debug_old_log_e()
    }

    /// Get the CELT decoder's old_log_e2 (for debug comparison).
    pub fn debug_get_old_log_e2(&self) -> &[i32] {
        self.celt_dec.debug_old_log_e2()
    }

    /// Get the CELT decoder's background_log_e (for debug comparison).
    pub fn debug_get_background_log_e(&self) -> &[i32] {
        self.celt_dec.debug_background_log_e()
    }

    /// Get the CELT decode_mem per-channel stride length.
    pub fn debug_get_decode_mem_stride(&self) -> usize {
        self.celt_dec.debug_decode_mem_stride()
    }

    /// Get the CELT decoder's postfilter state (for debug comparison).
    pub fn debug_get_preemph_mem(&self) -> [i32; 2] {
        self.celt_dec.preemph_mem_d
    }

    /// Get a slice of the CELT decode_mem (debug accessor).
    pub fn debug_get_decode_mem(&self, offset: usize, count: usize) -> &[i32] {
        self.celt_dec.debug_get_decode_mem(offset, count)
    }

    pub fn debug_get_postfilter(&self) -> (i32, i32, i32, i32, i32, i32) {
        (
            self.celt_dec.postfilter_period,
            self.celt_dec.postfilter_period_old,
            self.celt_dec.postfilter_gain,
            self.celt_dec.postfilter_gain_old,
            self.celt_dec.postfilter_tapset,
            self.celt_dec.postfilter_tapset_old,
        )
    }

    #[cfg(test)]
    pub(crate) fn debug_get_celt_complexity(&self) -> i32 {
        self.celt_dec.get_complexity()
    }

    /// Debug: borrow the SILK decoder (read-only) for state inspection.
    #[cfg(feature = "unstable-internals")]
    pub fn debug_silk_dec(&self) -> &crate::silk::decoder::SilkDecoder {
        &self.silk_dec
    }

    /// Get the pitch period of the last decoded frame (samples at 48 kHz).
    pub fn get_pitch(&self) -> i32 {
        if self.prev_mode == MODE_CELT_ONLY {
            self.celt_dec.get_pitch()
        } else {
            self.dec_control.prev_pitch_lag
        }
    }

    /// Get the current decode gain in Q8 dB.
    pub fn get_gain(&self) -> i32 {
        self.decode_gain
    }

    /// Set the decode gain (Q8 dB, range [-32768, 32767]).
    pub fn set_gain(&mut self, gain: i32) -> Result<(), i32> {
        if !(-32768..=32767).contains(&gain) {
            return Err(OPUS_BAD_ARG);
        }
        self.decode_gain = gain;
        Ok(())
    }

    /// Get the current decoder complexity (0-10).
    pub fn get_complexity(&self) -> i32 {
        self.complexity
    }

    /// Set the decoder complexity (0-10).
    pub fn set_complexity(&mut self, complexity: i32) -> Result<(), i32> {
        if !(0..=10).contains(&complexity) {
            return Err(OPUS_BAD_ARG);
        }
        self.complexity = complexity;
        let _ = self.celt_dec.set_complexity(complexity);
        Ok(())
    }

    /// Get the duration of the last decoded packet in samples.
    pub fn get_last_packet_duration(&self) -> i32 {
        self.last_packet_duration
    }

    /// Get whether phase inversion is disabled.
    pub fn get_phase_inversion_disabled(&self) -> bool {
        self.celt_dec.get_phase_inversion_disabled()
    }

    /// Set whether phase inversion is disabled (0 or 1).
    pub fn set_phase_inversion_disabled(&mut self, disabled: bool) {
        self.celt_dec.set_phase_inversion_disabled(disabled);
    }

    /// Get whether extensions are ignored.
    pub fn get_ignore_extensions(&self) -> bool {
        self.ignore_extensions
    }

    /// Set whether to ignore packet extensions.
    pub fn set_ignore_extensions(&mut self, ignore: bool) {
        self.ignore_extensions = ignore;
    }

    /// Get the number of samples in a packet at this decoder's sample rate.
    pub fn get_nb_samples(&self, packet: &[u8]) -> Result<i32, i32> {
        opus_packet_get_nb_samples(packet, self.fs)
    }

    // -----------------------------------------------------------------------
    // pub(crate) accessors for multistream module
    // -----------------------------------------------------------------------

    #[allow(dead_code)]
    pub(crate) fn ms_get_sample_rate(&self) -> i32 {
        self.fs
    }
    #[allow(dead_code)]
    pub(crate) fn ms_get_bandwidth(&self) -> i32 {
        self.bandwidth
    }
    #[allow(dead_code)]
    pub(crate) fn ms_get_range_final(&self) -> u32 {
        self.range_final
    }
    #[allow(dead_code)]
    pub(crate) fn ms_get_last_packet_duration(&self) -> i32 {
        self.last_packet_duration
    }
    #[allow(dead_code)]
    pub(crate) fn ms_get_gain(&self) -> i32 {
        self.decode_gain
    }
    #[allow(dead_code)]
    pub(crate) fn ms_set_gain(&mut self, gain: i32) -> Result<(), i32> {
        self.set_gain(gain)
    }
    #[allow(dead_code)]
    pub(crate) fn ms_get_complexity(&self) -> i32 {
        self.complexity
    }
    #[allow(dead_code)]
    pub(crate) fn ms_set_complexity(&mut self, v: i32) -> Result<(), i32> {
        self.set_complexity(v)
    }
    #[allow(dead_code)]
    pub(crate) fn ms_get_phase_inversion_disabled(&self) -> i32 {
        if self.celt_dec.disable_inv { 1 } else { 0 }
    }
    #[allow(dead_code)]
    pub(crate) fn ms_set_phase_inversion_disabled(&mut self, v: i32) -> Result<(), i32> {
        if !(0..=1).contains(&v) {
            return Err(OPUS_BAD_ARG);
        }
        self.set_phase_inversion_disabled(v != 0);
        Ok(())
    }
    #[allow(dead_code)]
    pub(crate) fn ms_reset(&mut self) {
        // Reset decoder state
        self.stream_channels = self.channels;
        self.bandwidth = 0;
        self.mode = 0;
        self.prev_mode = 0;
        self.frame_size = self.fs / 400;
        self.prev_redundancy = false;
        self.last_packet_duration = 0;
        self.range_final = 0;
        self.silk_dec.init();
        self.celt_dec.reset();
        // Clear neural PLC/FEC history while preserving loaded model weights,
        // matching the canonical single-stream reset path.
        self.lpcnet.reset();
    }

    /// Test-only accessor for the CELT decoder's last-frame-type marker.
    /// Exposed so integration tests can verify which PLC branch
    /// (`FRAME_PLC_PERIODIC`, `FRAME_PLC_NOISE`, `FRAME_PLC_NEURAL`,
    /// `FRAME_DRED`) actually executed on the most recent decode.
    #[cfg(test)]
    pub(crate) fn celt_last_frame_type(&self) -> i32 {
        self.celt_dec.last_frame_type
    }
}

// ===========================================================================
// Test-only allocation accounting
// ===========================================================================


// ===========================================================================
// Tests
// ===========================================================================
