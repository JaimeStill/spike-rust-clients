//! SIMD-accelerated implementations of performance-critical CELT functions.
//!
//! Uses the `wide` crate for safe SIMD abstractions over SSE2/AVX2/NEON. All
//! functions produce bit-exact output matching their scalar counterparts.
//!
//! The core primitive is `mac16_16_x4`: a 4-lane multiply-accumulate that
//! replicates the scalar `mac16_16` semantics (i16 truncation of both operands
//! before multiply, wrapping accumulate).

use crate::{uc, uc_set};
use wide::i32x4;

// ===========================================================================
// Core SIMD primitive
// ===========================================================================

/// 4-lane multiply-accumulate matching scalar `mac16_16` semantics.
///
/// For each lane i:
///   acc[i] = acc[i].wrapping_add((a[i] as i16 as i32) * (b[i] as i16 as i32))
///
/// The i16 truncation is achieved by sign-extending the low 16 bits:
///   (x << 16) >> 16  is equivalent to  x as i16 as i32
///
/// Since both operands fit in i16 after truncation, the product fits in 31 bits
/// (max: 32767 * 32767 = 1,073,676,289), so i32 multiply is sufficient.
#[inline(always)]
fn mac16_16_x4(acc: i32x4, a: i32x4, b: i32x4) -> i32x4 {
    // Sign-extend low 16 bits of each lane
    let a16 = (a << 16) >> 16;
    let b16 = (b << 16) >> 16;
    // Multiply (fits in i32 since inputs are in i16 range) and accumulate
    acc + a16 * b16
}

// ===========================================================================
// xcorr_kernel — cross-correlation (Priority 1)
// ===========================================================================

/// SIMD implementation of `xcorr_kernel`.
///
/// Computes 4 cross-correlations simultaneously:
///   sum[i] += sum_{j=0}^{len-1} x[j] * y[j+i]  for i = 0..3
///
/// Uses `i32x4` to hold the 4 accumulators. Each iteration broadcasts one
/// x-value to all 4 lanes and loads 4 consecutive y-values, then applies
/// `mac16_16_x4`. This is simpler than the scalar version's manual 4x
/// unrolling because the 4-way parallelism lives in the SIMD lanes.
///
/// Preconditions: `len >= 3`, `x` has >= `len` elements, `y` has >= `len + 3` elements.
#[inline(always)]
pub(crate) fn xcorr_kernel_simd(x: &[i32], y: &[i32], sum: &mut [i32; 4], len: usize) {
    debug_assert!(len >= 3);
    assert!(
        x.len() >= len && y.len() >= len + 3,
        "xcorr_kernel: x needs len and y needs len + 3 elements"
    );

    let mut acc = i32x4::new(*sum);

    // Hot inner loop of pitch analysis — runs O(len) per call and is called
    // O(max_pitch/4) per frame. Preconditions above give provably-safe bounds
    // for x[j], y[j], y[j+1], y[j+2], y[j+3] across j < len.
    for j in 0..len {
        let xv = i32x4::splat(uc!(x, j));
        let yv = i32x4::new([uc!(y, j), uc!(y, j + 1), uc!(y, j + 2), uc!(y, j + 3)]);
        acc = mac16_16_x4(acc, xv, yv);
    }

    let arr = acc.to_array();
    sum[0] = arr[0];
    sum[1] = arr[1];
    sum[2] = arr[2];
    sum[3] = arr[3];
}

// ===========================================================================
// celt_maxabs32 — maximum absolute value scan (Priority 3a)
// ===========================================================================

/// SIMD implementation of `celt_maxabs32`.
///
/// Finds the maximum absolute value in a slice by tracking parallel max and
/// min values in `i32x4` lanes, then performing a horizontal reduction.
/// Returns `max(maxval, -minval)`.
#[inline(always)]
pub(crate) fn celt_maxabs32_simd(x: &[i32]) -> i32 {
    let chunks = x.len() / 4;
    let remainder = x.len() % 4;

    let mut maxv = i32x4::splat(0);
    let mut minv = i32x4::splat(0);

    // base = c * 4 with c < chunks = x.len() / 4 ⇒ base + 3 < x.len().
    for c in 0..chunks {
        let base = c * 4;
        let v = i32x4::new([
            uc!(x, base),
            uc!(x, base + 1),
            uc!(x, base + 2),
            uc!(x, base + 3),
        ]);
        maxv = maxv.max(v);
        minv = minv.min(v);
    }

    // Horizontal reduction
    let max_arr = maxv.to_array();
    let min_arr = minv.to_array();
    let mut maxval = max_arr[0];
    let mut minval = min_arr[0];
    for i in 1..4 {
        if max_arr[i] > maxval {
            maxval = max_arr[i];
        }
        if min_arr[i] < minval {
            minval = min_arr[i];
        }
    }

    // Handle remainder elements: tail_start + i < chunks*4 + remainder = x.len().
    let tail_start = chunks * 4;
    for i in 0..remainder {
        let v = uc!(x, tail_start + i);
        if v > maxval {
            maxval = v;
        }
        if v < minval {
            minval = v;
        }
    }

    if maxval > -minval { maxval } else { -minval }
}

// ===========================================================================
// denormalise_band_simd — scale a band's coefficients by gain (Priority 2)
// ===========================================================================

/// SIMD implementation of the inner loop of `denormalise_bands`.
///
/// For each element: `out[i] = pshr32(mult32_32_q31(shl32(x[i], 30 - NORM_SHIFT), g), shift)`
///
/// Since `g` and `shift` are constant within a band, we process 4 coefficients
/// per iteration. The 32×32→Q31 multiply requires 64-bit intermediates, so we
/// unpack to pairs of i64 values, multiply, shift, and repack.
#[inline(always)]
pub(crate) fn denormalise_band_simd(x: &[i32], out: &mut [i32], len: usize, g: i32, shift: i32) {
    use crate::types::{NORM_SHIFT, mult32_32_q31, pshr32, shl32};
    assert!(
        x.len() >= len && out.len() >= len,
        "denormalise_band: x or out is shorter than len"
    );

    let chunks = len / 4;
    let remainder = len % 4;
    let pre_shift = 30 - NORM_SHIFT;

    // base = c * 4 with c < chunks = len / 4 ⇒ base + 3 < len ≤ x.len() & out.len().
    for c in 0..chunks {
        let base = c * 4;
        // Scalar path using i64 intermediates — the `wide` crate's i32x4 can't
        // do the 64-bit multiply-shift we need, so we unroll 4 scalar ops which
        // the compiler can still auto-vectorize with the right instruction mix.
        uc_set!(
            out,
            base,
            pshr32(mult32_32_q31(shl32(uc!(x, base), pre_shift), g), shift)
        );
        uc_set!(
            out,
            base + 1,
            pshr32(mult32_32_q31(shl32(uc!(x, base + 1), pre_shift), g), shift)
        );
        uc_set!(
            out,
            base + 2,
            pshr32(mult32_32_q31(shl32(uc!(x, base + 2), pre_shift), g), shift)
        );
        uc_set!(
            out,
            base + 3,
            pshr32(mult32_32_q31(shl32(uc!(x, base + 3), pre_shift), g), shift)
        );
    }

    let tail = chunks * 4;
    for i in 0..remainder {
        uc_set!(
            out,
            tail + i,
            pshr32(mult32_32_q31(shl32(uc!(x, tail + i), pre_shift), g), shift)
        );
    }
}

// ===========================================================================
// mdct_window_simd — MDCT overlap-add windowing (Priority 1)
// ===========================================================================

/// SIMD implementation of the MDCT TDAC windowing loop.
///
/// Applies the synthesis window to the overlap region:
///   out_fwd[i] = s_mul(x_fwd, w_desc) - s_mul(x_rev, w_asc)   (forward half)
///   out_rev[i] = s_mul(x_fwd, w_asc)  + s_mul(x_rev, w_desc)   (reverse half)
///
/// where s_mul(a, b) = mult16_32_q15(b, a) = (b as i16 as i64) * (a as i64) >> 15.
///
/// The window values are i16, so we use `i32x4` multiply with truncation.
/// Each iteration processes 4 forward + 4 reverse elements.
#[inline(always)]
pub(crate) fn mdct_window_simd(output: &mut [i32], window: &[i16], overlap: usize) {
    assert!(
        output.len() >= overlap && window.len() >= overlap,
        "mdct_window: output or window is shorter than overlap"
    );
    let half = overlap / 2;
    let chunks = half / 4;
    let remainder = half % 4;

    // Forward: yp walks 0..half, xp walks (overlap-1) down. yp < half ≤ overlap/2,
    // xp ∈ [overlap/2, overlap-1]. Both < output.len() & window.len() = overlap.
    for c in 0..chunks {
        let base = c * 4;
        for k in 0..4 {
            let yp = base + k;
            let xp = overlap - 1 - base - k;

            let x_fwd = uc!(output, xp);
            let x_rev = uc!(output, yp);
            let w_asc = uc!(window, yp) as i32;
            let w_desc = uc!(window, xp) as i32;

            // C relies on signed i32 wrap-around here (the sum of two Q15 products
            // can exceed i32 range with extreme signal values from garbage input).
            uc_set!(
                output,
                yp,
                s_mul_inline(x_rev, w_desc).wrapping_sub(s_mul_inline(x_fwd, w_asc))
            );
            uc_set!(
                output,
                xp,
                s_mul_inline(x_rev, w_asc).wrapping_add(s_mul_inline(x_fwd, w_desc))
            );
        }
    }

    let tail = chunks * 4;
    for i in 0..remainder {
        let yp = tail + i;
        let xp = overlap - 1 - tail - i;
        let w_asc = uc!(window, yp) as i32;
        let w_desc = uc!(window, xp) as i32;

        let x_fwd = uc!(output, xp);
        let x_rev = uc!(output, yp);

        uc_set!(
            output,
            yp,
            s_mul_inline(x_rev, w_desc).wrapping_sub(s_mul_inline(x_fwd, w_asc))
        );
        uc_set!(
            output,
            xp,
            s_mul_inline(x_rev, w_asc).wrapping_add(s_mul_inline(x_fwd, w_desc))
        );
    }
}

/// Inline s_mul matching `mult16_32_q15(b, a)` — window coeff `b` is i16 range.
#[inline(always)]
fn s_mul_inline(a: i32, b: i32) -> i32 {
    ((b as i16 as i64) * (a as i64) >> 15) as i32
}

// ===========================================================================
// Tests
// ===========================================================================
