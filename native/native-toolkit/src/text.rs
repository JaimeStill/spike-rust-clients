//! Text as a component asks for it, and as it was laid out. Offsets are in bytes of the text.

use crate::Color;
use std::any::Any;
use std::cell::OnceCell;
use std::fmt;
use std::ops::Range;

/// How letters look.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    /// The size of the letters.
    pub size: f32,
    /// The height of a line.
    pub line: f32,
    /// The color.
    pub color: Color,
    /// Whether every letter is as wide as the next, as for code.
    pub code: bool,
    /// Whether they are heavy.
    pub strong: bool,
    /// Whether they lean.
    pub lean: bool,
    /// Whether a line runs under them.
    pub under: bool,
    /// Whether a line runs through them.
    pub strike: bool,
}

impl Style {
    /// Upright, regular letters, with lines 1.45 times as high as they are.
    pub fn new(size: f32, color: Color) -> Self {
        Self {
            size,
            line: (size * 1.45).round(),
            color,
            code: false,
            strong: false,
            lean: false,
            under: false,
            strike: false,
        }
    }
}

/// A text to lay out.
#[derive(Clone, Debug, PartialEq)]
pub struct Job {
    /// The text. A line break in it starts a line.
    pub text: String,
    /// The look of each part, in order, and of every letter.
    pub styles: Vec<(Range<usize>, Style)>,
    /// What lines are broken to fit, or infinity.
    pub width: f32,
}

impl Job {
    /// A text in one style, on as many lines as it breaks itself.
    pub fn new(text: impl Into<String>, style: Style) -> Self {
        let text = text.into();
        Self {
            styles: vec![(0..text.len(), style)],
            text,
            width: f32::INFINITY,
        }
    }

    /// Adds a part in a style of its own.
    pub fn push(&mut self, text: &str, style: Style) {
        let from = self.text.len();
        self.text.push_str(text);
        self.styles.push((from..self.text.len(), style));
    }
}

/// A line as it was broken.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    /// Its top, from the text's.
    pub top: f32,
    /// Its bottom.
    pub bottom: f32,
    /// Each gap between letters as a person counts them: its offset, and how far across it is.
    pub stops: Vec<(usize, f32)>,
    /// Whether the text itself breaks after it.
    pub hard: bool,
}

/// What a backend keeps of a text it laid out.
pub trait Shaped {
    /// Its lines.
    fn lines(&self, text: &str) -> Vec<Line>;
    /// The width of its longest word.
    fn longest_word(&self) -> f32;
    /// Itself, for the backend that made it to paint.
    fn any(&self) -> &dyn Any;
}

/// A text laid out.
pub struct Laid {
    /// What was asked for.
    pub job: Job,
    /// How wide it is.
    pub width: f32,
    /// How high it is.
    pub height: f32,
    /// How many lines it takes.
    pub count: usize,
    shaped: Box<dyn Shaped>,
    lines: OnceCell<Vec<Line>>,
}

impl Laid {
    /// For a backend, which has `shaped` it.
    pub fn new(job: Job, size: (f32, f32), count: usize, shaped: Box<dyn Shaped>) -> Self {
        Self {
            job,
            width: size.0,
            height: size.1,
            count,
            shaped,
            lines: OnceCell::new(),
        }
    }

    /// Its lines. They are worked out once, when first asked for.
    pub fn lines(&self) -> &[Line] {
        self.lines.get_or_init(|| self.shaped.lines(&self.job.text))
    }

    /// The width of its longest word.
    pub fn longest_word(&self) -> f32 {
        self.shaped.longest_word()
    }

    /// What the backend kept.
    pub fn shaped(&self) -> &dyn Any {
        self.shaped.any()
    }
}

impl fmt::Debug for Laid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?} in {} lines", self.job.text, self.count)
    }
}
