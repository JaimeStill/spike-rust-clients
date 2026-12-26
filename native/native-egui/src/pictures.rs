//! The pictures that are on the graphics card.

use eframe::egui::{ColorImage, Context, TextureHandle, TextureId, TextureOptions};
use native_surface::{Film, Level};
use std::borrow::Cow;
use std::sync::Arc;

/// Each picture that was painted in the last frame or this one, by its pixels, and whether this one has. It is sent to
/// the card once, and taken from it by the frame after the last that paints it.
#[derive(Default)]
pub struct Textures {
    stills: Vec<(Arc<[u8]>, TextureHandle, bool)>,
    /// Those of videos, where the card doesn't paint them by itself ([`Films`](crate::films::Films)).
    /// The second is how large the place of each was.
    films: Vec<(Film, (u32, u32), TextureHandle, bool)>,
}

impl Textures {
    /// Lets go of what the last frame didn't paint.
    pub fn start_frame(&mut self) {
        self.stills.retain_mut(|(.., it)| std::mem::take(it));
        self.films.retain_mut(|(.., it)| std::mem::take(it));
    }

    /// The texture of a picture. It holds the pixels too, so that no other picture can have their address.
    /// One with a side longer than `most`, which the card doesn't take, is sent smaller.
    pub fn of(&mut self, ctx: &Context, level: &Level, most: usize) -> TextureId {
        let known = self.stills.iter_mut();
        let mut known = known.filter(|(pixels, ..)| Arc::ptr_eq(pixels, &level.pixels));
        if let Some((_, texture, is_painted)) = known.next() {
            *is_painted = true;
            return texture.id();
        }
        let (size, pixels) = within(level, most);
        let image = ColorImage::from_rgba_premultiplied(size, &pixels);
        let texture = ctx.load_texture("picture", image, TextureOptions::LINEAR);
        let id = texture.id();
        self.stills.push((level.pixels.clone(), texture, true));
        id
    }

    /// The texture of a video's picture, in a place of so many pixels. It takes the place of the one before it.
    pub fn of_film(&mut self, ctx: &Context, film: &Film, place: (u32, u32)) -> TextureId {
        let mut known = self.films.iter_mut();
        if let Some(known) = known.find(|it| it.0 == *film && it.1 == place) {
            known.3 = true;
            return known.2.id();
        }
        let level = film.level(place);
        let size = [level.size.0 as usize, level.size.1 as usize];
        let image = ColorImage::from_rgba_premultiplied(size, &level.pixels);
        let free = self.films.iter_mut().find(|(.., is_painted)| !is_painted);
        if let Some((own, large, texture, is_painted)) = free {
            texture.set(image, TextureOptions::LINEAR);
            (*own, *large, *is_painted) = (film.clone(), place, true);
            return texture.id();
        }
        let texture = ctx.load_texture("film", image, TextureOptions::LINEAR);
        let id = texture.id();
        self.films.push((film.clone(), place, texture, true));
        id
    }
}

/// The size and the pixels of a picture with no side longer than `most`: its own, or one pixel of each so many across and
/// down. That is coarse, for what few meet: a page many times as long as wide, on a card that takes only small ones.
fn within(level: &Level, most: usize) -> ([usize; 2], Cow<'_, [u8]>) {
    let (wide, high) = (level.size.0 as usize, level.size.1 as usize);
    let each = wide.max(high).div_ceil(most.max(1));
    if each <= 1 {
        return ([wide, high], Cow::Borrowed(&level.pixels));
    }
    let rows = level.pixels.chunks_exact(4 * wide).step_by(each);
    let pixels = rows.flat_map(|row| row.as_chunks::<4>().0.iter().step_by(each).flatten());
    let size = [wide.div_ceil(each), high.div_ceil(each)];
    (size, pixels.copied().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_that_the_card_doesnt_take_is_sent_smaller() {
        let pixels: Vec<u8> = (0..5 * 3).flat_map(|it| [it; 4]).collect();
        let level = Level {
            size: (5, 3),
            pixels: pixels.into(),
        };
        let (size, pixels) = within(&level, 5);
        assert_eq!((size, pixels.len()), ([5, 3], 60));
        let (size, pixels) = within(&level, 3);
        assert_eq!(size, [3, 2]);
        let first: Vec<u8> = pixels.chunks(4).map(|it| it[0]).collect();
        assert_eq!(first, [0, 2, 4, 10, 12, 14]);
        assert_eq!(within(&level, 1).0, [1, 1]);
    }
}
