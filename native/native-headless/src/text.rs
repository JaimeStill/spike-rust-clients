//! Text laid out by parley, in the catalog's shipped faces alone, each style's family stack resolved by parley's own
//! font matching. A backend for tests: it draws the same on every machine, whatever faces the machine has.

use native_surface::{Color, Job, Laid, Line, Shaped, Style, TextAlign};
use parley::fontique::{Blob, Collection, CollectionOptions, FamilyId, SourceCache};
use parley::{
    Alignment, AlignmentOptions, Cluster, FontContext, FontData, FontFamily, FontFamilyName,
    FontFeatures, FontStyle, FontWeight, GenericFamily, Layout, LayoutContext, LineHeight,
    OverflowWrap, StyleProperty,
};
use skrifa::{FontRef, MetadataProvider as _, string::StringId};
use std::any::Any;
use std::borrow::Cow;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;

/// The fonts, the shaper's memory, and the texts of the last frame.
pub struct Fonts {
    pub fonts: FontContext,
    pub layouts: LayoutContext<Color>,
    /// Another number each time they change, which they do only as a test asks for it.
    pub version: u64,
    /// The families of the monospace generics.
    mono: Vec<FamilyId>,
    /// Of each font, by its data and its place in that, its family's name and its weight.
    names: HashMap<(u64, u32), (String, u16)>,
    /// Of each font, by its data and its place in that, the letter that each shape stands for.
    letters: HashMap<(u64, u32), HashMap<u32, char>>,
    /// Each text by what was asked for, and whether this frame asked for it.
    laid: HashMap<u64, (Rc<Laid>, bool)>,
}

/// What is kept of a text.
pub struct Text {
    pub layout: Layout<Color>,
    longest: f32,
}

impl Fonts {
    /// The catalog's shipped faces alone, whatever the machine has, so that what a test draws is the same on every
    /// machine: Inter for every generic but the monospace ones, which are JetBrains Mono.
    pub fn new() -> Self {
        let mut fonts = FontContext {
            collection: Collection::new(CollectionOptions {
                shared: false,
                system_fonts: false,
            }),
            source_cache: SourceCache::default(),
        };
        let mut sans = Vec::new();
        let mut mono = Vec::new();
        for face in native_catalog::Fonts::shipped().feed([]).fallback {
            let data: Arc<[u8]> = face.data;
            let families = fonts
                .collection
                .register_fonts(Blob::new(Arc::new(data)), None);
            let ids = families.into_iter().map(|(id, _)| id);
            if face.family.contains("Mono") {
                mono.extend(ids);
            } else {
                sans.extend(ids);
            }
        }
        for generic in [
            GenericFamily::Serif,
            GenericFamily::SansSerif,
            GenericFamily::Cursive,
            GenericFamily::Fantasy,
            GenericFamily::SystemUi,
            GenericFamily::UiSerif,
            GenericFamily::UiSansSerif,
            GenericFamily::UiRounded,
        ] {
            fonts
                .collection
                .set_generic_families(generic, sans.iter().copied());
        }
        for generic in [GenericFamily::Monospace, GenericFamily::UiMonospace] {
            fonts
                .collection
                .set_generic_families(generic, mono.iter().copied());
        }
        Self {
            fonts,
            layouts: LayoutContext::new(),
            version: 1,
            mono,
            names: HashMap::new(),
            letters: HashMap::new(),
            laid: HashMap::new(),
        }
    }

    /// Has the generic sans-serifs drawn in the monospace face from here on, and lays every text out anew.
    pub fn change(&mut self) {
        for generic in [GenericFamily::SansSerif, GenericFamily::SystemUi] {
            let mono = self.mono.iter().copied();
            self.fonts.collection.set_generic_families(generic, mono);
        }
        self.laid.clear();
        self.version += 1;
    }

    /// The letters that a font's shapes stand for. Where one stands for several, it's the first in Unicode's order.
    pub fn letters(&mut self, font: &FontData) -> &HashMap<u32, char> {
        let key = (font.data.id(), font.index);
        self.letters.entry(key).or_insert_with(|| {
            let mut letters = HashMap::new();
            if let Ok(font) = FontRef::from_index(font.data.as_ref(), font.index) {
                for (letter, shape) in font.charmap().mappings() {
                    if let Some(letter) = char::from_u32(letter) {
                        letters.entry(shape.to_u32()).or_insert(letter);
                    }
                }
            }
            letters
        })
    }

    /// A font's family, as it names itself, and its weight: its own, or moved along its weight axis.
    pub fn name(&mut self, font: &FontData, is_moved: bool) -> (String, u16) {
        let key = (font.data.id(), font.index);
        let (family, weight) = self.names.entry(key).or_insert_with(|| {
            let Ok(font) = FontRef::from_index(font.data.as_ref(), font.index) else {
                return (String::new(), 400);
            };
            let named = |id| {
                font.localized_strings(id)
                    .english_or_first()
                    .map(|it| it.to_string())
            };
            let family =
                named(StringId::TYPOGRAPHIC_FAMILY_NAME).or_else(|| named(StringId::FAMILY_NAME));
            (
                family.unwrap_or_default(),
                font.attributes().weight.value().round() as u16,
            )
        });
        // A variable face moved along its axes is heavier than its own weight, as the fonts here are moved.
        (
            family.clone(),
            if is_moved {
                (*weight).max(700)
            } else {
                *weight
            },
        )
    }

    /// Forgets every text that the last frame didn't ask for.
    pub fn start_frame(&mut self) {
        self.laid.retain(|_, (_, is_used)| std::mem::take(is_used));
    }

    /// The properties of a style, for the shaper.
    pub fn properties(&self, style: &Style) -> Vec<StyleProperty<'static, Color>> {
        let names = style
            .family
            .names()
            .into_iter()
            .map(|name| match GenericFamily::parse(name) {
                Some(generic) => FontFamilyName::Generic(generic),
                None => FontFamilyName::Named(Cow::Owned(name.to_owned())),
            });
        let family = FontFamily::List(Cow::Owned(names.collect()));
        let lean = if style.italic {
            FontStyle::Italic
        } else {
            FontStyle::Normal
        };
        vec![
            StyleProperty::FontFamily(family),
            StyleProperty::FontSize(style.size),
            StyleProperty::FontWeight(FontWeight::new(f32::from(style.weight.get()))),
            StyleProperty::FontStyle(lean),
            StyleProperty::Brush(style.color),
            StyleProperty::Underline(style.underline),
            StyleProperty::Strikethrough(style.strikethrough),
            StyleProperty::LineHeight(LineHeight::Absolute(style.line)),
            StyleProperty::OverflowWrap(OverflowWrap::BreakWord),
            // CSS's `font-variant-ligatures: no-contextual`: no arrow is drawn for `->`, and no sign for the x of `10x20`.
            StyleProperty::FontFeatures(FontFeatures::from("\"calt\" 0")),
        ]
    }

    /// Lays a text out, or finds it as it was laid out before.
    pub fn lay(&mut self, job: Job) -> Rc<Laid> {
        let key = key(&job);
        if let Some((laid, is_used)) = self.laid.get_mut(&key)
            && laid.job == job
        {
            *is_used = true;
            return laid.clone();
        }
        let styles = job.styles.iter();
        let styles: Vec<_> = styles
            .map(|(range, style)| (range.clone(), self.properties(style)))
            .collect();
        let mut builder = self
            .layouts
            .ranged_builder(&mut self.fonts, &job.text, 1.0, true);
        for (range, properties) in styles {
            for property in properties {
                // An empty text is laid out in its one style too.
                if range.is_empty() {
                    builder.push_default(property);
                } else {
                    builder.push(property, range.clone());
                }
            }
        }
        let mut layout = builder.build(&job.text);
        let longest = layout.calculate_content_widths().min.ceil();
        layout.break_all_lines(job.width.is_finite().then_some(job.width));
        if job.align == TextAlign::Center {
            center(&mut layout, job.width);
        }
        let (size, count) = ((layout.width(), layout.height()), layout.len());
        let text = Text { layout, longest };
        let laid = Rc::new(Laid::new(job, size, count, Box::new(text)));
        self.laid.insert(key, (laid.clone(), true));
        laid
    }
}

/// Puts each line in the middle of the widest one. Parley puts it in the middle of the room that the lines were broken for,
/// so they are broken again for no more than they take, which breaks them at the same places.
fn center(layout: &mut Layout<Color>, room: f32) {
    // What a width is off by once spaces were added to it and taken away again.
    const SLACK: f32 = 0.01;
    if room.is_finite() {
        layout.break_all_lines(Some(room.min(layout.width() + SLACK)));
    }
    layout.align(Alignment::Center, AlignmentOptions::default());
}

fn key(job: &Job) -> u64 {
    let mut hasher = DefaultHasher::new();
    job.text.hash(&mut hasher);
    job.width.to_bits().hash(&mut hasher);
    job.align.hash(&mut hasher);
    for (range, style) in &job.styles {
        range.hash(&mut hasher);
        style.size.to_bits().hash(&mut hasher);
        style.color.hash(&mut hasher);
        (&style.family, style.weight, style.italic).hash(&mut hasher);
        (style.underline, style.strikethrough).hash(&mut hasher);
    }
    hasher.finish()
}

/// The lines of a text.
pub fn lines(layout: &Layout<Color>, text: &str) -> Vec<Line> {
    let lines = layout.lines().map(|line| {
        let metrics = line.metrics();
        let mut x = metrics.offset + metrics.inline_min_coord;
        let mut stops = Vec::new();
        for run in line.runs() {
            for cluster in run.visual_clusters() {
                let range = Cluster::text_range(&cluster);
                // An empty text is shaped as a space, and a line break is no letter.
                let own = text.get(range.clone());
                if own.is_some_and(|own| !own.is_empty() && own != "\n") {
                    stops.push((range.start, x));
                }
                x += cluster.advance();
            }
        }
        stops.sort_by_key(|(at, _)| *at);
        let range: Range<usize> = line.text_range();
        let own = text.get(range.clone()).unwrap_or_default();
        let hard = own.ends_with('\n');
        stops.push((range.end.min(text.len()) - usize::from(hard), x));
        Line {
            top: metrics.block_min_coord,
            bottom: metrics.block_max_coord,
            stops,
            hard,
        }
    });
    lines.collect()
}

impl Shaped for Text {
    fn lines(&self, text: &str) -> Vec<Line> {
        lines(&self.layout, text)
    }

    fn longest_word(&self) -> f32 {
        self.longest
    }

    fn any(&self) -> &dyn Any {
        self
    }
}

/// Whether a font's own style is italic or oblique.
pub fn is_italic(font: &FontData) -> bool {
    FontRef::from_index(font.data.as_ref(), font.index)
        .is_ok_and(|font| font.attributes().style != skrifa::attribute::Style::Normal)
}
