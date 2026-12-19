//! Drawing: turns a recorded scene into pixels, in a window or in memory.
//!
//! A scene is [`imaging::record::Scene`], passed through as it is, because the widget tree records
//! into it. The GPU and the renderer stay inside this crate.

mod backend;
mod canvas;
mod gpu;

pub use canvas::Canvas;
pub use imaging::RgbaImage;
pub use imaging::record::Scene;

use backend::Backend;
use gpu::Gpu;
use std::fmt;
use std::sync::{Mutex, PoisonError};

/// Why nothing could be drawn.
#[derive(Debug)]
pub enum DrawError {
    /// The system has no graphics adapter that can draw here.
    NoAdapter(String),
    /// The window's surface was refused, or was lost.
    Surface(String),
    /// The renderer refused the scene.
    Render(String),
}

impl fmt::Display for DrawError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoAdapter(why) => write!(f, "no graphics adapter can draw: {why}"),
            Self::Surface(why) => write!(f, "the window can't be drawn on: {why}"),
            Self::Render(why) => write!(f, "the picture couldn't be drawn: {why}"),
        }
    }
}

impl std::error::Error for DrawError {}

/// Windows' software adapter crashes the process when several devices draw at once, so drawing in memory
/// takes turns: <https://github.com/gfx-rs/wgpu/issues/11159>.
static TURN: Mutex<()> = Mutex::new(());

/// Draws a scene in memory, for tests and captures without a window. Calls from several threads take
/// turns.
///
/// # Errors
///
/// When no adapter exists, or the renderer refuses the scene.
pub fn render(scene: &Scene, width: u32, height: u32) -> Result<RgbaImage, DrawError> {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let gpu = Gpu::without_window()?;
    Backend::new(&gpu)?.render_image(scene, width, height)
}
