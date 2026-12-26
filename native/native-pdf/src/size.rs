//! How large a page is, and how many pixels it is drawn with.

use std::ops::RangeInclusive;

/// The most pixels of a page that is drawn: twice what a 4K screen has.
pub const KEPT: u64 = 16_000_000;
/// The most pixels of a side, as many as a graphics card takes, and fewer than the 16 bits the decoder has for one.
const SIDE: f64 = 16_384.0;
/// How many times as long as wide a page may be, or as wide as long. A till's receipt of 3 meters is 38.
const LONGEST_SHAPE: f32 = 200.0;
/// How long a side may be, in points: from a third of a millimeter to 350 meters. The format's own first limit is five
/// meters.
const SIDES: RangeInclusive<f32> = 1.0..=1_000_000.0;
/// A page of A4, in points.
const A4: (f32, f32) = (595.0, 842.0);

/// How many pixels of a display, where that has no scale, a point is.
const PIXELS: f64 = 96.0 / 72.0;
/// How many times as large as on paper a page shows at the most, where nobody chose a size: as in `pdf.js`, which browsers show
/// PDFs with.
const LARGEST: f64 = 1.25;
/// How many times as large as that a person can have it at the most, where it is still sharp.
pub const MOST: f32 = 4.0;

/// What a view has for a page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Room {
    /// How many of the display's own pixels it is wide.
    pub wide: u32,
    /// How many of those make one where the display has no scale.
    pub scale: f32,
    /// How many times as large as where nobody chose a size a person has it, from 1 to [`MOST`]. More is that.
    pub size: f32,
}

impl Default for Room {
    fn default() -> Self {
        Self {
            wide: 0,
            scale: 1.0,
            size: 1.0,
        }
    }
}

/// How large a page is in points, 72 to an inch, turned as the file says that it is read.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Size {
    wide: f32,
    high: f32,
    is_known: bool,
}

impl Size {
    /// One that a page can have. `None` where no paper has that shape.
    pub fn new(wide: f32, high: f32) -> Option<Self> {
        Some(Self::stated(wide, high)).filter(Self::is_known)
    }

    /// One that a file states. Where that is no shape for a page, it has an A4 page's, and [`is_known`](Self::is_known)
    /// says so.
    pub(crate) fn stated(wide: f32, high: f32) -> Self {
        // A side that is none, endless, or no number is outside of these.
        let is_known = SIDES.contains(&wide)
            && SIDES.contains(&high)
            && (1.0 / LONGEST_SHAPE..=LONGEST_SHAPE).contains(&(wide / high));
        let (wide, high) = if is_known { (wide, high) } else { A4 };
        Self {
            wide,
            high,
            is_known,
        }
    }

    /// How wide it is.
    pub fn wide(&self) -> f32 {
        self.wide
    }

    /// How high it is.
    pub fn high(&self) -> f32 {
        self.high
    }

    /// Whether the file states a size that a page can have. One that hasn't isn't drawn.
    pub fn is_known(&self) -> bool {
        self.is_known
    }

    /// How many pixels high it is where it is this many wide, which is how high it has to show, too, to stand as it was drawn.
    pub fn high_at(&self, wide: u32) -> u32 {
        let high = f64::from(wide) * self.shape();
        (high.round() as u32).max(1)
    }

    /// How many pixels wide and high it shows in this room. Whoever lays it out and whoever draws it take it from here, so that
    /// what is drawn has its place to the pixel.
    pub fn shown_in(&self, room: Room) -> (u32, u32) {
        let wide = self.wide_in(room);
        (wide, self.high_at(wide))
    }

    /// How many pixels wide it shows in this room: as wide as that, and no larger than 125 % of what it is on paper; and so many
    /// times that where a person chose a size, but no wider than it can be drawn, so that it is sharp.
    fn wide_in(&self, room: Room) -> u32 {
        let most = f64::from(self.wide) * PIXELS * LARGEST * f64::from(room.scale);
        let fit = room.wide.min(most.round() as u32).max(1);
        if room.size <= 1.0 {
            return fit;
        }
        let wanted = f64::from(fit) * f64::from(room.size.min(MOST));
        self.pixels(wanted.round() as u32).0.max(fit)
    }

    /// How high it is for its width.
    fn shape(&self) -> f64 {
        f64::from(self.high) / f64::from(self.wide)
    }

    /// How many pixels it is drawn with where it is wanted `wide` pixels wide: that many, or as many fewer as its shape
    /// needs to keep within [`KEPT`].
    pub(crate) fn pixels(&self, wide: u32) -> (u32, u32) {
        let shape = self.shape();
        let across = f64::from(wide.max(1))
            .min((KEPT as f64 / shape).sqrt())
            .min(SIDE)
            .min(SIDE / shape);
        let across = (across.floor() as u32).max(1);
        // One that is as large as it may be is no higher than that by its rounding.
        let most = (KEPT / u64::from(across)).min(SIDE as u64);
        (across, self.high_at(across).min(most as u32))
    }
}

/// A page to draw.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ask {
    pub(crate) index: usize,
    pub(crate) pixels: (u32, u32),
}

impl Ask {
    /// The page of this number, counted from 0, whose size is this, where it is wanted `wide` pixels wide: that many, or
    /// as many fewer as its shape needs to keep within [`KEPT`].
    pub fn new(index: usize, size: &Size, wide: u32) -> Self {
        let pixels = size.pixels(wide);
        Self { index, pixels }
    }

    /// The page as it [shows in this room](Size::shown_in).
    pub(crate) fn shown_in(index: usize, size: &Size, room: Room) -> Self {
        Self::new(index, size, size.shown_in(room).0)
    }

    /// Its number, counted from 0.
    pub fn index(self) -> usize {
        self.index
    }

    /// How many pixels wide and high it is drawn, exactly.
    pub fn pixels(self) -> (u32, u32) {
        self.pixels
    }

    /// How many bytes its pixels take.
    pub(crate) fn bytes(self) -> u64 {
        4 * u64::from(self.pixels.0) * u64::from(self.pixels.1)
    }
}
