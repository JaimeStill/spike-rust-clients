//! What every component shares.

use crate::Theme;
use own_text::Fonts;
use std::cell::{Cell, RefCell, RefMut};
use std::rc::Rc;

/// The theme, the fonts, and the settings that every component of a window reads. Clones share them.
#[derive(Clone)]
pub struct Kit {
    theme: Rc<Cell<Theme>>,
    fonts: Rc<RefCell<Fonts>>,
    blinks: bool,
}

impl Kit {
    /// Starts with a theme. Carets blink unless told otherwise.
    pub fn new(fonts: Fonts, theme: Theme, blinks: bool) -> Self {
        Self {
            theme: Rc::new(Cell::new(theme)),
            fonts: Rc::new(RefCell::new(fonts)),
            blinks,
        }
    }

    /// The colors in use.
    pub fn theme(&self) -> Theme {
        self.theme.get()
    }

    /// Changes the colors. The window must then be painted anew.
    pub fn set_theme(&self, theme: Theme) {
        self.theme.set(theme);
    }

    pub(crate) fn fonts(&self) -> RefMut<'_, Fonts> {
        self.fonts.borrow_mut()
    }

    pub(crate) fn blinks(&self) -> bool {
        self.blinks
    }
}
