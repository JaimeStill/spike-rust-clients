//! The window, as the program acts on it.

use accesskit::TreeUpdate;
use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, WindowHandle,
};
use std::sync::Arc;
use std::time::Instant;
use winit::dpi::{LogicalPosition, LogicalSize};

/// A window's handle for the GPU, which keeps the window alive.
#[derive(Clone, Debug)]
pub struct Surface(Arc<winit::window::Window>);

impl HasWindowHandle for Surface {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        self.0.window_handle()
    }
}

impl HasDisplayHandle for Surface {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        self.0.display_handle()
    }
}

/// The pointer's shape.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Cursor {
    /// An arrow.
    #[default]
    Arrow,
    /// A bar, over text that can be selected.
    Text,
    /// A hand, over what can be pressed.
    Hand,
}

/// The program's window.
pub struct Window {
    pub(crate) window: Arc<winit::window::Window>,
    pub(crate) adapter: accesskit_winit::Adapter,
    pub(crate) clipboard: Option<arboard::Clipboard>,
    pub(crate) wake: Option<Instant>,
    pub(crate) closing: bool,
}

impl Window {
    /// The handle to draw through.
    pub fn surface(&self) -> Surface {
        Surface(self.window.clone())
    }

    /// The size in pixels.
    pub fn size(&self) -> (u32, u32) {
        self.window.inner_size().into()
    }

    /// The number of pixels to a logical unit.
    pub fn scale(&self) -> f64 {
        self.window.scale_factor()
    }

    /// Asks for an [`Event::Draw`](crate::Event::Draw) at the display's next frame.
    pub fn request_draw(&self) {
        self.window.request_redraw();
    }

    /// Tells the system that a frame follows, so that it paces the next.
    pub fn before_present(&self) {
        self.window.pre_present_notify();
    }

    /// Asks for an [`Event::Woken`](crate::Event::Woken) at the given time, in place of any asked before.
    pub fn wake_at(&mut self, time: Option<Instant>) {
        self.wake = time;
    }

    /// Lets input methods compose, or stops them.
    pub fn set_composing(&self, allowed: bool) {
        self.window.set_ime_allowed(allowed);
    }

    /// Says where the caret is, in logical units, so that an input method's list stays clear of it.
    pub fn set_caret(&self, x: f64, y: f64, width: f64, height: f64) {
        self.window.set_ime_cursor_area(
            LogicalPosition::new(x, y),
            LogicalSize::new(width, height),
        );
    }

    /// Changes the pointer's shape.
    pub fn set_cursor(&self, cursor: Cursor) {
        self.window.set_cursor(match cursor {
            Cursor::Arrow => winit::window::CursorIcon::Default,
            Cursor::Text => winit::window::CursorIcon::Text,
            Cursor::Hand => winit::window::CursorIcon::Pointer,
        });
    }

    /// The clipboard's text, if it holds any and the system lets us read it.
    pub fn paste(&mut self) -> Option<String> {
        self.clipboard.as_mut()?.get_text().ok()
    }

    /// Puts text on the clipboard. Returns whether the system took it.
    pub fn copy(&mut self, text: String) -> bool {
        self.clipboard
            .as_mut()
            .is_some_and(|clipboard| clipboard.set_text(text).is_ok())
    }

    /// Hands on what changed in the accessibility tree, if a tool is attached.
    pub fn update_access(&mut self, update: TreeUpdate) {
        self.adapter.update_if_active(|| update);
    }

    /// Closes the window, which ends [`run`](crate::run).
    pub fn close(&mut self) {
        self.closing = true;
    }
}
