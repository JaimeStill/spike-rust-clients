//! Text as a component asks for it, and as it was laid out. Offsets are in bytes of the text.

use crate::Color;
use std::any::Any;
use std::cell::OnceCell;
use std::fmt;
use std::ops::Range;
use std::sync::Arc;

/// A generic family, as CSS names one: what the system calls a face of that kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Generic {
    /// `sans-serif`.
    SansSerif,
    /// `serif`.
    Serif,
    /// `monospace`: every letter as wide as the next.
    Monospace,
    /// `system-ui`: the face the desktop draws its own controls in.
    SystemUi,
    /// `ui-monospace`: the desktop's own monospace face.
    UiMonospace,
}

impl Generic {
    /// Every generic, in the order a stack falls back along when it names none.
    pub const ALL: [Self; 5] = [
        Self::SansSerif,
        Self::Serif,
        Self::Monospace,
        Self::SystemUi,
        Self::UiMonospace,
    ];

    /// Its name in CSS.
    pub const fn css(self) -> &'static str {
        match self {
            Self::SansSerif => "sans-serif",
            Self::Serif => "serif",
            Self::Monospace => "monospace",
            Self::SystemUi => "system-ui",
            Self::UiMonospace => "ui-monospace",
        }
    }

    /// The generic of this CSS name.
    pub fn from_css(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|it| it.css() == name)
    }
}

/// Which faces letters are drawn in, as CSS's `font-family` says it: a generic name, or a token's stack of family
/// names, in order of preference, which ends in a generic as a token's does.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Family {
    /// A generic family.
    Generic(Generic),
    /// A stack, such as `font.ui`, from the theme. A backend draws it in the first family it was given faces for.
    Stack(Arc<[String]>),
}

impl Family {
    /// A stack of these names, in order.
    pub fn stack<S: Into<String>>(names: impl IntoIterator<Item = S>) -> Self {
        Self::Stack(names.into_iter().map(Into::into).collect())
    }

    /// Its names, as CSS lists them.
    pub fn names(&self) -> Vec<&str> {
        match self {
            Self::Generic(generic) => vec![generic.css()],
            Self::Stack(names) => names.iter().map(String::as_str).collect(),
        }
    }

    /// Whether it asks for letters that are all as wide, as a stack that is only monospace families does: one whose
    /// last name, its generic, is a monospace one.
    pub fn is_monospace(&self) -> bool {
        let last = self.names().last().and_then(|it| Generic::from_css(it));
        matches!(last, Some(Generic::Monospace | Generic::UiMonospace))
    }
}

impl Default for Family {
    fn default() -> Self {
        Self::Generic(Generic::SansSerif)
    }
}

/// A weight, as CSS's `font-weight` counts it: 100 to 900.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Weight(u16);

impl Weight {
    /// `normal`, 400.
    pub const NORMAL: Self = Self(400);
    /// `bold`, 700.
    pub const BOLD: Self = Self(700);

    /// A weight, held to 100 to 900 as CSS holds it to 1 to 1000 and faces to the nine steps.
    pub const fn new(weight: u16) -> Self {
        let held = if weight < 100 {
            100
        } else if weight > 900 {
            900
        } else {
            weight
        };
        Self(held)
    }

    /// Its number.
    pub const fn get(self) -> u16 {
        self.0
    }

    /// Whether CSS would draw a face of this weight as bold: 600 and over.
    pub const fn is_bold(self) -> bool {
        self.0 >= 600
    }
}

impl Default for Weight {
    fn default() -> Self {
        Self::NORMAL
    }
}

/// How letters look, as CSS's font properties say it.
#[derive(Clone, Debug, PartialEq)]
pub struct Style {
    /// The size of the letters.
    pub size: f32,
    /// The height of a line.
    pub line: f32,
    /// The color.
    pub color: Color,
    /// The faces they are drawn in.
    pub family: Family,
    /// How heavy they are.
    pub weight: Weight,
    /// Whether they are italic.
    pub italic: bool,
    /// Whether a line runs under them.
    pub underline: bool,
    /// Whether a line runs through them.
    pub strikethrough: bool,
}

impl Style {
    /// Upright letters of normal weight, in the generic sans-serif family, with lines 1.45 times as high as they are.
    pub fn new(size: f32, color: Color) -> Self {
        Self {
            size,
            line: (size * 1.45).round(),
            color,
            family: Family::default(),
            weight: Weight::NORMAL,
            italic: false,
            underline: false,
            strikethrough: false,
        }
    }

    /// The same letters in another family.
    #[must_use]
    pub fn in_family(self, family: Family) -> Self {
        Self { family, ..self }
    }

    /// The same letters at another weight.
    #[must_use]
    pub fn weighing(self, weight: Weight) -> Self {
        Self { weight, ..self }
    }
}

/// Where the lines of a text stand beside each other: CSS's `text-align`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TextAlign {
    /// Each begins where the text does.
    #[default]
    Start,
    /// Each stands in the middle of the widest, without the spaces that hang beyond its end.
    Center,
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
    /// Where its lines stand beside each other. A text is as wide as its widest line however they do, so whoever has more
    /// room than that says where the text stands in it.
    pub align: TextAlign,
}

impl Job {
    /// A text in one style, on as many lines as it breaks itself.
    pub fn new(text: impl Into<String>, style: Style) -> Self {
        let text = text.into();
        Self {
            styles: vec![(0..text.len(), style)],
            text,
            width: f32::INFINITY,
            align: TextAlign::Start,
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

impl Line {
    /// From where to where the letters of `range` that are on this line go, if any are.
    pub fn spread(&self, range: &Range<usize>) -> Option<(f32, f32)> {
        let (first, last) = (self.stops.first()?, self.stops.last()?);
        let (from, to) = (range.start.max(first.0), range.end.min(last.0));
        let across = |offset: usize| {
            let after = self.stops.partition_point(|stop| stop.0 < offset);
            self.stops.get(after).unwrap_or(last).1
        };
        (from < to).then(|| (across(from), across(to)))
    }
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
