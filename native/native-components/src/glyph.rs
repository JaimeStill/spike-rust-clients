//! A glyph: an icon from the web client's own set, drawn as a path in the text's color, as large as the text.
//!
//! It names nothing to an accessibility tool: the control it stands in does. The icons incubate here until
//! `native-icons` has a second user ([layers](../../../docs/layers.md)).

pub mod octicons;

use native_toolkit::{Color, FillRule, Paint, Path, Point, Segment, Ui};

/// The box an icon's segments are stated in.
const BOX: f32 = 16.0;

/// Draws an icon in a square this large, its top left corner at a place.
pub fn glyph<I>(ui: &mut Ui<'_, I>, icon: &[Segment], at: Point, size: f32, color: Color) {
    let path = Path::of(icon).placed(size / BOX, at);
    ui.backend
        .path(&path, Paint::fill(color, FillRule::NonZero));
}
