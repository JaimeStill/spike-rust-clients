//! A picture as a video has it: brightness and two colors apart, and how both are to be read.

use std::fmt;
use std::sync::Arc;

use crate::Level;

/// One picture of a video. A copy of it is the same picture, and costs next to nothing.
#[derive(Clone)]
pub struct Film {
    /// How many pixels it is wide and high, before it is turned.
    pub size: (u32, u32),
    /// How it is turned.
    pub turn: Turn,
    /// How its colors are read.
    pub colors: Colors,
    /// Its three planes, one after the other: the brightness of each pixel, then how blue and how red, each of these at
    /// half the size either way, rounded up. Each has its rows from the top, with nothing between them (I420).
    pub pixels: Arc<dyn AsRef<[u8]> + Send + Sync>,
}

/// How a picture is turned before it is shown: left and right change places first, and then it is turned.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Turn {
    /// Quarters of a turn, clockwise.
    pub quarters: u8,
    /// Whether left and right change places.
    pub is_mirrored: bool,
}

/// How brightness and two colors make red, green and blue.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Colors {
    /// How much of the brightness is red. BT.709 has 0.2126, BT.601 0.299.
    pub red: f32,
    /// How much of it is blue. BT.709 has 0.0722, BT.601 0.114. Green is the rest.
    pub blue: f32,
    /// Whether they use all of 0 to 255. Else they use 16 to 235, and to 240 for the two colors.
    pub is_full: bool,
}

impl PartialEq for Film {
    /// Whether they are the same picture, and not whether they look alike.
    fn eq(&self, other: &Self) -> bool {
        std::ptr::addr_eq(Arc::as_ptr(&self.pixels), Arc::as_ptr(&other.pixels))
            && (self.size, self.turn, self.colors) == (other.size, other.turn, other.colors)
    }
}

impl fmt::Debug for Film {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Film({} x {})", self.size.0, self.size.1)
    }
}

impl Turn {
    /// The place in the picture as it was sent, of a place in it as it is shown. Both go from 0 to 1, right and down.
    pub fn sent(self, (mut x, mut y): (f32, f32)) -> (f32, f32) {
        for _ in 0..self.quarters % 4 {
            (x, y) = (y, 1.0 - x);
        }
        (if self.is_mirrored { 1.0 - x } else { x }, y)
    }
}

impl Colors {
    /// What red, green and blue are made by, a row for each: how much of the brightness, of the blue and of the red goes into
    /// it, and what is added. All of them from 0 to 1, where 1 is the byte 255.
    pub fn rows(self) -> [[f32; 4]; 3] {
        let (dark, light, wide) = if self.is_full {
            (0.0, 255.0, 255.0)
        } else {
            (16.0, 219.0, 224.0)
        };
        let green = 1.0 - self.red - self.blue;
        let (of_red, of_blue) = (2.0 * (1.0 - self.red), 2.0 * (1.0 - self.blue));
        let row = |blue: f32, red: f32| {
            let (light, blue, red) = (255.0 / light, blue * 255.0 / wide, red * 255.0 / wide);
            [
                light,
                blue,
                red,
                -(light * dark + (blue + red) * 128.0) / 255.0,
            ]
        };
        [
            row(0.0, of_red),
            row(-of_blue * self.blue / green, -of_red * self.red / green),
            row(of_blue, 0.0),
        ]
    }
}

impl Film {
    /// How many pixels each plane of color is wide and high.
    pub fn half(&self) -> (u32, u32) {
        (self.size.0.div_ceil(2), self.size.1.div_ceil(2))
    }

    /// How many pixels it is wide and high as it is shown. The place that it is painted in says the shape of a pixel.
    pub fn shown(&self) -> (u32, u32) {
        let (wide, high) = self.size;
        if self.turn.quarters % 2 == 1 {
            (high, wide)
        } else {
            (wide, high)
        }
    }

    /// Its brightness, how blue and how red it is.
    pub fn planes(&self) -> [&[u8]; 3] {
        let all = (*self.pixels).as_ref();
        let whole = self.size.0 as usize * self.size.1 as usize;
        let (light, colors) = all.split_at(whole.min(all.len()));
        let (blue, red) = colors.split_at(colors.len() / 2);
        [light, blue, red]
    }

    /// Whether it has a pixel, and as many bytes as its size says.
    pub(crate) fn is_whole(&self) -> bool {
        let pixels = |(wide, high): (u32, u32)| u64::from(wide) * u64::from(high);
        let bytes = pixels(self.half()).checked_mul(2);
        let bytes = bytes.and_then(|it| it.checked_add(pixels(self.size)));
        let has = u64::try_from((*self.pixels).as_ref().len()).ok();
        pixels(self.size) > 0 && bytes == has
    }

    /// It in red, green and blue, turned, and no larger than `within` either way: for a backend whose painter can't do all this
    /// by itself. A pixel has the color of the one that lies in its middle, where a graphics card also takes some of the next.
    ///
    /// It is as much work as it makes pixels, and not as the video has: so give the size of the place, in the screen's pixels.
    pub fn level(&self, within: (u32, u32)) -> Level {
        let shown = self.shown();
        let size = (shown.0.min(within.0).max(1), shown.1.min(within.1).max(1));
        let [light, blue, red] = self.planes();
        // A turn has each column take from one column of the video, or from one row; and each row from the other. So a
        // pixel's place in a plane is what its column adds and what its row adds.
        let is_turned = self.turn.quarters % 2 == 1;
        let columns: Vec<_> = (0..size.0)
            .map(|x| {
                let (across, down) = self.turn.sent((middle(x, size.0), 0.5));
                if is_turned {
                    self.row(down)
                } else {
                    self.column(across)
                }
            })
            .collect();
        let made = Made::by(self.colors);
        let mut pixels = Vec::with_capacity(4 * size.0 as usize * size.1 as usize);
        for y in 0..size.1 {
            let (across, down) = self.turn.sent((0.5, middle(y, size.1)));
            let row = if is_turned {
                self.column(across)
            } else {
                self.row(down)
            };
            for column in &columns {
                let of = |plane: &[u8], at: usize| plane.get(at).copied().unwrap_or_default();
                let half = column.1 + row.1;
                let sent = [of(light, column.0 + row.0), of(blue, half), of(red, half)];
                pixels.extend(made.of(sent));
            }
        }
        Level {
            size,
            pixels: pixels.into(),
        }
    }

    /// Where the column at this place begins, from 0 to 1: in the brightness, and in a plane of color.
    fn column(&self, at: f32) -> (usize, usize) {
        let at = whole(at, self.size.0);
        (at, at / 2)
    }

    /// The same of a row.
    fn row(&self, at: f32) -> (usize, usize) {
        let at = whole(at, self.size.1);
        let (wide, half) = (self.size.0 as usize, self.half().0 as usize);
        (at * wide, at / 2 * half)
    }
}

/// The middle of one of so many pixels, from 0 to 1.
fn middle(at: u32, of: u32) -> f32 {
    (at as f32 + 0.5) / of as f32
}

/// The pixel of so many in which a place from 0 to 1 lies.
fn whole(at: f32, of: u32) -> usize {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "from 0 to the size, which is held to it"
    )]
    let whole = (at * of as f32) as u32;
    whole.min(of.saturating_sub(1)) as usize
}

/// What each byte of each plane adds to red, green and blue, in 65,536ths of a byte.
struct Made([[[i32; 3]; 256]; 3]);

/// One, in what [`Made`] counts in.
const ONE: i32 = 1 << 16;

impl Made {
    fn by(colors: Colors) -> Self {
        let rows = colors.rows();
        let mut adds = [[[0; 3]; 256]; 3];
        for (plane, bytes) in adds.iter_mut().enumerate() {
            for (byte, to) in bytes.iter_mut().enumerate() {
                *to = rows.map(|row| {
                    // What is added to every pixel goes with the brightness, and so does the half by which it is rounded.
                    let all = if plane == 0 {
                        row[3] * 255.0 + 0.5
                    } else {
                        0.0
                    };
                    #[expect(
                        clippy::cast_possible_truncation,
                        reason = "some hundreds, times 65,536"
                    )]
                    let add = ((row[plane] * byte as f32 + all) * ONE as f32).round() as i32;
                    add
                });
            }
        }
        Self(adds)
    }

    /// The pixel that these three bytes make.
    fn of(&self, [light, blue, red]: [u8; 3]) -> [u8; 4] {
        let Self([lights, blues, reds]) = self;
        let adds = [
            lights[usize::from(light)],
            blues[usize::from(blue)],
            reds[usize::from(red)],
        ];
        let [red, green, blue] = [0, 1, 2].map(|at| {
            let sum = (adds[0][at] + adds[1][at] + adds[2][at]) / ONE;
            u8::try_from(sum.max(0)).unwrap_or(u8::MAX)
        });
        [red, green, blue, 255]
    }
}
