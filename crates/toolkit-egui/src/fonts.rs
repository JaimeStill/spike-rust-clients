//! Where the text's fonts come from: two bundled faces, then the system's for what they lack.

use eframe::egui::epaint::text::VariationCoords;
use eframe::egui::{Context, FontData, FontDefinitions, FontFamily};
use std::sync::Arc;

const SANS: &[u8] = include_bytes!("../fonts/inter/Inter.ttf");
const MONO: &[u8] = include_bytes!("../fonts/jetbrains-mono/JetBrainsMono.ttf");

/// The weight of headings and of strong text.
const STRONG: f32 = 650.0;

/// Installs the fonts. egui's own aren't built in.
pub(crate) fn install(ctx: &Context) {
    let mut fonts = FontDefinitions::empty();
    for (name, data, family) in [
        ("Inter", SANS, FontFamily::Proportional),
        ("JetBrains Mono", MONO, FontFamily::Monospace),
    ] {
        let data = Arc::new(FontData::from_static(data));
        fonts.font_data.insert(name.to_owned(), data);
        fonts.families.insert(family, vec![name.to_owned()]);
    }
    ctx.set_fonts(fonts);
}

/// The place on both fonts' weight axis for strong text.
pub(crate) fn strong() -> VariationCoords {
    VariationCoords::new([("wght", STRONG)])
}
