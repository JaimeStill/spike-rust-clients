//! How a list looks in a theme.

use crate::Theme;
use native_toolkit::Look;

/// What a list of rows this wide keeps them by: they are measured or painted anew as the theme changes what they come to.
pub fn look(theme: &Theme, width: f32) -> Look {
    Look {
        width,
        scale: theme.scale(),
        letters: theme.letters(),
        paint: theme.paint(),
        bar: (theme.outline, theme.ink),
    }
}
