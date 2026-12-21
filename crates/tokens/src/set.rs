//! Reading one set file: plain TOML, `format = 1`, an optional `extends`, and only what differs.
//!
//! A file is untrusted. It is read whole or refused whole only when it can't be a set at all:
//! over 64 KiB, not UTF-8, not TOML, or a newer major format. Within a readable file, an unknown
//! name or a value of the wrong kind costs that value alone, with a notice naming its line, and
//! the value the set extends stands.

use std::fmt;

use toml::Spanned;
use toml::de::{DeTable, DeValue};

use crate::color::Color;
use crate::names::{Hue, Neutral, Role, Step};
use crate::palette::Character;

/// The largest set file read, in bytes.
pub const MAX_BYTES: usize = 64 * 1024;
/// The newest major format this crate reads.
pub const FORMAT: i64 = 1;
/// The most notices one set's file gives; the rest are counted in one more.
pub const MAX_NOTICES: usize = 20;

/// What a reader is told about a set it couldn't read as written, naming the file and, where
/// one value is at fault, its line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    /// The file, as the caller named it; or the set's name, where no file holds it.
    pub file: String,
    /// The line, counted from 1, where one place in the file is at fault.
    pub line: Option<usize>,
    /// What is wrong, and so what stood in.
    pub problem: Problem,
}

/// What is wrong with a set, and so what stands in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    /// Larger than [`MAX_BYTES`]: refused, and the default stands in.
    TooLarge {
        /// Its size.
        bytes: usize,
    },
    /// Not UTF-8: refused, and the default stands in.
    NotText,
    /// Not TOML: refused, and the default stands in.
    Unreadable {
        /// The parser's account of it.
        reason: String,
    },
    /// A newer major format than [`FORMAT`]: refused, and the default stands in.
    NewerFormat {
        /// The format it states.
        format: i64,
    },
    /// No `format` stated: read as format 1.
    NoFormat,
    /// No set of this name: the default stands in.
    Missing,
    /// Its chain of `extends` comes back to itself: refused, and the default stands in.
    Cycle,
    /// Its chain of `extends` is deeper than [`crate::MAX_DEPTH`]: refused, and the default
    /// stands in.
    TooDeep,
    /// `extends` names a set that is missing or refused: the default stands in for it.
    BadExtends {
        /// The name it extends.
        name: String,
    },
    /// A name this format doesn't know: ignored.
    UnknownName {
        /// Its dotted path, as `light.blue.shade`.
        key: String,
    },
    /// A value of the wrong kind, or out of range: ignored, and the extended value stands.
    Invalid {
        /// Its dotted path, as `space.base`.
        key: String,
        /// What it must be.
        expected: &'static str,
    },
    /// A folder holds more set files than are read from one source: those past the limit, in
    /// order of name, are passed over.
    TooManyFiles {
        /// How many it holds.
        files: usize,
        /// How many are read.
        limit: usize,
    },
    /// More notices than [`MAX_NOTICES`]: how many more there were.
    More {
        /// How many.
        count: usize,
    },
    /// Not a file that can be read as one, such as a folder or a pipe: passed over.
    NotAFile,
    /// The file couldn't be opened or read: passed over.
    Unopenable {
        /// The system's account of it.
        reason: String,
    },
    /// Named `default`, which is the built-in set's name: passed over, since every chain ends at
    /// the built-in default.
    Reserved,
    /// The default set leaves a token unstated, which only a broken build can do.
    Incomplete {
        /// The token's key.
        key: String,
    },
}

impl fmt::Display for Notice {
    /// One line: `zen-warm.toml:7: light.red: ignored, it must be a color as #rrggbb`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.line {
            Some(line) => write!(f, "{}:{line}: ", self.file)?,
            None => write!(f, "{}: ", self.file)?,
        }
        match &self.problem {
            Problem::TooLarge { bytes } => write!(
                f,
                "{bytes} bytes, over the limit of {MAX_BYTES}; the default set stands in"
            ),
            Problem::NotText => f.write_str("not UTF-8 text; the default set stands in"),
            Problem::Unreadable { reason } => {
                write!(f, "not TOML ({reason}); the default set stands in")
            }
            Problem::NewerFormat { format } => write!(
                f,
                "format {format} is newer than this program reads ({FORMAT}); the default set stands in"
            ),
            Problem::NoFormat => f.write_str("no format stated; read as format 1"),
            Problem::Missing => f.write_str("no such set; the default set stands in"),
            Problem::Cycle => {
                f.write_str("its extends come back to itself; the default set stands in")
            }
            Problem::TooDeep => write!(
                f,
                "extends more than {} sets deep; the default set stands in",
                crate::MAX_DEPTH
            ),
            Problem::BadExtends { name } => write!(
                f,
                "extends \"{name}\", which is missing or unreadable; the default set stands in for it"
            ),
            Problem::UnknownName { key } => write!(f, "{key}: an unknown name, ignored"),
            Problem::Invalid { key, expected } => {
                write!(f, "{key}: ignored, it must be {expected}")
            }
            Problem::TooManyFiles { files, limit } => write!(
                f,
                "{files} set files, over the limit of {limit}; those after the first {limit} by name are passed over"
            ),
            Problem::More { count } => write!(f, "and {count} more"),
            Problem::NotAFile => f.write_str("not a file; passed over"),
            Problem::Unopenable { reason } => write!(f, "can't be read ({reason}); passed over"),
            Problem::Reserved => f.write_str(
                "default is the built-in set's name; this file is passed over, and the built-in default stands"
            ),
            Problem::Incomplete { key } => write!(f, "{key} is not stated"),
        }
    }
}

/// What one scheme of a set states.
#[derive(Clone, Debug, Default)]
pub(crate) struct Layer {
    pub(crate) range: Option<Character>,
    pub(crate) neutrals: [Option<Color>; 9],
    pub(crate) hues: [[Option<Color>; 6]; 8],
}

/// What a set's `[space]` states.
#[derive(Clone, Debug, Default)]
pub(crate) struct SpaceLayer {
    pub(crate) base: Option<[f64; 2]>,
    pub(crate) radius: Option<f64>,
    pub(crate) thin: Option<f64>,
    pub(crate) thick: Option<f64>,
}

/// What a set's `[type]` states.
#[derive(Clone, Debug, Default)]
pub(crate) struct LettersLayer {
    pub(crate) body: Option<Vec<String>>,
    pub(crate) ui: Option<Vec<String>>,
    pub(crate) code: Option<Vec<String>>,
    pub(crate) leading: [Option<f64>; 3],
    pub(crate) strong: Option<u16>,
}

/// One set as its file states it.
#[derive(Clone, Debug, Default)]
pub(crate) struct Set {
    pub(crate) origin: String,
    /// The name it extends, and the line that says so.
    pub(crate) extends: Option<(String, usize)>,
    pub(crate) roles: [Option<Hue>; 5],
    pub(crate) light: Layer,
    pub(crate) dark: Layer,
    pub(crate) space: SpaceLayer,
    pub(crate) letters: LettersLayer,
    /// What was ignored in it, each naming its line.
    pub(crate) notices: Vec<Notice>,
}

/// Reads a set file, or refuses it whole with the notice that says why.
pub(crate) fn parse(origin: &str, bytes: &[u8]) -> Result<Set, Notice> {
    let refuse = |line, problem| Notice {
        file: origin.to_owned(),
        line,
        problem,
    };
    if bytes.len() > MAX_BYTES {
        return Err(refuse(None, Problem::TooLarge { bytes: bytes.len() }));
    }
    let text = std::str::from_utf8(bytes).map_err(|_| refuse(None, Problem::NotText))?;
    let table = DeTable::parse(text).map_err(|e| {
        let line = e.span().map(|s| line_of(text, s.start));
        let reason = e.message().lines().next().unwrap_or_default().to_owned();
        refuse(line, Problem::Unreadable { reason })
    })?;
    let mut reader = Reader {
        found: Vec::new(),
        set: Set {
            origin: origin.to_owned(),
            ..Set::default()
        },
    };
    let table = table.get_ref();
    let format = table.iter().find(|(k, _)| k.get_ref() == "format");
    match format.map(|(_, v)| (integer(v.get_ref()), v.span().start)) {
        None => reader.notice(None, Problem::NoFormat),
        Some((Some(format), line)) if format > FORMAT => {
            let line = Some(line_of(text, line));
            return Err(refuse(line, Problem::NewerFormat { format }));
        }
        Some((Some(FORMAT), _)) => {}
        Some((_, at)) => reader.invalid(at, "format", "a whole number, 1"),
    }
    for (key, value) in table.iter() {
        let at = key.span().start;
        match key.get_ref().as_ref() {
            "format" => {}
            "extends" => match value.get_ref().as_str() {
                Some(name) if !name.is_empty() => {
                    reader.set.extends = Some((name.to_owned(), line_of(text, at)));
                }
                _ => reader.invalid(value.span().start, "extends", "a set's name"),
            },
            "roles" => reader.roles(value),
            "light" => reader.layer(value, "light", false),
            "dark" => reader.layer(value, "dark", true),
            "space" => reader.space(value),
            "type" => reader.letters(value),
            other => reader.unknown(at, other.to_owned()),
        }
    }
    // The parser keeps keys in name order; a person reads the file from the top. Only the first
    // are given lines, since finding a line reads the file up to it.
    let mut found = std::mem::take(&mut reader.found);
    found.sort_by_key(|(at, _)| *at);
    let more = found.len().saturating_sub(MAX_NOTICES);
    found.truncate(MAX_NOTICES);
    for (at, problem) in found {
        let line = at.map(|a| line_of(text, a));
        reader.set.notices.push(Notice {
            file: origin.to_owned(),
            line,
            problem,
        });
    }
    if more > 0 {
        reader.set.notices.push(Notice {
            file: origin.to_owned(),
            line: None,
            problem: Problem::More { count: more },
        });
    }
    Ok(reader.set)
}

/// The line, counted from 1, of a byte offset into `text`.
fn line_of(text: &str, offset: usize) -> usize {
    let before = text.as_bytes().get(..offset).unwrap_or(text.as_bytes());
    before.iter().filter(|b| **b == b'\n').count() + 1
}

fn integer(value: &DeValue<'_>) -> Option<i64> {
    let i = value.as_integer()?;
    i64::from_str_radix(i.as_str(), i.radix()).ok()
}

fn number(value: &DeValue<'_>) -> Option<f64> {
    match value {
        DeValue::Float(f) => f.as_str().parse::<f64>().ok().filter(|v| v.is_finite()),
        #[expect(
            clippy::cast_precision_loss,
            reason = "a set's numbers are small; one past 2^53 is out of every range anyway"
        )]
        DeValue::Integer(_) => integer(value).map(|i| i as f64),
        _ => None,
    }
}

type Entry<'a, 'i> = (
    &'a Spanned<toml::de::DeString<'i>>,
    &'a Spanned<DeValue<'i>>,
);

struct Reader {
    /// What was ignored, by its byte offset, before lines are found for the first few.
    found: Vec<(Option<usize>, Problem)>,
    set: Set,
}

impl Reader {
    fn notice(&mut self, at: Option<usize>, problem: Problem) {
        self.found.push((at, problem));
    }

    fn invalid(&mut self, at: usize, key: &str, expected: &'static str) {
        let key = key.to_owned();
        self.notice(Some(at), Problem::Invalid { key, expected });
    }

    fn unknown(&mut self, at: usize, key: String) {
        self.notice(Some(at), Problem::UnknownName { key });
    }

    /// The entries of a table, or none and a notice if `value` isn't one.
    fn table<'a, 'i>(&mut self, value: &'a Spanned<DeValue<'i>>, key: &str) -> Vec<Entry<'a, 'i>> {
        match value.get_ref().as_table() {
            Some(table) => table.iter().collect(),
            None => {
                self.invalid(value.span().start, key, "a table");
                Vec::new()
            }
        }
    }

    fn roles(&mut self, value: &Spanned<DeValue<'_>>) {
        for (key, value) in self.table(value, "roles") {
            let name = key.get_ref().as_ref();
            let path = format!("roles.{name}");
            let Some(role) = Role::ALL.into_iter().find(|r| r.name() == name) else {
                self.unknown(key.span().start, path);
                continue;
            };
            match value.get_ref().as_str().and_then(Hue::named) {
                Some(hue) => self.set.roles[role.index()] = Some(hue),
                None => self.invalid(value.span().start, &path, "one of the eight hues' names"),
            }
        }
    }

    fn color(&mut self, value: &Spanned<DeValue<'_>>, path: &str) -> Option<Color> {
        let color = value.get_ref().as_str().and_then(Color::parse_hex);
        if color.is_none() {
            self.invalid(value.span().start, path, "a color as \"#rrggbb\"");
        }
        color
    }

    fn layer(&mut self, value: &Spanned<DeValue<'_>>, scheme: &str, dark: bool) {
        let mut layer = Layer::default();
        for (key, value) in self.table(value, scheme) {
            let name = key.get_ref().as_ref();
            let path = format!("{scheme}.{name}");
            if name == "range" {
                layer.range = self.range(value, &path);
            } else if let Some(n) = Neutral::ALL.into_iter().find(|n| n.key() == name) {
                layer.neutrals[n.index()] = self.color(value, &path);
            } else if let Some(hue) = Hue::named(name) {
                let steps = &mut layer.hues[hue.index()];
                if value.get_ref().is_str() {
                    steps[Step::Solid.index()] = self.color(value, &path);
                    continue;
                }
                for (key, value) in self.table(value, &path) {
                    let step_name = key.get_ref().as_ref();
                    let step_path = format!("{path}.{step_name}");
                    match Step::ALL.into_iter().find(|s| s.name() == step_name) {
                        Some(step) => steps[step.index()] = self.color(value, &step_path),
                        None => self.unknown(key.span().start, step_path),
                    }
                }
            } else {
                self.unknown(key.span().start, path);
            }
        }
        if dark {
            self.set.dark = layer;
        } else {
            self.set.light = layer;
        }
    }

    /// A theme's range: `{ lightness = [from, to], chroma = [from, to] }`, each in order.
    fn range(&mut self, value: &Spanned<DeValue<'_>>, path: &str) -> Option<Character> {
        const RANGE: &str = "{ lightness = [from, to], chroma = [from, to] }, lightness within \
                             -1 to 2 and chroma within 0 to 1, each from no more than its to";
        let pair =
            |v: &DeValue<'_>, bounds: std::ops::RangeInclusive<f64>| match v.as_array()?.as_ref() {
                [a, b] => {
                    let (a, b) = (number(a.get_ref())?, number(b.get_ref())?);
                    (bounds.contains(&a) && bounds.contains(&b) && a <= b).then_some([a, b])
                }
                _ => None,
            };
        let read = value.get_ref().as_table().and_then(|t| {
            let mut lightness = None;
            let mut chroma = None;
            for (key, v) in t.iter() {
                match key.get_ref().as_ref() {
                    "lightness" => lightness = Some(pair(v.get_ref(), -1.0..=2.0)?),
                    "chroma" => chroma = Some(pair(v.get_ref(), 0.0..=1.0)?),
                    _ => return None,
                }
            }
            Some(Character {
                lightness: lightness?,
                chroma: chroma?,
            })
        });
        if read.is_none() {
            self.invalid(value.span().start, path, RANGE);
        }
        read
    }

    /// A number within `range`, or `None` and a notice.
    fn bounded(
        &mut self,
        value: &Spanned<DeValue<'_>>,
        path: &str,
        range: std::ops::RangeInclusive<f64>,
        expected: &'static str,
    ) -> Option<f64> {
        let n = number(value.get_ref()).filter(|n| range.contains(n));
        if n.is_none() {
            self.invalid(value.span().start, path, expected);
        }
        n
    }

    fn space(&mut self, value: &Spanned<DeValue<'_>>) {
        const BASE: &str = "two numbers of em, each from 0.25 to 4: at 360 and at 1280 px wide";
        const RADIUS: &str = "a number of em from 0 to 4";
        const WIDTH: &str = "a number of px from 0.5 to 16";
        for (key, value) in self.table(value, "space") {
            let name = key.get_ref().as_ref();
            let path = format!("space.{name}");
            match name {
                "base" => {
                    let pair = value.get_ref().as_array().and_then(|a| match a.as_ref() {
                        [x, y] => Some([number(x.get_ref())?, number(y.get_ref())?]),
                        _ => None,
                    });
                    match pair.filter(|p| p.iter().all(|v| (0.25..=4.0).contains(v))) {
                        Some(pair) => self.set.space.base = Some(pair),
                        None => self.invalid(value.span().start, &path, BASE),
                    }
                }
                "radius" => self.set.space.radius = self.bounded(value, &path, 0.0..=4.0, RADIUS),
                "thin" => self.set.space.thin = self.bounded(value, &path, 0.5..=16.0, WIDTH),
                "thick" => self.set.space.thick = self.bounded(value, &path, 0.5..=16.0, WIDTH),
                _ => self.unknown(key.span().start, path),
            }
        }
    }

    fn families(&mut self, value: &Spanned<DeValue<'_>>, path: &str) -> Option<Vec<String>> {
        const FAMILIES: &str = "a list of 1 to 32 font families' names, each 1 to 128 characters";
        let list = value.get_ref().as_array().and_then(|a| {
            let names: Option<Vec<String>> = a
                .iter()
                .map(|v| v.get_ref().as_str().map(str::to_owned))
                .collect();
            names.filter(|n| {
                (1..=32).contains(&n.len())
                    && n.iter().all(|s| (1..=128).contains(&s.chars().count()))
            })
        });
        if list.is_none() {
            self.invalid(value.span().start, path, FAMILIES);
        }
        list
    }

    fn letters(&mut self, value: &Spanned<DeValue<'_>>) {
        const LEADING: &str = "a line height from 0.5 to 4, times the size";
        for (key, value) in self.table(value, "type") {
            let name = key.get_ref().as_ref();
            let path = format!("type.{name}");
            match name {
                "body" => self.set.letters.body = self.families(value, &path),
                "ui" => self.set.letters.ui = self.families(value, &path),
                "code" => self.set.letters.code = self.families(value, &path),
                "strong" => {
                    let weight = integer(value.get_ref())
                        .filter(|w| (1..=1000).contains(w))
                        .and_then(|w| u16::try_from(w).ok());
                    if weight.is_none() {
                        self.invalid(value.span().start, &path, "a weight from 1 to 1000");
                    }
                    self.set.letters.strong = weight;
                }
                "leading" => {
                    for (key, value) in self.table(value, &path) {
                        let role = key.get_ref().as_ref();
                        let role_path = format!("{path}.{role}");
                        let Some(i) = ["body", "ui", "heading"].iter().position(|r| *r == role)
                        else {
                            self.unknown(key.span().start, role_path);
                            continue;
                        };
                        self.set.letters.leading[i] =
                            self.bounded(value, &role_path, 0.5..=4.0, LEADING);
                    }
                }
                _ => self.unknown(key.span().start, path),
            }
        }
    }
}

impl Layer {
    /// Whether it states anything.
    pub(crate) fn states(&self) -> bool {
        self.range.is_some()
            || self.neutrals.iter().any(Option::is_some)
            || self.hues.iter().flatten().any(Option::is_some)
    }
}

impl Set {
    /// Which families it states anything of.
    pub(crate) fn families(&self) -> crate::Families {
        let s = &self.space;
        let l = &self.letters;
        crate::Families {
            palette: self.roles.iter().any(Option::is_some)
                || self.light.states()
                || self.dark.states(),
            space: s.base.is_some() || s.radius.is_some() || s.thin.is_some() || s.thick.is_some(),
            letters: l.body.is_some()
                || l.ui.is_some()
                || l.code.is_some()
                || l.strong.is_some()
                || l.leading.iter().any(Option::is_some),
        }
    }
}
