//! What content is shown as, and text made ready to show. What comes in is untrusted: a name and a media type
//! only choose how to look at it, and nothing here grows past a limit.

use serde::de::IgnoredAny;
use std::fmt;

/// The deepest nesting that is indented.
const DEEPEST: usize = 128;

/// What something is shown as.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    /// Text as it is.
    Text,
    /// JSON, which [`format_json`] lays out.
    Json,
    /// Markdown.
    Markdown,
    /// A picture.
    Image,
    /// A PDF.
    Pdf,
    /// A recording to listen to.
    Audio,
    /// A recording to watch.
    Video,
    /// Nothing the media type tells. It may still be [text](sniff).
    Unknown,
}

impl Kind {
    /// What `media_type` says. Parameters and case don't count.
    pub fn of(media_type: &str) -> Self {
        let essence = media_type.split(';').next().unwrap_or_default();
        let essence = essence.trim().to_ascii_lowercase();
        let (family, name) = essence.split_once('/').unwrap_or((&essence, ""));
        let suffix = name.rsplit_once('+').map(|(_, suffix)| suffix);
        match (family, name) {
            ("text", "markdown") => Self::Markdown,
            ("application", "json") => Self::Json,
            ("application", "pdf") => Self::Pdf,
            // A picture made of XML can hold scripts and links, so it is read as the text it is.
            ("image", "svg+xml") => Self::Text,
            ("text", _) => Self::Text,
            ("image", _) => Self::Image,
            ("audio", _) => Self::Audio,
            ("video", _) => Self::Video,
            _ if suffix == Some("json") => Self::Json,
            _ if matches!(suffix, Some("xml" | "yaml")) => Self::Text,
            (
                "application",
                "xml" | "javascript" | "ecmascript" | "yaml" | "x-yaml" | "toml" | "csv"
                | "x-ndjson" | "sql" | "x-sh" | "x-shellscript",
            ) => Self::Text,
            _ => Self::Unknown,
        }
    }

    /// Whether it is shown from its text, and not by a player or a decoder.
    pub fn is_text(self) -> bool {
        matches!(self, Self::Text | Self::Json | Self::Markdown)
    }
}

/// The media type that a file's name suggests, by its ending. A service that looks at the content itself may
/// still find another.
pub fn media_type_of(name: &str) -> &'static str {
    let ending = name.rsplit_once('.').map(|(_, ending)| ending);
    match ending.unwrap_or_default().to_ascii_lowercase().as_str() {
        "txt" | "log" => "text/plain",
        "md" | "markdown" => "text/markdown",
        "csv" => "text/csv",
        "htm" | "html" => "text/html",
        "json" => "application/json",
        "xml" => "application/xml",
        "yaml" | "yml" => "application/yaml",
        "pdf" => "application/pdf",
        "rtf" => "application/rtf",
        "doc" => "application/msword",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "xls" => "application/vnd.ms-excel",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "ppt" => "application/vnd.ms-powerpoint",
        "pptx" => "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        "odt" => "application/vnd.oasis.opendocument.text",
        "epub" => "application/epub+zip",
        "zip" => "application/zip",
        "eml" => "message/rfc822",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "tif" | "tiff" => "image/tiff",
        "bmp" => "image/bmp",
        "heic" => "image/heic",
        "svg" => "image/svg+xml",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "flac" => "audio/flac",
        "ogg" | "oga" | "opus" => "audio/ogg",
        "m4a" => "audio/mp4",
        "aac" => "audio/aac",
        "mp4" | "m4v" => "video/mp4",
        "mov" => "video/quicktime",
        "mkv" => "video/x-matroska",
        "webm" => "video/webm",
        "avi" => "video/x-msvideo",
        _ => "application/octet-stream",
    }
}

/// `bytes` as text, whatever is in them: each piece that isn't UTF-8 shows as a replacement character. With
/// more to follow, a character cut at their end is left out.
pub fn decode(bytes: &[u8], is_whole: bool) -> String {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    let bytes = if is_whole { bytes } else { uncut(bytes) };
    String::from_utf8_lossy(bytes).into_owned()
}

/// `bytes` as text when they look like it, for content whose media type doesn't say: UTF-8, with no control
/// characters but those that lay out text.
pub fn sniff(bytes: &[u8], is_whole: bool) -> Option<String> {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    let bytes = if is_whole { bytes } else { uncut(bytes) };
    let text = std::str::from_utf8(bytes).ok()?;
    let is_text =
        |it: char| !it.is_control() || matches!(it, '\t' | '\n' | '\r' | '\u{c}' | '\u{80}'..);
    text.chars().all(is_text).then(|| text.to_owned())
}

/// `bytes` without a character that they begin and don't end.
fn uncut(bytes: &[u8]) -> &[u8] {
    let is_cut = |at: usize| {
        let rest = std::str::from_utf8(&bytes[at..]);
        bytes[at] >= 0xC0 && rest.is_err_and(|error| error.error_len().is_none())
    };
    let tail = bytes.len().saturating_sub(3)..bytes.len();
    tail.rev()
        .find(|&at| is_cut(at))
        .map_or(bytes, |at| &bytes[..at])
}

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
