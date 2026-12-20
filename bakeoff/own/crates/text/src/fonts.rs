//! The fonts, and turning a style into what the shaper takes.

use crate::{Face, Ink, Style};
use parley::{
    FontContext, FontFamily, FontFamilyName, FontStyle, FontWeight, GenericFamily, Layout,
    LayoutContext, LineHeight, OverflowWrap, StyleProperty,
};
use peniko::Blob;
use std::borrow::Cow;
use std::ops::Range;
use std::sync::Arc;

/// The bundled faces, the system's fonts for every character they lack, and the shaper's memory.
pub struct Fonts {
    pub(crate) fonts: FontContext,
    pub(crate) layouts: LayoutContext<Ink>,
    text: String,
    code: String,
}

impl Fonts {
    /// Loads the two bundled faces. A file without a font in it leaves the system's in its place.
    pub fn new(text: &'static [u8], code: &'static [u8]) -> Self {
        let mut fonts = FontContext::new();
        let mut load = |data: &'static [u8]| {
            let families = fonts
                .collection
                .register_fonts(Blob::new(Arc::new(data)), None);
            families
                .first()
                .and_then(|(id, _)| fonts.collection.family_name(*id))
                .unwrap_or_default()
                .to_owned()
        };
        let (text, code) = (load(text), load(code));
        Self {
            fonts,
            layouts: LayoutContext::new(),
            text,
            code,
        }
    }

    /// The properties of a style, for the shaper.
    pub(crate) fn properties(&self, style: &Style) -> Vec<StyleProperty<'static, Ink>> {
        let (name, generic) = match style.face {
            Face::Text => (&self.text, GenericFamily::SystemUi),
            Face::Code => (&self.code, GenericFamily::Monospace),
        };
        let family = FontFamily::List(Cow::Owned(vec![
            FontFamilyName::Named(Cow::Owned(name.clone())),
            FontFamilyName::Generic(generic),
        ]));
        let lean = if style.italic {
            FontStyle::Italic
        } else {
            FontStyle::Normal
        };
        vec![
            StyleProperty::FontFamily(family),
            StyleProperty::FontSize(style.size),
            StyleProperty::FontWeight(FontWeight::new(style.weight)),
            StyleProperty::FontStyle(lean),
            StyleProperty::Brush(style.ink),
            StyleProperty::Underline(style.underline),
            StyleProperty::Strikethrough(style.strike),
            StyleProperty::LineHeight(LineHeight::Absolute((style.size * style.leading).round())),
            StyleProperty::OverflowWrap(OverflowWrap::BreakWord),
        ]
    }

    pub(crate) fn shape(
        &mut self,
        text: &str,
        base: &Style,
        spans: &[(Range<usize>, Style)],
    ) -> Layout<Ink> {
        // The shaper draws a tab as a missing glyph, and has no tab stops. A wide space, with as many
        // bytes, stands in for it.
        let tabs: Vec<_> = text.match_indices('\t').map(|(at, _)| at..at + 1).collect();
        let wider = match base.face {
            Face::Text => base.size,
            Face::Code => base.size * 1.8,
        };
        let text = &text.replace('\t', " ");
        let base = self.properties(base);
        let spans: Vec<_> = spans
            .iter()
            .map(|(range, style)| (range.clone(), self.properties(style)))
            .collect();
        let mut builder = self
            .layouts
            .ranged_builder(&mut self.fonts, text, 1.0, true);
        for property in base {
            builder.push_default(property);
        }
        for (range, properties) in spans {
            for property in properties {
                // One height for every line, whatever the spans in it.
                if !matches!(property, StyleProperty::LineHeight(_)) {
                    builder.push(property, range.clone());
                }
            }
        }
        for tab in tabs {
            builder.push(StyleProperty::LetterSpacing(wider), tab);
        }
        builder.build(text)
    }
}
