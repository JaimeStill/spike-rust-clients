//! Colors as a file states them, 8-bit sRGB, and the measures between them: WCAG 2's contrast
//! ratio and the distance in OKLab.
//!
//! The arithmetic is `native/native-tokens/tools/palettes.py`'s, operation for operation, so that the golden
//! test can compare its results exactly: the same constants, the same order of additions, `powf`
//! where Python raises to a power, and rounding half to even where Python's `round` does. Every
//! color a search makes is rounded to 8 bits before it is measured, so what is measured is what a
//! file can state.

use std::fmt;

/// An sRGB color of 8 bits a channel, the only kind a set file states.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Color {
    r: u8,
    g: u8,
    b: u8,
}

/// Channels from 0 to 1, unrounded.
type Rgb = [f64; 3];

/// WCAG 2's weights of the linear red, green, and blue channels in luminance.
const WEIGHTS: [f64; 3] = [0.2126, 0.7152, 0.0722];

impl Color {
    /// Pure white.
    pub const WHITE: Self = Self::rgb(255, 255, 255);
    /// Pure black.
    pub const BLACK: Self = Self::rgb(0, 0, 0);

    /// The color of these channels.
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    /// Reads `#rrggbb`, in either case. Anything else is `None`.
    pub fn parse_hex(text: &str) -> Option<Self> {
        let digits = text.strip_prefix('#')?;
        if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let channel = |i: usize| u8::from_str_radix(&digits[i..i + 2], 16).ok();
        Some(Self::rgb(channel(0)?, channel(2)?, channel(4)?))
    }

    /// Its red, green, and blue channels.
    pub const fn channels(self) -> [u8; 3] {
        [self.r, self.g, self.b]
    }

    /// WCAG 2's relative luminance, from 0 for black to 1 for white.
    pub fn luminance(self) -> f64 {
        luminance(self.unit())
    }

    /// WCAG 2's contrast ratio between two colors, from 1 to 21; the order doesn't matter.
    pub fn contrast(self, other: Self) -> f64 {
        let (a, b) = (self.luminance(), other.luminance());
        let (high, low) = if a >= b { (a, b) } else { (b, a) };
        (high + 0.05) / (low + 0.05)
    }

    /// Its OKLab coordinates: lightness, then the a and b axes.
    pub fn oklab(self) -> [f64; 3] {
        oklab(self.unit())
    }

    /// The Euclidean distance between two colors in OKLab.
    pub fn distance(self, other: Self) -> f64 {
        let (p, q) = (self.oklab(), other.oklab());
        let d = [p[0] - q[0], p[1] - q[1], p[2] - q[2]];
        (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
    }

    fn unit(self) -> Rgb {
        [
            f64::from(self.r) / 255.0,
            f64::from(self.g) / 255.0,
            f64::from(self.b) / 255.0,
        ]
    }
}

impl fmt::Display for Color {
    /// `#rrggbb`, in lower case, as the shipped files state it.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }
}

/// The 8-bit color nearest to `c`, each channel clamped to the range first.
fn quantize(c: Rgb) -> Color {
    // Half to even, as Python's round(), which made the golden table.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "clamped to 0..=1 and scaled to 0..=255 first; NaN becomes 0"
    )]
    let byte = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round_ties_even() as u8;
    Color::rgb(byte(c[0]), byte(c[1]), byte(c[2]))
}

fn linear(v: f64) -> f64 {
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

fn encoded(v: f64) -> f64 {
    if v <= 0.003_130_8 {
        12.92 * v
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}

fn luminance(c: Rgb) -> f64 {
    WEIGHTS[0] * linear(c[0]) + WEIGHTS[1] * linear(c[1]) + WEIGHTS[2] * linear(c[2])
}

fn oklab(c: Rgb) -> [f64; 3] {
    let [r, g, b] = c.map(linear);
    let third = 1.0 / 3.0;
    let l = (0.412_221_470_8 * r + 0.536_332_536_3 * g + 0.051_445_992_9 * b).powf(third);
    let m = (0.211_903_498_2 * r + 0.680_699_545_1 * g + 0.107_396_956_6 * b).powf(third);
    let s = (0.088_302_461_9 * r + 0.281_718_837_6 * g + 0.629_978_700_5 * b).powf(third);
    [
        0.210_454_255_3 * l + 0.793_617_785_0 * m - 0.004_072_046_8 * s,
        1.977_998_495_1 * l - 2.428_592_205_0 * m + 0.450_593_709_9 * s,
        0.025_904_037_1 * l + 0.782_771_766_2 * m - 0.808_675_766_0 * s,
    ]
}

fn from_oklab(lightness: f64, a: f64, b: f64) -> Rgb {
    let l = (lightness + 0.396_337_777_4 * a + 0.215_803_757_3 * b).powf(3.0);
    let m = (lightness - 0.105_561_345_8 * a - 0.063_854_172_8 * b).powf(3.0);
    let s = (lightness - 0.089_484_177_5 * a - 1.291_485_548_0 * b).powf(3.0);
    let rgb = [
        4.076_741_662_1 * l - 3.307_711_591_3 * m + 0.230_969_929_2 * s,
        -1.268_438_004_6 * l + 2.609_757_401_1 * m - 0.341_319_396_5 * s,
        -0.004_196_086_3 * l - 0.703_418_614_7 * m + 1.707_614_701_0 * s,
    ];
    rgb.map(|v| if v >= 0.0 { encoded(v) } else { -encoded(-v) })
}

/// OKLCH: lightness, chroma, and hue in degrees from 0 to 360.
pub(crate) fn lch(c: Color) -> (f64, f64, f64) {
    let [l, a, b] = c.oklab();
    (l, a.hypot(b), b.atan2(a).to_degrees().rem_euclid(360.0))
}

/// OKLCH as an 8-bit sRGB color, its chroma reduced by bisection until it fits.
///
/// Where even no chroma leaves sRGB (a lightness past 0 or 1), the channels are clamped, where
/// the script would fail.
pub(crate) fn from_lch(lightness: f64, chroma: f64, hue: f64) -> Color {
    let at = |c: f64| {
        let h = hue.to_radians();
        from_oklab(lightness, c * h.cos(), c * h.sin())
    };
    let fits = |rgb: &Rgb| rgb.iter().all(|v| (-1e-4..=1.0 + 1e-4).contains(v));
    let full = at(chroma);
    if fits(&full) {
        return quantize(full);
    }
    let (mut low, mut high) = (0.0, chroma);
    for _ in 0..24 {
        let mid = (low + high) / 2.0;
        if fits(&at(mid)) {
            low = mid;
        } else {
            high = mid;
        }
    }
    quantize(at(low))
}

/// `t` of the way from `x` to `y`, in OKLab, as 8 bits.
pub(crate) fn mix(x: Color, y: Color, t: f64) -> Color {
    let (p, q) = (x.oklab(), y.oklab());
    quantize(from_oklab(
        p[0] + (q[0] - p[0]) * t,
        p[1] + (q[1] - p[1]) * t,
        p[2] + (q[2] - p[2]) * t,
    ))
}

/// `color`, its lightness moved in steps of 0.002 toward `away` (+1 lighter, −1 darker) until it
/// holds `ratio` on every one of `against`; unchanged if it already does, and white or black if
/// no step does.
pub(crate) fn reach(color: Color, against: &[Color], ratio: f64, away: i32) -> Color {
    let holds = |c: Color| against.iter().all(|s| c.contrast(*s) >= ratio);
    if holds(color) {
        return color;
    }
    let (l, c, h) = lch(color);
    for i in 1..500 {
        let candidate = from_lch((l + f64::from(away * i) * 0.002).clamp(0.0, 1.0), c, h);
        if holds(candidate) {
            return candidate;
        }
    }
    if away > 0 { Color::WHITE } else { Color::BLACK }
}
