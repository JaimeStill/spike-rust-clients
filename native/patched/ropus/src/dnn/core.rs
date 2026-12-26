//! DNN Core — Neural network inference engine for Opus 1.4+.
//!
//! Matches the C reference: `nnet.c`, `nnet_arch.h`, `nndsp.c`, `vec.h`,
//! `common.h`, `parse_lpcnet_weights.c`, `tansig_table.h`.
//!
//! All computation is IEEE 754 single-precision float. No fixed-point
//! arithmetic in this module (unlike CELT/SILK core).


use crate::allocation;

// ===========================================================================
// Constants
// ===========================================================================

// Activation function IDs (matches nnet.h)
pub const ACTIVATION_LINEAR: i32 = 0;
pub const ACTIVATION_SIGMOID: i32 = 1;
pub const ACTIVATION_TANH: i32 = 2;
pub const ACTIVATION_RELU: i32 = 3;
pub const ACTIVATION_SOFTMAX: i32 = 4;
pub const ACTIVATION_SWISH: i32 = 5;
pub const ACTIVATION_EXP: i32 = 6;

// Weight types (matches nnet.h)

// Weight blob constants
pub const WEIGHT_BLOCK_SIZE: usize = 64;
const SPARSE_BLOCK_SIZE: usize = 32;

// Buffer size limits — upper bounds matching C reference.
// Actual sizes are computed dynamically; these only guard debug assertions.
const MAX_ACTIVATIONS: usize = 4096;
#[allow(dead_code)]
const MAX_INPUTS: usize = 2048;

// NNDSP constants (matches nndsp.h)




// ===========================================================================
// Tansig lookup table (matches tansig_table.h)
// ===========================================================================

/// Precomputed tanh(x) for x = 0.0, 0.05, 0.10, ..., 10.0 (201 entries).
/// Used by SIMD paths; the scalar fallback uses `tanh_approx` instead.
#[allow(dead_code)]
pub static TANSIG_TABLE: [f32; 201] = [
    0.000000, 0.039979, 0.079830, 0.119427, 0.158649, 0.197375, 0.235496, 0.272905, 0.309507,
    0.345214, 0.379949, 0.413644, 0.446244, 0.477700, 0.507977, 0.537050, 0.564900, 0.591519,
    0.616909, 0.641077, 0.664037, 0.685809, 0.706419, 0.725897, 0.744277, 0.761594, 0.777888,
    0.793199, 0.807569, 0.821040, 0.833655, 0.845456, 0.856485, 0.866784, 0.876393, 0.885352,
    0.893698, 0.901468, 0.908698, 0.915420, 0.921669, 0.927473, 0.932862, 0.937863, 0.942503,
    0.946806, 0.950795, 0.954492, 0.957917, 0.961090, 0.964028, 0.966747, 0.969265, 0.971594,
    0.973749, 0.975743, 0.977587, 0.979293, 0.980869, 0.982327, 0.983675, 0.984921, 0.986072,
    0.987136, 0.988119, 0.989027, 0.989867, 0.990642, 0.991359, 0.992020, 0.992631, 0.993196,
    0.993718, 0.994199, 0.994644, 0.995055, 0.995434, 0.995784, 0.996108, 0.996407, 0.996682,
    0.996937, 0.997172, 0.997389, 0.997590, 0.997775, 0.997946, 0.998104, 0.998249, 0.998384,
    0.998508, 0.998623, 0.998728, 0.998826, 0.998916, 0.999000, 0.999076, 0.999147, 0.999213,
    0.999273, 0.999329, 0.999381, 0.999428, 0.999472, 0.999513, 0.999550, 0.999585, 0.999617,
    0.999646, 0.999673, 0.999699, 0.999722, 0.999743, 0.999763, 0.999781, 0.999798, 0.999813,
    0.999828, 0.999841, 0.999853, 0.999865, 0.999875, 0.999885, 0.999893, 0.999902, 0.999909,
    0.999916, 0.999923, 0.999929, 0.999934, 0.999939, 0.999944, 0.999948, 0.999952, 0.999956,
    0.999959, 0.999962, 0.999965, 0.999968, 0.999970, 0.999973, 0.999975, 0.999977, 0.999978,
    0.999980, 0.999982, 0.999983, 0.999984, 0.999986, 0.999987, 0.999988, 0.999989, 0.999990,
    0.999990, 0.999991, 0.999992, 0.999992, 0.999993, 0.999994, 0.999994, 0.999994, 0.999995,
    0.999995, 0.999996, 0.999996, 0.999996, 0.999997, 0.999997, 0.999997, 0.999997, 0.999997,
    0.999998, 0.999998, 0.999998, 0.999998, 0.999998, 0.999998, 0.999999, 0.999999, 0.999999,
    0.999999, 0.999999, 0.999999, 0.999999, 0.999999, 0.999999, 0.999999, 0.999999, 0.999999,
    0.999999, 1.000000, 1.000000, 1.000000, 1.000000, 1.000000, 1.000000, 1.000000, 1.000000,
    1.000000, 1.000000, 1.000000,
];

// ===========================================================================
// Types
// ===========================================================================

/// Generic sparse affine transformation layer.
/// Matches C `LinearLayer` from nnet.h.
///
/// Weight data is owned (copied from weight blob during init).
/// The C reference uses zero-copy pointers into the blob, but safe Rust
/// requires either lifetimes or owned data. We choose owned for API simplicity.
#[derive(Clone, Debug, Default)]
pub struct LinearLayer {
    pub bias: Option<Vec<f32>>,
    pub subias: Option<Vec<f32>>,
    pub weights: Option<Vec<i8>>,
    pub float_weights: Option<Vec<f32>>,
    pub weights_idx: Option<Vec<i32>>,
    pub diag: Option<Vec<f32>>,
    pub scale: Option<Vec<f32>>,
    pub nb_inputs: usize,
    pub nb_outputs: usize,
}

/// 2D convolution layer.
/// Matches C `Conv2dLayer` from nnet.h.
#[derive(Clone, Debug, Default)]
pub struct Conv2dLayer {
    pub bias: Option<Vec<f32>>,
    pub float_weights: Option<Vec<f32>>,
    pub in_channels: usize,
    pub out_channels: usize,
    pub ktime: usize,
    pub kheight: usize,
}

/// Named weight array parsed from a binary weight blob.
/// Matches C `WeightArray` from nnet.h.
#[derive(Clone, Debug)]
pub struct WeightArray {
    pub name: String,
    pub size: usize,
    pub data: Vec<u8>,
}







// ===========================================================================
// C math compatibility helpers (private)
// ===========================================================================





// ===========================================================================
// Approximation functions (matches vec.h, common.h)
// ===========================================================================

/// Rational Padé approximation of tanh(x).
/// Matches C `tanh_approx` from vec.h. Clamped to [-1, 1].
/// Max error ~1e-5 in [-8, 8].
#[inline]
pub fn tanh_approx(x: f32) -> f32 {
    const N0: f32 = 952.52801514;
    const N1: f32 = 96.39235687;
    const N2: f32 = 0.60863042;
    const D0: f32 = 952.72399902;
    const D1: f32 = 413.36801147;
    const D2: f32 = 11.88600922;

    let x2 = x * x;
    // fmadd(a,b,c) = a*b+c in C — standard float multiply-add
    let num = (N2 * x2 + N1) * x2 + N0;
    let den = (D2 * x2 + D1) * x2 + D0;
    let result = num * x / den;
    // Clamp to [-1, 1]
    if result > 1.0 {
        1.0
    } else if result < -1.0 {
        -1.0
    } else {
        result
    }
}

/// Sigmoid approximation derived from tanh.
/// Matches C `sigmoid_approx` from vec.h.
#[inline]
pub fn sigmoid_approx(x: f32) -> f32 {
    0.5 + 0.5 * tanh_approx(0.5 * x)
}

/// Fast 2^x approximation using IEEE 754 bit manipulation.
/// Matches C `lpcnet_exp2` from vec.h.
/// Returns 0.0 for x < -50.
#[inline]
pub fn lpcnet_exp2(x: f32) -> f32 {
    let integer = x.floor() as i32;
    if integer < -50 {
        return 0.0;
    }
    let frac = x - integer as f32;
    // Polynomial: K0 + K1*frac + K2*frac^2 + K3*frac^3
    let res = 0.99992522_f32 + frac * (0.69583354 + frac * (0.22606716 + 0.078024523 * frac));
    let mut bits = res.to_bits();
    // Add integer to IEEE 754 exponent field, clear sign bit
    bits = bits.wrapping_add((integer as u32).wrapping_shl(23)) & 0x7FFFFFFF;
    f32::from_bits(bits)
}

/// Fast exp(x) approximation: exp(x) = 2^(x * log2(e)).
/// Matches C `lpcnet_exp` macro from vec.h.
#[inline]
pub fn lpcnet_exp(x: f32) -> f32 {
    lpcnet_exp2(x * 1.44269504)
}





// ===========================================================================
// Vector operations (private, in-place)
// ===========================================================================

/// Element-wise tanh approximation in-place.
fn vec_tanh(data: &mut [f32], n: usize) {
    for i in 0..n {
        data[i] = tanh_approx(data[i]);
    }
}

/// Element-wise sigmoid approximation in-place.
fn vec_sigmoid(data: &mut [f32], n: usize) {
    for i in 0..n {
        data[i] = sigmoid_approx(data[i]);
    }
}

/// Element-wise exp via lpcnet_exp, in-place.
/// Named `softmax` in C (vec.h) but it's just element-wise exp, not normalized.
fn softmax_exp(data: &mut [f32], n: usize) {
    for i in 0..n {
        data[i] = lpcnet_exp(data[i]);
    }
}

/// Swish activation: y = x * sigmoid(x). Uses temporary buffer.
fn vec_swish(data: &mut [f32], n: usize) {
    debug_assert!(n <= MAX_ACTIVATIONS);
    let mut tmp = vec![0.0f32; n];
    for i in 0..n {
        tmp[i] = sigmoid_approx(data[i]);
    }
    for i in 0..n {
        data[i] *= tmp[i];
    }
}

// ===========================================================================
// GEMV primitives (private, matches vec.h)
// ===========================================================================

/// Dense float SGEMV. Column-major weights: W(i,j) = weights[j*col_stride + i].
/// Matches C `sgemv` from vec.h (scalar fallback path).
fn sgemv(out: &mut [f32], weights: &[f32], rows: usize, cols: usize, col_stride: usize, x: &[f32]) {
    for i in 0..rows {
        out[i] = 0.0;
        for j in 0..cols {
            out[i] += weights[j * col_stride + i] * x[j];
        }
    }
}

/// Sparse float SGEMV with 8×4 block structure.
/// Matches C `sparse_sgemv8x4` from vec.h.
///
/// Weight block layout (input-major): for output k ∈ [0,8), input s ∈ [0,4):
///   w[s*8 + k] is the weight for (output k, input s).
///
/// Index format: for each group of 8 output rows:
///   [count, pos0, pos1, ...] where pos is the starting column (4-aligned).
fn sparse_sgemv8x4(out: &mut [f32], weights: &[f32], idx: &[i32], rows: usize, x: &[f32]) {
    for v in out[..rows].iter_mut() {
        *v = 0.0;
    }
    let mut w_pos: usize = 0;
    let mut idx_pos: usize = 0;
    let mut i: usize = 0;
    while i < rows {
        let col_blocks = idx[idx_pos] as usize;
        idx_pos += 1;
        for _ in 0..col_blocks {
            let pos = idx[idx_pos] as usize;
            idx_pos += 1;
            let xj0 = x[pos];
            let xj1 = x[pos + 1];
            let xj2 = x[pos + 2];
            let xj3 = x[pos + 3];
            // Separate += per input group to match C accumulation order
            for k in 0..8 {
                out[i + k] += weights[w_pos + k] * xj0;
            }
            for k in 0..8 {
                out[i + k] += weights[w_pos + 8 + k] * xj1;
            }
            for k in 0..8 {
                out[i + k] += weights[w_pos + 16 + k] * xj2;
            }
            for k in 0..8 {
                out[i + k] += weights[w_pos + 24 + k] * xj3;
            }
            w_pos += 32;
        }
        i += 8;
    }
}

/// Dense int8 quantized GEMV with 8×4 blocking.
/// Matches C `cgemv8x4` from vec.h (non-USE_SU_BIAS path).
///
/// Weight block layout (output-major): for output k ∈ [0,8), input s ∈ [0,4):
///   w[k*4 + s] is the weight for (output k, input s).
fn cgemv8x4(out: &mut [f32], w: &[i8], scale: &[f32], rows: usize, cols: usize, x: &[f32]) {
    // Quantize input to signed int8: round(127 * x)
    // C: x[i] = (int)floor(.5+127*_x[i]) — 0.5 is double, so promotes to double
    let mut qx = vec![0i8; cols];
    for i in 0..cols {
        qx[i] = (0.5_f64 + 127.0 * x[i] as f64).floor() as i32 as i8;
    }
    for v in out[..rows].iter_mut() {
        *v = 0.0;
    }
    let mut w_pos: usize = 0;
    let mut i: usize = 0;
    while i < rows {
        let mut j: usize = 0;
        while j < cols {
            let xj0 = qx[j] as f32;
            let xj1 = qx[j + 1] as f32;
            let xj2 = qx[j + 2] as f32;
            let xj3 = qx[j + 3] as f32;
            // Parenthesized sum matches C: y[k] += (w[k*4]*xj0 + w[k*4+1]*xj1 + ...)
            for k in 0..8 {
                out[i + k] += w[w_pos + k * 4] as f32 * xj0
                    + w[w_pos + k * 4 + 1] as f32 * xj1
                    + w[w_pos + k * 4 + 2] as f32 * xj2
                    + w[w_pos + k * 4 + 3] as f32 * xj3;
            }
            w_pos += 32;
            j += 4;
        }
        i += 8;
    }
    // Dequantize: per-output scale factor
    for i in 0..rows {
        out[i] *= scale[i];
    }
}

/// Sparse int8 quantized GEMV with 8×4 block structure.
/// Matches C `sparse_cgemv8x4` from vec.h (non-USE_SU_BIAS path).
fn sparse_cgemv8x4(
    out: &mut [f32],
    w: &[i8],
    idx: &[i32],
    scale: &[f32],
    rows: usize,
    cols: usize,
    x: &[f32],
) {
    let mut qx = vec![0i8; cols];
    for i in 0..cols {
        qx[i] = (0.5_f64 + 127.0 * x[i] as f64).floor() as i32 as i8;
    }
    for v in out[..rows].iter_mut() {
        *v = 0.0;
    }
    let mut w_pos: usize = 0;
    let mut idx_pos: usize = 0;
    let mut i: usize = 0;
    while i < rows {
        let col_blocks = idx[idx_pos] as usize;
        idx_pos += 1;
        for _ in 0..col_blocks {
            let pos = idx[idx_pos] as usize;
            idx_pos += 1;
            let xj0 = qx[pos] as i32;
            let xj1 = qx[pos + 1] as i32;
            let xj2 = qx[pos + 2] as i32;
            let xj3 = qx[pos + 3] as i32;
            for k in 0..8 {
                out[i + k] += (w[w_pos + k * 4] as i32 * xj0
                    + w[w_pos + k * 4 + 1] as i32 * xj1
                    + w[w_pos + k * 4 + 2] as i32 * xj2
                    + w[w_pos + k * 4 + 3] as i32 * xj3) as f32;
            }
            w_pos += 32;
        }
        i += 8;
    }
    for i in 0..rows {
        out[i] *= scale[i];
    }
}

// ===========================================================================
// Core compute functions
// ===========================================================================

/// Linear transform: out = W * in + bias [+ diag].
/// Matches C `compute_linear_c` from nnet_arch.h.
///
/// Dispatches to the appropriate GEMV based on weight storage format.
/// `out` and `input` must not alias.
pub fn compute_linear(linear: &LinearLayer, out: &mut [f32], input: &[f32]) {
    let m = linear.nb_inputs;
    let n = linear.nb_outputs;

    if let Some(ref fw) = linear.float_weights {
        if let Some(ref idx) = linear.weights_idx {
            sparse_sgemv8x4(out, fw, idx, n, input);
        } else {
            sgemv(out, fw, n, m, n, input);
        }
    } else if let Some(ref w) = linear.weights {
        let scale = linear.scale.as_ref().expect("int8 weights require scale");
        if let Some(ref idx) = linear.weights_idx {
            sparse_cgemv8x4(out, w, idx, scale, n, m, input);
        } else {
            cgemv8x4(out, w, scale, n, m, input);
        }
    } else {
        // No weights — output zeros
        for v in out[..n].iter_mut() {
            *v = 0.0;
        }
    }

    // Add bias
    if let Some(ref bias) = linear.bias {
        for i in 0..n {
            out[i] += bias[i];
        }
    }

    // Add diagonal (GRU recurrent weights only)
    if let Some(ref diag) = linear.diag {
        debug_assert_eq!(3 * m, n, "diag requires 3*nb_inputs == nb_outputs");
        for i in 0..m {
            out[i] += diag[i] * input[i];
            out[i + m] += diag[i + m] * input[i];
            out[i + 2 * m] += diag[i + 2 * m] * input[i];
        }
    }
}

/// Apply activation function in-place on the first `n` elements of `output`.
/// Matches C `compute_activation_c` from nnet_arch.h.
///
/// SOFTMAX_HACK is active (production Opus behavior): ACTIVATION_SOFTMAX
/// is treated as identity.
pub fn compute_activation(output: &mut [f32], n: usize, activation: i32) {
    match activation {
        ACTIVATION_SIGMOID => vec_sigmoid(output, n),
        ACTIVATION_TANH => vec_tanh(output, n),
        ACTIVATION_RELU => {
            for i in 0..n {
                if output[i] < 0.0 {
                    output[i] = 0.0;
                }
            }
        }
        ACTIVATION_SOFTMAX => {
            // SOFTMAX_HACK: identity pass-through (production Opus behavior).
            // The normalization is handled downstream.
        }
        ACTIVATION_SWISH => vec_swish(output, n),
        ACTIVATION_EXP => softmax_exp(output, n),
        _ => {
            // ACTIVATION_LINEAR: no-op (already in-place)
            debug_assert_eq!(activation, ACTIVATION_LINEAR);
        }
    }
}

/// Dense layer: output = activation(W * input + bias).
/// Matches C `compute_generic_dense` from nnet.c.
pub fn compute_generic_dense(
    layer: &LinearLayer,
    output: &mut [f32],
    input: &[f32],
    activation: i32,
) {
    compute_linear(layer, output, input);
    compute_activation(output, layer.nb_outputs, activation);
}

/// GRU recurrent cell. Updates `state` in-place.
/// Matches C `compute_generic_gru` from nnet.c.
///
/// `input_weights`: [M] → [3N], `recurrent_weights`: [N] → [3N].
/// `state` has length N, `input` has length M.
pub fn compute_generic_gru(
    input_weights: &LinearLayer,
    recurrent_weights: &LinearLayer,
    state: &mut [f32],
    input: &[f32],
) {
    let n = recurrent_weights.nb_inputs;
    let three_n = recurrent_weights.nb_outputs;
    debug_assert_eq!(3 * n, three_n);
    debug_assert_eq!(input_weights.nb_outputs, three_n);

    let mut zrh = vec![0.0f32; three_n];
    let mut recur = vec![0.0f32; three_n];

    // Input and recurrent linear transforms
    compute_linear(input_weights, &mut zrh, input);
    compute_linear(recurrent_weights, &mut recur, state);

    // Add recurrent contribution to z and r gates
    for i in 0..2 * n {
        zrh[i] += recur[i];
    }

    // Sigmoid on z and r gates
    compute_activation(&mut zrh, 2 * n, ACTIVATION_SIGMOID);

    // Gated recurrent contribution to candidate h:
    // h[i] += recur_h[i] * r[i]
    for i in 0..n {
        zrh[2 * n + i] += recur[2 * n + i] * zrh[n + i];
    }

    // Tanh on candidate h
    compute_activation(&mut zrh[2 * n..], n, ACTIVATION_TANH);

    // Final state update: state = z * old_state + (1-z) * h
    for i in 0..n {
        let z_i = zrh[i];
        let h_i = zrh[2 * n + i];
        zrh[2 * n + i] = z_i * state[i] + (1.0 - z_i) * h_i;
    }
    state[..n].copy_from_slice(&zrh[2 * n..3 * n]);
}

/// Gated Linear Unit: output = input * sigmoid(W * input + bias).
/// Matches C `compute_glu` from nnet.c (output != input case).
pub fn compute_glu(layer: &LinearLayer, output: &mut [f32], input: &[f32]) {
    let n = layer.nb_outputs;
    debug_assert_eq!(layer.nb_inputs, n);
    let mut act2 = vec![0.0f32; n];
    compute_linear(layer, &mut act2, input);
    compute_activation(&mut act2, n, ACTIVATION_SIGMOID);
    for i in 0..n {
        output[i] = input[i] * act2[i];
    }
}




/// Causal 1D convolution.
/// Matches C `compute_generic_conv1d` from nnet.c.
///
/// The kernel is flattened into `layer.nb_inputs` = kernel_size * input_size.
/// `mem` holds (kernel_size - 1) previous frames, size = nb_inputs - input_size.
pub fn compute_generic_conv1d(
    layer: &LinearLayer,
    output: &mut [f32],
    mem: &mut [f32],
    input: &[f32],
    input_size: usize,
    activation: i32,
) {
    let mem_size = layer.nb_inputs - input_size;
    let mut tmp = vec![0.0f32; layer.nb_inputs];

    // Concatenate history and current input
    if layer.nb_inputs != input_size {
        tmp[..mem_size].copy_from_slice(&mem[..mem_size]);
    }
    tmp[mem_size..].copy_from_slice(&input[..input_size]);

    compute_linear(layer, output, &tmp);
    compute_activation(output, layer.nb_outputs, activation);

    // Update memory: shift out oldest frame, shift in current
    if layer.nb_inputs != input_size {
        mem[..mem_size].copy_from_slice(&tmp[input_size..layer.nb_inputs]);
    }
}

/// Dilated causal 1D convolution.
/// Matches C `compute_generic_conv1d_dilation` from nnet.c.
///
/// For dilation > 1, samples are gathered from `mem` at stride `dilation * input_size`.
pub fn compute_generic_conv1d_dilation(
    layer: &LinearLayer,
    output: &mut [f32],
    mem: &mut [f32],
    input: &[f32],
    input_size: usize,
    dilation: usize,
    activation: i32,
) {
    let ksize = layer.nb_inputs / input_size;
    let mut tmp = vec![0.0f32; layer.nb_inputs];

    if dilation == 1 {
        let mem_size = layer.nb_inputs - input_size;
        tmp[..mem_size].copy_from_slice(&mem[..mem_size]);
    } else {
        // Gather history taps at dilated stride
        for i in 0..ksize - 1 {
            let dst = i * input_size;
            let src = i * input_size * dilation;
            tmp[dst..dst + input_size].copy_from_slice(&mem[src..src + input_size]);
        }
    }
    // Current input is the last tap
    tmp[layer.nb_inputs - input_size..].copy_from_slice(&input[..input_size]);

    compute_linear(layer, output, &tmp);
    compute_activation(output, layer.nb_outputs, activation);

    if dilation == 1 {
        let mem_size = layer.nb_inputs - input_size;
        mem[..mem_size].copy_from_slice(&tmp[input_size..layer.nb_inputs]);
    } else {
        // Shift mem left by input_size, append current input at end
        let total_mem = input_size * dilation * (ksize - 1);
        mem.copy_within(input_size..total_mem, 0);
        mem[total_mem - input_size..total_mem].copy_from_slice(&input[..input_size]);
    }
}

// ===========================================================================
// Conv2D (matches nnet_arch.h)
// ===========================================================================

/// General 2D convolution kernel.
/// Weight layout: [out_channels][in_channels][ktime][kheight]
/// Input layout:  [ktime][in_channels][height + kheight - 1]
fn conv2d_float(
    out: &mut [f32],
    weights: &[f32],
    in_channels: usize,
    out_channels: usize,
    ktime: usize,
    kheight: usize,
    input: &[f32],
    height: usize,
    hstride: usize,
) {
    let in_stride = height + kheight - 1;
    for i in 0..out_channels {
        for j in 0..height {
            out[i * hstride + j] = 0.0;
        }
        for m in 0..in_channels {
            for t in 0..ktime {
                for h in 0..kheight {
                    for j in 0..height {
                        out[i * hstride + j] += weights[i * in_channels * ktime * kheight
                            + m * ktime * kheight
                            + t * kheight
                            + h]
                            * input[t * in_channels * in_stride + m * in_stride + j + h];
                    }
                }
            }
        }
    }
}

/// Specialized 3×3 convolution with fully unrolled inner loops.
/// Matches C `conv2d_3x3_float` from nnet_arch.h.
fn conv2d_3x3_float(
    out: &mut [f32],
    weights: &[f32],
    in_channels: usize,
    out_channels: usize,
    input: &[f32],
    height: usize,
    hstride: usize,
) {
    let kheight = 3;
    let ktime = 3;
    let in_stride = height + kheight - 1;
    for i in 0..out_channels {
        for j in 0..height {
            out[i * hstride + j] = 0.0;
        }
        for m in 0..in_channels {
            let wb = i * in_channels * ktime * kheight + m * ktime * kheight;
            for j in 0..height {
                out[i * hstride + j] += weights[wb + 0 * kheight + 0]
                    * input[0 * in_channels * in_stride + m * in_stride + j + 0]
                    + weights[wb + 0 * kheight + 1]
                        * input[0 * in_channels * in_stride + m * in_stride + j + 1]
                    + weights[wb + 0 * kheight + 2]
                        * input[0 * in_channels * in_stride + m * in_stride + j + 2]
                    + weights[wb + 1 * kheight + 0]
                        * input[1 * in_channels * in_stride + m * in_stride + j + 0]
                    + weights[wb + 1 * kheight + 1]
                        * input[1 * in_channels * in_stride + m * in_stride + j + 1]
                    + weights[wb + 1 * kheight + 2]
                        * input[1 * in_channels * in_stride + m * in_stride + j + 2]
                    + weights[wb + 2 * kheight + 0]
                        * input[2 * in_channels * in_stride + m * in_stride + j + 0]
                    + weights[wb + 2 * kheight + 1]
                        * input[2 * in_channels * in_stride + m * in_stride + j + 1]
                    + weights[wb + 2 * kheight + 2]
                        * input[2 * in_channels * in_stride + m * in_stride + j + 2];
            }
        }
    }
}

/// 2D convolution processing one time frame. Maintains temporal history in `mem`.
/// Matches C `compute_conv2d_c` from nnet_arch.h.
pub fn compute_conv2d(
    conv: &Conv2dLayer,
    out: &mut [f32],
    mem: &mut [f32],
    input: &[f32],
    height: usize,
    hstride: usize,
    activation: i32,
) {
    let time_stride = conv.in_channels * (height + conv.kheight - 1);
    let in_buf_size = conv.ktime * time_stride;
    let mut in_buf = vec![0.0f32; in_buf_size];

    // Build input buffer: [mem (ktime-1 frames) | current input (1 frame)]
    let mem_frames = (conv.ktime - 1) * time_stride;
    in_buf[..mem_frames].copy_from_slice(&mem[..mem_frames]);
    in_buf[mem_frames..mem_frames + time_stride].copy_from_slice(&input[..time_stride]);

    // Update mem for next call: drop first frame, keep the rest
    mem[..mem_frames].copy_from_slice(&in_buf[time_stride..in_buf_size]);

    let weights = conv
        .float_weights
        .as_ref()
        .expect("conv2d requires float weights");
    if conv.kheight == 3 && conv.ktime == 3 {
        conv2d_3x3_float(
            out,
            weights,
            conv.in_channels,
            conv.out_channels,
            &in_buf,
            height,
            hstride,
        );
    } else {
        conv2d_float(
            out,
            weights,
            conv.in_channels,
            conv.out_channels,
            conv.ktime,
            conv.kheight,
            &in_buf,
            height,
            hstride,
        );
    }

    // Add per-channel bias
    if let Some(ref bias) = conv.bias {
        for i in 0..conv.out_channels {
            for j in 0..height {
                out[i * hstride + j] += bias[i];
            }
        }
    }

    // Per-channel activation
    for i in 0..conv.out_channels {
        let start = i * hstride;
        compute_activation(&mut out[start..], height, activation);
    }
}

// ===========================================================================
// Weight parsing (matches parse_lpcnet_weights.c)
// ===========================================================================

/// Read a native-endian i32 from a byte slice at the given offset.
fn read_i32_ne(data: &[u8], offset: usize) -> i32 {
    i32::from_ne_bytes([
        data[offset],
        data[offset + 1],
        data[offset + 2],
        data[offset + 3],
    ])
}

fn bytes_to_f32_vec(data: &[u8]) -> Result<Vec<f32>, ()> {
    let mut values = allocation::try_vec_with_capacity(data.len() / 4)?;
    values.extend(
        data.as_chunks::<4>()
            .0
            .iter()
            .map(|c| f32::from_ne_bytes(*c)),
    );
    Ok(values)
}

fn bytes_to_i8_vec(data: &[u8]) -> Result<Vec<i8>, ()> {
    let mut values = allocation::try_vec_with_capacity(data.len())?;
    values.extend(data.iter().map(|&b| b as i8));
    Ok(values)
}

fn bytes_to_i32_vec(data: &[u8]) -> Result<Vec<i32>, ()> {
    let mut values = allocation::try_vec_with_capacity(data.len() / 4)?;
    values.extend(
        data.as_chunks::<4>()
            .0
            .iter()
            .map(|c| i32::from_ne_bytes(*c)),
    );
    Ok(values)
}

/// Parse one weight record from the blob. Advances `offset`.
/// Matches C `parse_record` from parse_lpcnet_weights.c.
fn parse_record(data: &[u8], offset: &mut usize) -> Result<WeightArray, i32> {
    let remaining = data.len() - *offset;
    if remaining < WEIGHT_BLOCK_SIZE {
        return Err(-1);
    }
    let base = *offset;
    let _version = read_i32_ne(data, base + 4);
    let size = read_i32_ne(data, base + 12);
    let block_size = read_i32_ne(data, base + 16);

    if block_size < size {
        return Err(-1);
    }
    if block_size as usize > remaining - WEIGHT_BLOCK_SIZE {
        return Err(-1);
    }
    // Name must be null-terminated within the 44-byte field
    if data[base + 63] != 0 {
        return Err(-1);
    }
    if size < 0 {
        return Err(-1);
    }

    // Parse null-terminated name from bytes 20..64
    let name_bytes = &data[base + 20..base + 64];
    let nul_pos = name_bytes.iter().position(|&b| b == 0).unwrap_or(44);
    let name = allocation::try_string_from_utf8_lossy(&name_bytes[..nul_pos]).map_err(|_| -1)?;

    let data_start = base + WEIGHT_BLOCK_SIZE;
    let data_end = data_start + size as usize;
    let array_data = allocation::try_vec_from_slice(&data[data_start..data_end]).map_err(|_| -1)?;

    *offset = base + WEIGHT_BLOCK_SIZE + block_size as usize;

    Ok(WeightArray {
        name,
        size: size as usize,
        data: array_data,
    })
}

/// Parse a binary weight blob into an array of named weight arrays.
/// Matches C `parse_weights` from parse_lpcnet_weights.c.
/// Returns the array on success, or Err(-1) on parse failure.
pub fn parse_weights(data: &[u8]) -> Result<Vec<WeightArray>, i32> {
    // A record is at least one header wide, so this upper bound prevents a
    // later infallible Vec growth while retaining the historical minimum.
    let capacity = 20.max(data.len() / WEIGHT_BLOCK_SIZE);
    let mut list = allocation::try_vec_with_capacity(capacity).map_err(|_| -1)?;
    let mut offset = 0;
    while offset < data.len() {
        let array = parse_record(data, &mut offset)?;
        // C accepts a record only when parse_record returns size > 0.
        if array.size == 0 {
            return Err(-1);
        }
        list.push(array);
    }
    Ok(list)
}

/// Find the first array with this name, then require an exact size match
/// (C `find_array_entry` + size check).
fn find_array_check<'a>(
    arrays: &'a [WeightArray],
    name: &str,
    expected_size: usize,
) -> Option<&'a WeightArray> {
    arrays
        .iter()
        .find(|a| a.name == name)
        .filter(|a| a.size == expected_size)
}

/// Find a named array — returns None if name absent, Err if name present but size wrong.
fn opt_array_check<'a>(
    arrays: &'a [WeightArray],
    name: &str,
    expected_size: usize,
) -> Result<Option<&'a WeightArray>, ()> {
    match arrays.iter().find(|a| a.name == name) {
        Some(a) if a.size == expected_size => Ok(Some(a)),
        Some(_) => Err(()), // Size mismatch
        None => Ok(None),
    }
}

/// Validate a sparse index structure. Returns total number of 8×4 blocks.
/// Matches C `find_idx_check` from parse_lpcnet_weights.c.
fn find_idx_check(
    arrays: &[WeightArray],
    name: &str,
    nb_in: usize,
    nb_out: usize,
) -> Result<(Vec<i32>, usize), ()> {
    let arr = arrays.iter().find(|a| a.name == name).ok_or(())?;
    let idx = bytes_to_i32_vec(&arr.data)?;
    let mut total_blocks: usize = 0;
    let mut remaining_outs = nb_out as i32;
    let mut pos: usize = 0;

    while pos < idx.len() {
        let nb_blocks = usize::try_from(idx[pos]).map_err(|_| ())?;
        pos += 1;
        if nb_blocks > idx.len() - pos {
            return Err(());
        }
        for _ in 0..nb_blocks {
            let col_pos = usize::try_from(idx[pos]).map_err(|_| ())?;
            pos += 1;
            if col_pos.saturating_add(3) >= nb_in || (col_pos & 0x3) != 0 {
                return Err(());
            }
        }
        remaining_outs -= 8;
        total_blocks += nb_blocks;
    }
    if remaining_outs != 0 {
        return Err(());
    }
    Ok((idx, total_blocks))
}

/// Initialize a LinearLayer from named weight arrays.
/// Matches C `linear_init` from parse_lpcnet_weights.c.
/// Returns Ok(layer) on success, Err(()) if a required array is missing or wrong size.
pub fn linear_init(
    arrays: &[WeightArray],
    bias_name: Option<&str>,
    subias_name: Option<&str>,
    weights_name: Option<&str>,
    float_weights_name: Option<&str>,
    weights_idx_name: Option<&str>,
    diag_name: Option<&str>,
    scale_name: Option<&str>,
    nb_inputs: usize,
    nb_outputs: usize,
) -> Result<LinearLayer, ()> {
    let mut layer = LinearLayer {
        nb_inputs,
        nb_outputs,
        ..Default::default()
    };

    if let Some(name) = bias_name {
        let arr = find_array_check(arrays, name, nb_outputs * 4).ok_or(())?;
        layer.bias = Some(bytes_to_f32_vec(&arr.data)?);
    }
    if let Some(name) = subias_name {
        let arr = find_array_check(arrays, name, nb_outputs * 4).ok_or(())?;
        layer.subias = Some(bytes_to_f32_vec(&arr.data)?);
    }

    if let Some(idx_name) = weights_idx_name {
        let (idx_data, total_blocks) = find_idx_check(arrays, idx_name, nb_inputs, nb_outputs)?;
        layer.weights_idx = Some(idx_data);
        if let Some(name) = weights_name {
            let arr = find_array_check(arrays, name, SPARSE_BLOCK_SIZE * total_blocks).ok_or(())?;
            layer.weights = Some(bytes_to_i8_vec(&arr.data)?);
        }
        if let Some(name) = float_weights_name {
            if let Some(arr) = opt_array_check(arrays, name, SPARSE_BLOCK_SIZE * total_blocks * 4)?
            {
                layer.float_weights = Some(bytes_to_f32_vec(&arr.data)?);
            }
        }
    } else {
        if let Some(name) = weights_name {
            let arr = find_array_check(arrays, name, nb_inputs * nb_outputs).ok_or(())?;
            layer.weights = Some(bytes_to_i8_vec(&arr.data)?);
        }
        if let Some(name) = float_weights_name {
            if let Some(arr) = opt_array_check(arrays, name, nb_inputs * nb_outputs * 4)? {
                layer.float_weights = Some(bytes_to_f32_vec(&arr.data)?);
            }
        }
    }

    if let Some(name) = diag_name {
        let arr = find_array_check(arrays, name, nb_outputs * 4).ok_or(())?;
        layer.diag = Some(bytes_to_f32_vec(&arr.data)?);
    }
    if weights_name.is_some() {
        let sname = scale_name.ok_or(())?;
        let arr = find_array_check(arrays, sname, nb_outputs * 4).ok_or(())?;
        layer.scale = Some(bytes_to_f32_vec(&arr.data)?);
    }

    Ok(layer)
}

/// Initialize a Conv2dLayer from named weight arrays.
/// Matches C `conv2d_init` from parse_lpcnet_weights.c.
pub fn conv2d_init(
    arrays: &[WeightArray],
    bias_name: Option<&str>,
    float_weights_name: Option<&str>,
    in_channels: usize,
    out_channels: usize,
    ktime: usize,
    kheight: usize,
) -> Result<Conv2dLayer, ()> {
    let mut layer = Conv2dLayer {
        in_channels,
        out_channels,
        ktime,
        kheight,
        ..Default::default()
    };

    if let Some(name) = bias_name {
        let arr = find_array_check(arrays, name, out_channels * 4).ok_or(())?;
        layer.bias = Some(bytes_to_f32_vec(&arr.data)?);
    }
    if let Some(name) = float_weights_name {
        let expected = in_channels * out_channels * ktime * kheight * 4;
        if let Some(arr) = opt_array_check(arrays, name, expected)? {
            layer.float_weights = Some(bytes_to_f32_vec(&arr.data)?);
        }
    }

    Ok(layer)
}

// ===========================================================================
// NNDSP helpers (matches nndsp.c)
// ===========================================================================





// ===========================================================================
// NNDSP — Adaptive convolution (matches nndsp.c)
// ===========================================================================


// ===========================================================================
// NNDSP — Adaptive comb filter (matches nndsp.c)
// ===========================================================================


// ===========================================================================
// NNDSP — Adaptive waveform shaping (matches nndsp.c)
// ===========================================================================


// ===========================================================================
// Tests
// ===========================================================================
