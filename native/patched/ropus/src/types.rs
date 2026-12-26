//! Core type aliases and fixed-point arithmetic primitives.
//!
//! Matches the C reference: `arch.h`, `fixed_generic.h`, `ecintrin.h`.
//! All functions are `#[inline(always)]` to match C macro performance.
//! Uses the `OPUS_FAST_INT64` path (64-bit intermediates) for all 32×32
//! multiplies, since Rust has native i64.

// ---------------------------------------------------------------------------
// Constants (matching arch.h)
// ---------------------------------------------------------------------------

pub const Q15ONE: i32 = 32767;
pub const Q31ONE: i32 = 2147483647;
pub const SIG_SHIFT: i32 = 12;
pub const SIG_SAT: i32 = 536870911; // 2^29 - 1
pub const DB_SHIFT: i32 = 24;
pub const NORM_SHIFT: i32 = 24;
pub const NORM_SCALING: i32 = 1 << NORM_SHIFT;
pub const EPSILON: i32 = 1;
pub const VERY_SMALL: i32 = 0;
pub const Q15_ONE: i32 = 32767;
pub const CELT_SIG_SCALE: f32 = 32768.0;
pub const CELT_LPC_ORDER: usize = 24;

/// Maximum effective `lsb_depth` the public encode entry points may pass
/// through to `opus_encode_native`. Mirrors the C reference's
/// `MAX_ENCODING_DEPTH` macro at `reference/celt/arch.h:176`, which is
/// **16** in the `FIXED_POINT && !ENABLE_RES24` build the harness links
/// against (see `harness/config.h:7-8`). The constant flips to `24`
/// under `ENABLE_RES24`, but ropus does not currently support 24-bit
/// residual encoding, so the fixed-point value applies unconditionally.
///
/// This value enters CELT's noise-floor formula in `dynalloc_analysis`
/// (`ropus/src/celt/encoder.rs`), so any drift from the C reference
/// reshuffles bit allocation and breaks byte-exact differential
/// testing — see `wrk_docs/2026.05.02 - HLD - float-pcm-ingest-fix.md`.
pub const MAX_ENCODING_DEPTH: i32 = 16;

// ---------------------------------------------------------------------------
// EC_ILOG (from ecintrin.h)
// ---------------------------------------------------------------------------

/// Number of bits needed to represent the value (position of highest set bit + 1).
/// For input 0, returns 0 (undefined in C reference, but safe here).
#[inline(always)]
pub fn ec_ilog(x: u32) -> i32 {
    32 - x.leading_zeros() as i32
}

// ---------------------------------------------------------------------------
// Min / Max / Abs
// ---------------------------------------------------------------------------

#[inline(always)]
pub fn min16(a: i32, b: i32) -> i32 {
    if a < b { a } else { b }
}
#[inline(always)]
pub fn max16(a: i32, b: i32) -> i32 {
    if a > b { a } else { b }
}
#[inline(always)]
pub fn min32(a: i32, b: i32) -> i32 {
    if a < b { a } else { b }
}
#[inline(always)]
pub fn max32(a: i32, b: i32) -> i32 {
    if a > b { a } else { b }
}
#[inline(always)]
pub fn imin(a: i32, b: i32) -> i32 {
    if a < b { a } else { b }
}
#[inline(always)]
pub fn imax(a: i32, b: i32) -> i32 {
    if a > b { a } else { b }
}
#[inline(always)]
pub fn abs16(x: i32) -> i32 {
    if x < 0 { -x } else { x }
}
#[inline(always)]
pub fn abs32(x: i32) -> i32 {
    if x < 0 { -x } else { x }
}

// ---------------------------------------------------------------------------
// Saturation
// ---------------------------------------------------------------------------

/// Saturate i32 to i16 range [-32768, 32767].
#[inline(always)]
pub fn sat16(x: i32) -> i16 {
    if x > 32767 {
        32767
    } else if x < -32768 {
        -32768
    } else {
        x as i16
    }
}

/// Clamp to [-a, a].
#[inline(always)]
pub fn saturate(x: i32, a: i32) -> i32 {
    if x > a {
        a
    } else if x < -a {
        -a
    } else {
        x
    }
}

// ---------------------------------------------------------------------------
// Negate
// ---------------------------------------------------------------------------

#[inline(always)]
pub fn neg16(x: i32) -> i32 {
    -x
}

// ---------------------------------------------------------------------------
// Width conversions
// ---------------------------------------------------------------------------

/// Truncate to 16-bit, sign-extend back to i32. Matches C: `(opus_val16)(x)`.
#[inline(always)]
pub fn extract16(x: i32) -> i32 {
    x as i16 as i32
}

/// Widen to i32. In C this is `(opus_val32)(x)` — a no-op for i32.
/// Note: C's `EXTEND32` macro also casts through `opus_val16` (i16) which
/// truncates, but the C code only applies it to already-i16-typed values.
/// In Rust where everything is i32, we keep this as identity to avoid
/// corrupting values that are legitimately wider than i16.
#[inline(always)]
pub fn extend32(x: i32) -> i32 {
    x
}

// ---------------------------------------------------------------------------
// Shift operations
// ---------------------------------------------------------------------------

/// Arithmetic right shift of a 16-bit value (operates on i32).
#[inline(always)]
pub fn shr16(a: i32, shift: i32) -> i32 {
    a >> shift
}

/// Left shift of 16-bit value via unsigned cast.
/// Matches C: `(opus_int16)((opus_uint16)(a) << shift)`.
#[inline(always)]
pub fn shl16(a: i32, shift: i32) -> i32 {
    (a as u16).wrapping_shl(shift as u32) as i16 as i32
}

/// Arithmetic right shift of 32-bit value.
#[inline(always)]
pub fn shr32(a: i32, shift: i32) -> i32 {
    a >> shift
}

/// Left shift via unsigned cast (avoids signed overflow UB).
/// Matches C: `(opus_int32)((opus_uint32)(a) << shift)`.
#[inline(always)]
pub fn shl32(a: i32, shift: i32) -> i32 {
    (a as u32).wrapping_shl(shift as u32) as i32
}

/// Round-to-nearest right shift.
/// Matches C: `(a + ((1 << shift) >> 1)) >> shift`.
#[inline(always)]
pub fn pshr32(a: i32, shift: i32) -> i32 {
    // Bias = (1 << shift) >> 1 = 1 << (shift-1) for shift>0, 0 for shift=0
    let bias = shl32(1, shift) >> 1;
    (a + bias) >> shift
}

/// Variable-direction shift: positive = right, negative = left.
#[inline(always)]
pub fn vshr32(a: i32, shift: i32) -> i32 {
    if shift > 0 {
        shr32(a, shift)
    } else {
        shl32(a, -shift)
    }
}

/// Raw shift right (matches C `SHR` macro).
#[inline(always)]
pub fn shr(a: i32, shift: i32) -> i32 {
    a >> shift
}

// ---------------------------------------------------------------------------
// Addition / Subtraction
// ---------------------------------------------------------------------------

/// Add two 16-bit values. Truncates operands and result to 16-bit range.
/// Matches C: `(opus_val16)((opus_val16)(a) + (opus_val16)(b))`.
#[inline(always)]
pub fn add16(a: i32, b: i32) -> i32 {
    ((a as i16 as i32) + (b as i16 as i32)) as i16 as i32
}

/// Subtract two 16-bit values.
#[inline(always)]
pub fn sub16(a: i32, b: i32) -> i32 {
    ((a as i16 as i32) - (b as i16 as i32)) as i16 as i32
}

/// Add two 32-bit values (panics on overflow in debug, wraps in release).
#[inline(always)]
pub fn add32(a: i32, b: i32) -> i32 {
    a + b
}

/// Subtract two 32-bit values.
#[inline(always)]
pub fn sub32(a: i32, b: i32) -> i32 {
    a - b
}

/// Wrapping add (overflow-tolerant). Matches C `ADD32_ovflw`.
#[inline(always)]
pub fn add32_ovflw(a: i32, b: i32) -> i32 {
    (a as u32).wrapping_add(b as u32) as i32
}

/// Wrapping subtract (overflow-tolerant). Matches C `SUB32_ovflw`.
#[inline(always)]
pub fn sub32_ovflw(a: i32, b: i32) -> i32 {
    (a as u32).wrapping_sub(b as u32) as i32
}

/// Wrapping negate (overflow-tolerant). Matches C `NEG32_ovflw`.
#[inline(always)]
pub fn neg32_ovflw(a: i32) -> i32 {
    (0u32).wrapping_sub(a as u32) as i32
}

/// Overflow-tolerant left shift.
#[inline(always)]
pub fn shl32_ovflw(a: i32, shift: i32) -> i32 {
    shl32(a, shift)
}

/// Overflow-tolerant round-to-nearest right shift.
#[inline(always)]
pub fn pshr32_ovflw(a: i32, shift: i32) -> i32 {
    shr32(add32_ovflw(a, shl32(1, shift) >> 1), shift)
}

// ---------------------------------------------------------------------------
// Rounding and compound shifts
// ---------------------------------------------------------------------------

/// Shift right with rounding, truncate to 16-bit.
/// Matches C: `EXTRACT16(PSHR32(x, a))`.
#[inline(always)]
pub fn round16(x: i32, a: i32) -> i32 {
    extract16(pshr32(x, a))
}

/// Shift right with rounding, saturate to [-32767, 32767].
/// Matches C: `EXTRACT16(SATURATE(PSHR32(x, a), 32767))`.
#[inline(always)]
pub fn sround16(x: i32, a: i32) -> i32 {
    extract16(saturate(pshr32(x, a), 32767))
}

/// Divide by 2 via right shift (16-bit).
#[inline(always)]
pub fn half16(x: i32) -> i32 {
    shr16(x, 1)
}

/// Divide by 2 via right shift (32-bit).
#[inline(always)]
pub fn half32(x: i32) -> i32 {
    shr32(x, 1)
}

// ---------------------------------------------------------------------------
// Multiply operations
// ---------------------------------------------------------------------------

/// 32×32 → 32 multiply (lower 32 bits, wrapping).
#[inline(always)]
pub fn mult32_32_32(a: i32, b: i32) -> i32 {
    a.wrapping_mul(b)
}

/// 16×16 → 32 multiply.
/// Matches C: `(opus_val32)(opus_val16)(a) * (opus_val32)(opus_val16)(b)`.
#[inline(always)]
pub fn mult16_16(a: i32, b: i32) -> i32 {
    (a as i16 as i32) * (b as i16 as i32)
}

/// 16×16 multiply-accumulate (wrapping, matches C overflow semantics).
#[inline(always)]
pub fn mac16_16(c: i32, a: i32, b: i32) -> i32 {
    c.wrapping_add(mult16_16(a, b))
}

// --- Shifted 16×16 multiplies ---

/// 16×16 multiply, >> 14.
#[inline(always)]
pub fn mult16_16_q14(a: i32, b: i32) -> i32 {
    shr(mult16_16(a, b), 14)
}

/// 16×16 multiply, >> 15.
#[inline(always)]
pub fn mult16_16_q15(a: i32, b: i32) -> i32 {
    shr(mult16_16(a, b), 15)
}

/// 16×16 multiply, + 16384 then >> 15 (round-to-nearest).
#[inline(always)]
pub fn mult16_16_p15(a: i32, b: i32) -> i32 {
    shr(16384 + mult16_16(a, b), 15)
}

// --- 16×32 multiplies (OPUS_FAST_INT64 path) ---

/// 16×32 multiply, >> 15.
#[inline(always)]
pub fn mult16_32_q15(a: i32, b: i32) -> i32 {
    ((a as i16 as i64) * (b as i64) >> 15) as i32
}

/// 16×32 multiply, >> 16.
#[inline(always)]
pub fn mult16_32_q16(a: i32, b: i32) -> i32 {
    ((a as i16 as i64) * (b as i64) >> 16) as i32
}

/// 16×32 multiply, round-to-nearest >> 16.
#[inline(always)]
pub fn mult16_32_p16(a: i32, b: i32) -> i32 {
    ((a as i16 as i64 * b as i64 + 32768) >> 16) as i32
}

// --- 32×32 multiplies (OPUS_FAST_INT64 path) ---

/// 32×32 multiply, >> 16.
#[inline(always)]
pub fn mult32_32_q16(a: i32, b: i32) -> i32 {
    ((a as i64) * (b as i64) >> 16) as i32
}

/// 32×32 multiply, >> 31.
#[inline(always)]
pub fn mult32_32_q31(a: i32, b: i32) -> i32 {
    ((a as i64) * (b as i64) >> 31) as i32
}

// --- Multiply-accumulate (16×32) ---

/// 16×32 MAC, >> 15. Uses decomposed form matching C `MAC16_32_Q15`.
/// Constraint: b must fit in 31 bits.
#[inline(always)]
pub fn mac16_32_q15(c: i32, a: i32, b: i32) -> i32 {
    c + mult16_16(a, shr(b, 15)) + shr(mult16_16(a, b & 0x00007fff), 15)
}

// --- Division ---

/// Divide 32-bit by 16-bit.
#[inline(always)]
pub fn div32_16(a: i32, b: i32) -> i32 {
    a / (b as i16 as i32)
}

/// Divide 32-bit by 32-bit.
#[inline(always)]
pub fn div32(a: i32, b: i32) -> i32 {
    a / b
}

// ---------------------------------------------------------------------------
// Compile-time Q-format conversion
// ---------------------------------------------------------------------------

/// Convert float constant to Q-format fixed-point (compile-time).
/// Matches C: `((opus_val16)(0.5 + x * (1 << bits)))`.
pub const fn qconst16(x: f64, bits: u32) -> i32 {
    (0.5 + x * ((1i64 << bits) as f64)) as i32
}

/// Convert float constant to Q-format fixed-point (compile-time).
/// Matches C: `((opus_val32)(0.5 + x * (1 << bits)))`.
pub const fn qconst32(x: f64, bits: u32) -> i32 {
    (0.5 + x * ((1i64 << bits) as f64)) as i32
}

// ---------------------------------------------------------------------------
// Signal conversion
// ---------------------------------------------------------------------------

/// Convert signal (Q(SIG_SHIFT=12)) to 16-bit word.
/// Matches C `SIG2WORD16_generic`.
#[inline(always)]
pub fn sig2word16(x: i32) -> i32 {
    let x = pshr32(x, SIG_SHIFT);
    let x = max32(x, -32768);
    let x = min32(x, 32767);
    extract16(x)
}

// ---------------------------------------------------------------------------
// Float conversion (from float_cast.h)
// ---------------------------------------------------------------------------

/// Round float to nearest integer (ties to even, matching SSE `cvtss2si`).
#[inline(always)]
pub fn float2int(x: f32) -> i32 {
    x.round_ties_even() as i32
}

/// Convert float [-1, 1] to i16 [-32768, 32767].
/// Matches C `FLOAT2INT16`.
#[inline(always)]
pub fn float2int16(x: f32) -> i16 {
    let x = x * CELT_SIG_SCALE;
    let x = if x > -32768.0 { x } else { -32768.0 };
    let x = if x < 32767.0 { x } else { 32767.0 };
    float2int(x) as i16
}

// ---------------------------------------------------------------------------
// FRAC_MUL16 (from mathops.h)
// ---------------------------------------------------------------------------

/// Fractional 16×16 multiply with rounding. Bit-exactness critical.
/// Matches C: `(16384 + (opus_int16)(a) * (opus_int16)(b)) >> 15`.
#[inline(always)]
pub fn frac_mul16(a: i32, b: i32) -> i32 {
    (16384 + (a as i16 as i32) * (b as i16 as i32)) >> 15
}
