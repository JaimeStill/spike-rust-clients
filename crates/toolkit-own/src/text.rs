//! Text laid out by parley, in the bundled fonts, and the system's for what they lack.

use native_toolkit::{Color, Job, Laid, Line, Shaped, Style};
use parley::fontique::Blob;
use parley::{
    Cluster, FontContext, FontData, FontFamily, FontFamilyName, FontStyle, FontWeight,
    GenericFamily, Layout, LayoutContext, LineHeight, OverflowWrap, StyleProperty,
};
use skrifa::{FontRef, MetadataProvider as _};
use std::any::Any;
use std::borrow::Cow;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;

const SANS: &[u8] = include_bytes!("../../toolkit-egui/fonts/inter/Inter.ttf");
const MONO: &[u8] = include_bytes!("../../toolkit-egui/fonts/jetbrains-mono/JetBrainsMono.ttf");

/// The fonts, the shaper's memory, and the texts of the last frame.
pub struct Fonts {
    pub fonts: FontContext,
    pub layouts: LayoutContext<Color>,
    text: String,
    code: String,
    /// Of each font, by its data and its place in that, the letter that each shape stands for.
    letters: HashMap<(u64, u32), HashMap<u32, char>>,
    /// Each text by what was asked for, and whether this frame asked for it.
    laid: HashMap<u64, (Rc<Laid>, bool)>,
}

/// Whether a font is the one for code.
pub fn is_code(font: &FontData) -> bool {
    font.data.as_ref().len() == MONO.len()
}

/// What is kept of a text.
pub struct Text {
    pub layout: Layout<Color>,
    longest: f32,
}

impl Fonts {
    /// Loads the two bundled faces.
    pub fn new() -> Self {
        let mut fonts = FontContext::new();
        let mut load = |data: &'static [u8]| {
            let blob = Blob::new(Arc::new(data));
            let families = fonts.collection.register_fonts(blob, None);
            let name = families
                .first()
                .and_then(|(id, _)| fonts.collection.family_name(*id));
            name.unwrap_or_default().to_owned()
        };
        let (text, code) = (load(SANS), load(MONO));
        Self {
            fonts,
            layouts: LayoutContext::new(),
            text,
            code,
            letters: HashMap::new(),
            laid: HashMap::new(),
        }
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

    /// Forgets every text that the last frame didn't ask for.
    pub fn start_frame(&mut self) {
        self.laid.retain(|_, (_, is_used)| std::mem::take(is_used));
    }

    /// The properties of a style, for the shaper.
    pub fn properties(&self, style: &Style) -> Vec<StyleProperty<'static, Color>> {
        let (name, generic) = if style.code {
            (&self.code, GenericFamily::Monospace)
        } else {
            (&self.text, GenericFamily::SystemUi)
        };
        let family = FontFamily::List(Cow::Owned(vec![
            FontFamilyName::Named(Cow::Owned(name.clone())),
            FontFamilyName::Generic(generic),
        ]));
        let lean = if style.lean {
            FontStyle::Italic
        } else {
            FontStyle::Normal
        };
        vec![
            StyleProperty::FontFamily(family),
            StyleProperty::FontSize(style.size),
            StyleProperty::FontWeight(FontWeight::new(if style.strong { 650.0 } else { 400.0 })),
            StyleProperty::FontStyle(lean),
            StyleProperty::Brush(style.color),
            StyleProperty::Underline(style.under),
            StyleProperty::Strikethrough(style.strike),
            StyleProperty::LineHeight(LineHeight::Absolute(style.line)),
            StyleProperty::OverflowWrap(OverflowWrap::BreakWord),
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
        let (size, count) = ((layout.width(), layout.height()), layout.len());
        let text = Text { layout, longest };
        let laid = Rc::new(Laid::new(job, size, count, Box::new(text)));
        self.laid.insert(key, (laid.clone(), true));
        laid
    }
}

fn key(job: &Job) -> u64 {
    let mut hasher = DefaultHasher::new();
    job.text.hash(&mut hasher);
    job.width.to_bits().hash(&mut hasher);
    for (range, style) in &job.styles {
        range.hash(&mut hasher);
        style.size.to_bits().hash(&mut hasher);
        style.color.hash(&mut hasher);
        (style.code, style.strong, style.lean).hash(&mut hasher);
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
