//! Places and colors, in logical units from the window's top left corner.

use native_interface::aria::Bounds;

/// A place.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    /// From the left.
    pub x: f32,
    /// From the top.
    pub y: f32,
}

impl Point {
    /// The top left corner.
    pub const ZERO: Self = Self::new(0.0, 0.0);

    /// A place.
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    /// The place this far from here.
    pub fn moved(self, x: f32, y: f32) -> Self {
        Self::new(self.x + x, self.y + y)
    }
}

/// A box.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    /// Its left edge.
    pub left: f32,
    /// Its top edge.
    pub top: f32,
    /// Its right edge.
    pub right: f32,
    /// Its bottom edge.
    pub bottom: f32,
}

impl Rect {
    /// The box between four edges.
    pub const fn new(left: f32, top: f32, right: f32, bottom: f32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    /// The box of a size at its top left corner.
    pub fn sized(at: Point, width: f32, height: f32) -> Self {
        Self::new(at.x, at.y, at.x + width, at.y + height)
    }

    /// How wide it is.
    pub fn width(&self) -> f32 {
        self.right - self.left
    }

    /// How high it is.
    pub fn height(&self) -> f32 {
        self.bottom - self.top
    }

    /// Its top left corner.
    pub fn corner(&self) -> Point {
        Point::new(self.left, self.top)
    }

    /// Its middle.
    pub fn center(&self) -> Point {
        Point::new(
            f32::midpoint(self.left, self.right),
            f32::midpoint(self.top, self.bottom),
        )
    }

    /// Whether a place is in it, or on its edge.
    pub fn contains(&self, at: Point) -> bool {
        (self.left..=self.right).contains(&at.x) && (self.top..=self.bottom).contains(&at.y)
    }

    /// What lies in both. It has a negative size where nothing does.
    pub fn cut(&self, other: &Self) -> Self {
        Self::new(
            self.left.max(other.left),
            self.top.max(other.top),
            self.right.min(other.right),
            self.bottom.min(other.bottom),
        )
    }

    /// The smallest box around both.
    pub fn join(self, other: Self) -> Self {
        Self::new(
            self.left.min(other.left),
            self.top.min(other.top),
            self.right.max(other.right),
            self.bottom.max(other.bottom),
        )
    }

    /// The same box somewhere else.
    pub fn moved(&self, x: f32, y: f32) -> Self {
        Self::new(self.left + x, self.top + y, self.right + x, self.bottom + y)
    }

    /// The box with each side moved in, or out where less than 0.
    pub fn inset(&self, x: f32, y: f32) -> Self {
        Self::new(self.left + x, self.top + y, self.right - x, self.bottom - y)
    }
}

/// A color: red, green, blue, and how much it covers, from 0 to 255. The first three are as they would be if it
/// covered everything.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
///
/// Its parts are read through [`Color::parts`] and it is made only by [`Color::new`] or
/// [`Color::rgba`], so that a search for those finds every color a crate names.
pub struct Color(pub(crate) u8, pub(crate) u8, pub(crate) u8, pub(crate) u8);

impl Color {
    /// One that covers all that is behind it.
    pub const fn new(red: u8, green: u8, blue: u8) -> Self {
        Self(red, green, blue, 255)
    }

    /// One that covers `alpha` of 255 of what is behind it.
    pub const fn rgba(red: u8, green: u8, blue: u8, alpha: u8) -> Self {
        Self(red, green, blue, alpha)
    }

    /// The same, of which only this share covers.
    #[must_use]
    pub fn faded(self, share: f32) -> Self {
        let alpha = f32::from(self.3) * share.clamp(0.0, 1.0);
        Self(self.0, self.1, self.2, alpha.round() as u8)
    }

    /// Red, green, blue, and how much it covers.
    pub const fn parts(self) -> [u8; 4] {
        [self.0, self.1, self.2, self.3]
    }
}

impl From<Rect> for Bounds {
    fn from(rect: Rect) -> Self {
        Self {
            left: f64::from(rect.left),
            top: f64::from(rect.top),
            right: f64::from(rect.right),
            bottom: f64::from(rect.bottom),
        }
    }
}
