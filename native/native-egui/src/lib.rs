//! egui beneath the toolkit: its window, text, painting, and text fields.
//!
//! egui's own widgets aren't used, but for the field. What a key means, where the focus is, and what an
//! accessibility tool reads are the toolkit's, so this takes them from egui before it acts on them.

#[cfg(all(
    unix,
    not(any(target_os = "macos", target_os = "ios", target_os = "android"))
))]
mod activation;
mod bridge;
#[cfg(all(
    unix,
    not(any(target_os = "macos", target_os = "ios", target_os = "android"))
))]
mod drops;
#[cfg(not(all(
    unix,
    not(any(target_os = "macos", target_os = "ios", target_os = "android"))
)))]
mod drops {
    //! winit tells of files dropped on the window here, and nothing else has to.
    pub enum Drops {}
    pub fn hear(_: &eframe::egui::Context, _: crate::window::Handles) -> Option<Drops> {
        None
    }
}
mod files;
mod fonts;
mod frame;
mod letters;
mod lines;
mod path;
mod pick;
mod pictures;
#[cfg(all(
    unix,
    not(any(target_os = "macos", target_os = "ios", target_os = "android"))
))]
mod portal;
mod program;
mod shaped;
#[cfg(feature = "testing")]
pub mod testing;
mod window;

pub use program::Program;
pub use window::{Options, Waker, note_meta, note_request, open};
