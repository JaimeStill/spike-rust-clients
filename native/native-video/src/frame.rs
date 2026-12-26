//! [`Frame`]: one picture of a video as it was decoded, and what is needed to show it as it was meant.

use std::sync::Arc;
use std::time::Duration;

/// One picture. Its pixels are I420: the brightness of each, then two colours at half the size either way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    /// Its place in the video.
    pub at: Duration,
    /// How long it is shown, where the file says so.
    pub lasts: Duration,
    /// Its pixels across and down, before it is turned.
    pub size: (u32, u32),
    /// The shape of one pixel, across to down. Square is `(1, 1)`.
    pub pixel: (u32, u32),
    /// How it is to be turned.
    pub turn: Turn,
    /// How its colours are to be read.
    pub colours: Colours,
    /// The three planes, one after the other, no row longer than its pixels. [`planes`](Self::planes) tells them apart.
    /// Once nobody holds them, a later picture is read into the same memory.
    pub pixels: Arc<Vec<u8>>,
}

/// Its planes, for whoever paints them without a copy.
impl AsRef<[u8]> for Frame {
    fn as_ref(&self) -> &[u8] {
        &self.pixels
    }
}

/// How a picture is turned before it is shown: mirrored first, left to right, and then turned.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Turn {
    /// Quarters of a turn, clockwise: 0 to 3.
    pub quarters: u8,
    /// Whether left and right change places first.
    pub is_mirrored: bool,
}

/// How brightness and the two colours make red, green and blue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Colours {
    /// By which weights.
    pub matrix: Matrix,
    /// Whether they use all of 0 to 255. Most use 16 to 235, and to 240 for the two colours.
    pub is_full: bool,
    /// Whether it was made for a screen of high brightness (PQ or HLG). It is shown without that, too flat or too dark, and
    /// the screen says so.
    pub is_hdr: bool,
}

/// The weights by which brightness is made of red, green and blue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Matrix {
    /// ITU-R BT.601, of old and small pictures.
    Bt601,
    /// ITU-R BT.709, of most.
    Bt709,
    /// ITU-R BT.2020, of those with more colours.
    Bt2020,
}

impl Matrix {
    /// How much of brightness is red, and how much is blue. Green is the rest.
    pub fn weights(self) -> (f32, f32) {
        match self {
            Self::Bt601 => (0.299, 0.114),
            Self::Bt709 => (0.2126, 0.0722),
            Self::Bt2020 => (0.2627, 0.0593),
        }
    }
}

impl Colours {
    /// What a picture has that names none, as other players take it: by its height.
    pub fn unnamed(height: u32) -> Self {
        Self {
            matrix: if height > 576 {
                Matrix::Bt709
            } else {
                Matrix::Bt601
            },
            is_full: false,
            is_hdr: false,
        }
    }
}

impl Frame {
    /// The bytes that pixels of this size take, for one that may be: neither empty nor above [`LARGEST`](crate::LARGEST).
    pub fn bytes(size: (u32, u32)) -> Option<usize> {
        let (wide, high) = size;
        let pixels = u64::from(wide) * u64::from(high);
        if pixels == 0 || pixels > crate::LARGEST || wide.max(high) > crate::WIDEST {
            return None;
        }
        let (across, down) = half(size);
        usize::try_from(pixels + 2 * u64::from(across) * u64::from(down)).ok()
    }

    /// The brightness, and the two colours, blue's first. The first has rows of [`size`](Self::size), the others of
    /// [`half`].
    pub fn planes(&self) -> [&[u8]; 3] {
        let whole = self.size.0 as usize * self.size.1 as usize;
        let (light, colours) = self.pixels.split_at(whole.min(self.pixels.len()));
        let (blue, red) = colours.split_at(colours.len() / 2);
        [light, blue, red]
    }

    /// Its size as it is shown, turned and with square pixels: no side is less than its pixels are.
    pub fn shown(&self) -> (u32, u32) {
        let ((wide, high), (across, down)) = (self.size, self.pixel);
        let more = |side: u32, by: u32, to: u32| {
            (u64::from(side) * u64::from(by) / u64::from(to.max(1))).min(1 << 31) as u32
        };
        let (wide, high) = if across >= down {
            (more(wide, across, down), high)
        } else {
            (wide, more(high, down, across))
        };
        if self.turn.quarters % 2 == 1 {
            (high, wide)
        } else {
            (wide, high)
        }
    }
}

/// The size of each of the two planes of colour.
pub fn half(size: (u32, u32)) -> (u32, u32) {
    (size.0.div_ceil(2), size.1.div_ceil(2))
}
