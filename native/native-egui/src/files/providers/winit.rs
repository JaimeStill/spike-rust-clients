//! Files dropped on X11, Windows and macOS, as winit tells them: by path, with no place.

use crate::files::{By, Door, look};
use crate::window::Handles;
use eframe::egui::{Context, RawInput};
use native_toolkit::{FileList, Files};

/// Nothing has to be heard beside winit where it tells of every drop.
#[cfg_attr(
    target_os = "linux",
    expect(dead_code, reason = "Wayland's stands in its place")
)]
pub enum Drops {}

/// Hears of nothing: see [`Drops`].
#[cfg_attr(
    target_os = "linux",
    expect(dead_code, reason = "Wayland's stands in its place")
)]
pub fn hear(_: &Context, _: Handles) -> Option<Drops> {
    None
}

impl Door {
    /// Takes what winit says of files, by egui's input.
    pub fn hear(&mut self, ctx: &Context, input: &mut RawInput) {
        let dropped = std::mem::take(&mut input.dropped_files);
        let is_over = !input.hovered_files.is_empty();
        let was_over = std::mem::replace(&mut self.is_over, is_over);
        if !dropped.is_empty() {
            let list = FileList::new(dropped.iter().map(|it| Ok(it.path().to_owned())));
            if let Err(why) = look(ctx, list, None, By::Drop) {
                self.take(why, By::Drop);
            }
        } else if is_over && !was_over {
            self.take(Files::Over(None), By::Drop);
        } else if was_over && !is_over {
            self.take(Files::Left, By::Drop);
        }
    }
}
