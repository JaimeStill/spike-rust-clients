//! A picture, as a backend is given it to paint.

use std::fmt;
use std::sync::Arc;

use crate::Film;

/// A picture that was decoded elsewhere: at one or more sizes, or as a video has it. A copy of it is the same picture, and
/// costs next to nothing.
#[derive(Clone, PartialEq)]
pub struct Picture(Kind);

#[derive(Clone, PartialEq)]
enum Kind {
    Still {
        size: (u32, u32),
        levels: Arc<[Level]>,
    },
    Film(Film),
}

/// A picture at one size.
#[derive(Clone, PartialEq, Eq)]
pub struct Level {
    /// How many pixels it is wide and high.
    pub size: (u32, u32),
    /// Its pixels, each row from the left and the top one first: red, green, blue, each multiplied by how opaque the
    /// pixel is, and that.
    pub pixels: Arc<[u8]>,
}

impl fmt::Debug for Level {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Level({} x {})", self.size.0, self.size.1)
    }
}

impl fmt::Debug for Picture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (wide, high) = self.size();
        write!(f, "Picture({wide} x {high})")
    }
}

impl Picture {
    /// A picture of a size, from what there is of it, the largest first. `None` where that is nothing, or where one has
    /// more or fewer pixels than its size says.
    pub fn new(size: (u32, u32), levels: impl IntoIterator<Item = Level>) -> Option<Self> {
        let levels: Arc<[Level]> = levels.into_iter().collect();
        let is_whole = |it: &Level| {
            let pixels = u64::from(it.size.0) * u64::from(it.size.1);
            pixels > 0 && pixels.checked_mul(4) == u64::try_from(it.pixels.len()).ok()
        };
        let is_whole = !levels.is_empty() && levels.iter().all(is_whole);
        is_whole.then_some(Self(Kind::Still { size, levels }))
    }

    /// One picture of a video. `None` where it has more or fewer bytes than its size says.
    pub fn of_film(film: Film) -> Option<Self> {
        film.is_whole().then_some(Self(Kind::Film(film)))
    }

    /// How many pixels it is wide and high of itself, turned as it is shown.
    pub fn size(&self) -> (u32, u32) {
        match &self.0 {
            Kind::Still { size, .. } => *size,
            Kind::Film(film) => film.shown(),
        }
    }

    /// It as a video has it, where it is one's.
    pub fn film(&self) -> Option<&Film> {
        match &self.0 {
            Kind::Film(film) => Some(film),
            Kind::Still { .. } => None,
        }
    }

    /// The one to paint this many pixels wide: the smallest that is no smaller, so that none of its pixels is passed
    /// over, among those with no side longer than `most`, which is as large as a graphics card takes one. Where all are
    /// longer it is the smallest, which whoever paints it has to make smaller. `None` for a video's, which has none.
    pub fn level(&self, wide: f32, most: usize) -> Option<&Level> {
        let Kind::Still { levels, .. } = &self.0 else {
            return None;
        };
        let is_taken = |it: &&Level| {
            let (across, down) = it.size;
            usize::try_from(across.max(down)).is_ok_and(|side| side <= most)
        };
        let mut taken = levels.iter().filter(is_taken);
        let Some(first) = taken.next() else {
            return levels.last();
        };
        let small = taken.take_while(|it| it.size.0 as f32 >= wide);
        Some(small.last().unwrap_or(first))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn level(wide: u32, high: u32) -> Level {
        Level {
            size: (wide, high),
            pixels: vec![0; (wide * high * 4) as usize].into(),
        }
    }

    #[test]
    fn the_smallest_level_that_fills_the_place_is_the_one_painted() {
        let levels = [level(800, 10), level(400, 5), level(200, 2)];
        let picture = Picture::new((900, 11), levels).unwrap_or_else(|| panic!("none"));
        for (wide, most, painted) in [
            (2000.0, 4096, 800),
            (401.0, 4096, 800),
            (400.0, 4096, 400),
            (30.0, 4096, 200),
            (2000.0, 500, 400),
        ] {
            let level = picture.level(wide, most).map(|it| it.size.0);
            assert_eq!(level, Some(painted), "{wide} {most}");
        }
        let least = picture.level(30.0, 100).map(|it| it.size.0);
        assert_eq!(least, Some(200), "none fits, and it shows all the same");
    }

    #[test]
    fn one_without_all_its_pixels_is_none() {
        let short = Level {
            size: (2, 2),
            pixels: vec![0; 15].into(),
        };
        assert_eq!(Picture::new((2, 2), [short]), None);
        assert_eq!(Picture::new((2, 2), []), None);
        let nothing = Level {
            size: (0, 2),
            pixels: [].into(),
        };
        assert_eq!(Picture::new((0, 2), [nothing]), None);
    }
}
