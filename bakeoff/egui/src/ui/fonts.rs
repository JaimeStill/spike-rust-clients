//! Where the text's fonts come from: two bundled faces, then the system's for what they lack.

use std::sync::Arc;

use eframe::egui::{Context, FontData, FontDefinitions, FontFamily};

const SANS: &[u8] = include_bytes!("../../fonts/inter/Inter.ttf");
const MONO: &[u8] = include_bytes!("../../fonts/jetbrains-mono/JetBrainsMono.ttf");

/// Installs the fonts.
pub fn install(ctx: &Context, system_only: bool, locale: Option<&str>) {
    let mut fonts = FontDefinitions::empty();
    if !system_only {
        for (name, data, family) in [
            ("Inter", SANS, FontFamily::Proportional),
            ("JetBrains Mono", MONO, FontFamily::Monospace),
        ] {
            fonts
                .font_data
                .insert(name.to_owned(), Arc::new(FontData::from_static(data)));
            fonts.families.insert(family, vec![name.to_owned()]);
        }
    }
    ctx.set_fonts(fonts);
    if locale.is_some() {
        let provider = egui_system_font_provider::SystemFontProvider::new().with_locale(locale);
        ctx.set_font_providers(vec![Arc::new(provider)]);
    }
}
