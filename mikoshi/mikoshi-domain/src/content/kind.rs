//! What content is shown as, by its media type, its name, or the bytes themselves. What comes in is untrusted: a name
//! and a media type only choose how to look at it.

/// What something is shown as.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    /// Text as it is.
    Text,
    /// JSON, which [`format_json`](super::json::format_json) lays out.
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
