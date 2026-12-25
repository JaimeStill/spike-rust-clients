//! The pictures that are on the graphics card.

use eframe::egui::{ColorImage, Context, TextureHandle, TextureId, TextureOptions};
use native_surface::Level;
use std::sync::Arc;

/// Each picture that was painted in the last frame or this one, by its pixels, and whether this one has. It is sent to
/// the card once, and taken from it by the frame after the last that paints it.
#[derive(Default)]
pub struct Textures(Vec<(Arc<[u8]>, TextureHandle, bool)>);

impl Textures {
    /// Lets go of what the last frame didn't paint.
    pub fn start_frame(&mut self) {
        self.0
            .retain_mut(|(_, _, is_painted)| std::mem::take(is_painted));
    }

    /// The texture of a picture. It holds the pixels too, so that no other picture can have their address.
    pub fn of(&mut self, ctx: &Context, level: &Level) -> TextureId {
        let known = self.0.iter_mut();
        let mut known = known.filter(|(pixels, ..)| Arc::ptr_eq(pixels, &level.pixels));
        if let Some((_, texture, is_painted)) = known.next() {
            *is_painted = true;
            return texture.id();
        }
        let size = [level.size.0 as usize, level.size.1 as usize];
        let image = ColorImage::from_rgba_premultiplied(size, &level.pixels);
        let texture = ctx.load_texture("picture", image, TextureOptions::LINEAR);
        let id = texture.id();
        self.0.push((level.pixels.clone(), texture, true));
        id
    }
}
