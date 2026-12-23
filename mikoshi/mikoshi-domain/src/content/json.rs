//! JSON laid out to be read, all of it or its beginning. What comes in is untrusted, and nothing here grows past a limit.

use std::fmt;

use serde::de::IgnoredAny;

/// The deepest nesting that is indented.
const DEEPEST: usize = 128;

/// Why JSON isn't laid out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unlaid {
    /// It isn't JSON, for this reason.
    Invalid(String),
    /// It would grow past what is laid out.
    TooLong,
    /// It is nested deeper than is laid out.
    TooDeep,
}

impl fmt::Display for Unlaid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(why) => write!(f, "It isn't JSON: {why}."),
            Self::TooLong => f.write_str("Laid out, it would be longer than a text may be here."),
            Self::TooDeep => write!(f, "It is nested deeper than {DEEPEST} levels."),
        }
    }
}

/// `json` laid out two spaces a level, with every member in its order and every number as it was written, or
/// why it isn't. It grows to `most` bytes.
pub fn format_json(json: &str, most: usize) -> Result<String, Unlaid> {
    serde_json::from_str::<IgnoredAny>(json).map_err(|error| Unlaid::Invalid(error.to_string()))?;
    let laid = lay_out(json, most)?;
    if laid.read < json.len() {
        return Err(Unlaid::TooLong);
    }
    Ok(laid.text)
}

/// The beginning of a longer JSON text, laid out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Start {
    /// What it reads as, to the end of a line where one ends in its second half.
    pub text: String,
    /// How much of the source that is.
    pub read: usize,
    is_line: bool,
}

/// Lays out the beginning of JSON that goes on after `json`, to `most` bytes: what [`format_json`] makes of all of it
/// starts with this, so nothing moves when the rest comes. Where the beginning can't be of any JSON, it says why.
pub fn format_json_start(json: &str, most: usize) -> Result<Start, Unlaid> {
    let wrong = |json: &str| {
        let read = serde_json::from_str::<IgnoredAny>(json);
        read.err().filter(|error| !error.is_eof())
    };
    // A number that is cut in two, as `1.` is, may still become one.
    if let Some(error) = wrong(json)
        && wrong(&format!("{json}0")).is_some()
    {
        return Err(Unlaid::Invalid(error.to_string()));
    }
    let LaidOut {
        mut text,
        read,
        line,
    } = lay_out(json, most)?;
    // What stands after the end of the last line may be nothing yet, or its indentation alone.
    let line = line.filter(|(end, _)| *end > most / 2 || text[*end..].trim_start().is_empty());
    let Some((end, next)) = line else {
        return Ok(Start {
            text,
            read,
            is_line: false,
        });
    };
    text.truncate(end);
    Ok(Start {
        text,
        read: next,
        is_line: true,
    })
}

impl Start {
    /// This with the rest of its `source` as that was sent, where all of it can't be laid out.
    pub fn with_rest(self, source: &str) -> String {
        let rest = &source[self.read..];
        if self.is_line {
            self.text + "\n" + rest.trim_ascii_start()
        } else {
            self.text + rest
        }
    }
}

/// JSON as far as it was laid out.
struct LaidOut {
    text: String,
    /// How much of the source that is.
    read: usize,
    /// Where its last line that ended does so, and the source goes on after it.
    line: Option<(usize, usize)>,
}

/// Lays out tokens until there are no more, or `most` bytes are full. It takes them for JSON's.
fn lay_out(json: &str, most: usize) -> Result<LaidOut, Unlaid> {
    let mut text = String::with_capacity(json.len().min(most));
    let mut last = None;
    let mut depth = 0;
    let mut in_string = false;
    let mut is_escaped = false;
    let mut tokens = json.char_indices().peekable();
    let mut line = |text: &mut String, depth: usize, next: usize| {
        last = Some((text.len(), next));
        text.push('\n');
        text.extend(std::iter::repeat_n("  ", depth));
    };
    while let Some((at, character)) = tokens.next() {
        let next = at + character.len_utf8();
        let is_space = !in_string && matches!(character, ' ' | '\t' | '\r' | '\n');
        if !is_space && text.len() + character.len_utf8() > most {
            return Ok(LaidOut {
                text,
                read: at,
                line: last,
            });
        }
        if in_string {
            text.push(character);
            in_string = is_escaped || character != '"';
            is_escaped = !is_escaped && character == '\\';
            continue;
        }
        match character {
            _ if is_space => {}
            '{' | '[' => {
                text.push(character);
                while tokens
                    .next_if(|(_, next)| next.is_ascii_whitespace())
                    .is_some()
                {}
                match tokens.peek() {
                    // What comes next would say whether a line ends here.
                    None => break,
                    Some((_, end @ ('}' | ']'))) => {
                        text.push(*end);
                        tokens.next();
                        continue;
                    }
                    Some(_) => {}
                }
                depth += 1;
                if depth > DEEPEST {
                    return Err(Unlaid::TooDeep);
                }
                line(&mut text, depth, next);
            }
            '}' | ']' => {
                depth = depth.saturating_sub(1);
                line(&mut text, depth, at);
                text.push(character);
            }
            ',' => {
                text.push(',');
                line(&mut text, depth, next);
            }
            ':' => text.push_str(": "),
            _ => {
                in_string = character == '"';
                text.push(character);
            }
        }
    }
    Ok(LaidOut {
        text,
        read: json.len(),
        line: last,
    })
}
