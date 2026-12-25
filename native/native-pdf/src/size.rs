//! How large a page is, and how many pixels it is drawn with.

/// The most pixels of a page that is drawn: twice what a 4K screen has.
pub const KEPT: u64 = 16_000_000;
/// The most pixels of a side, as many as a graphics card takes, and fewer than the 16 bits the decoder has for one.
const SIDE: f64 = 16_384.0;
/// How many times as long as wide a page may be, or as wide as long. A till's receipt of 3 meters is 38.
const LONGEST_SHAPE: f32 = 200.0;
/// A page of A4, in points.
const A4: (f32, f32) = (595.0, 842.0);

/// How large a page is in points, 72 to an inch, turned as the file says that it is read.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Size {
    wide: f32,
    high: f32,
    is_known: bool,
}

impl Size {
    /// One that a file states. Where that is no shape for a page, it has an A4 page's, and [`is_known`](Self::is_known)
    /// says so.
    pub(crate) fn stated(wide: f32, high: f32) -> Self {
        let shape = wide / high;
        // Sides that are none, endless, or no number make a shape outside of this, or none.
        let is_known = wide > 0.0 && (1.0 / LONGEST_SHAPE..=LONGEST_SHAPE).contains(&shape);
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

    /// How many pixels it is drawn with where it is wanted `wide` pixels wide: that many, or as many fewer as its shape
    /// needs to keep within [`KEPT`].
    pub fn pixels(&self, wide: u32) -> (u32, u32) {
        let shape = f64::from(self.high) / f64::from(self.wide);
        let across = f64::from(wide.max(1))
            .min((KEPT as f64 / shape).sqrt())
            .min(SIDE)
            .min(SIDE / shape);
        let side = |it: f64| (it.floor() as u32).max(1);
        (side(across), side(across * shape))
    }
}
