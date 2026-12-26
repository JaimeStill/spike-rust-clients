//! What content is shown as, by its media type, its name, or the bytes themselves. What comes in is untrusted: a name
//! and a media type only choose how to look at it.

use crate::hidden::marked_strictly;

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
    /// Known by its media type to be no text, and nothing that this client shows: an office document, an archive.
    Closed,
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
            ("application", name) if is_closed(name) => Self::Closed,
            _ => Self::Unknown,
        }
    }

    /// Whether it is shown from its text, and not by a player or a decoder.
    pub fn is_text(self) -> bool {
        matches!(self, Self::Text | Self::Json | Self::Markdown)
    }
}

/// Whether what `application/` is followed by names a kind whose bytes are no text. One that isn't here is looked into,
/// as `vnd.ms-excel` is, since a CSV can come under that name.
fn is_closed(name: &str) -> bool {
    let is_office = name.starts_with("vnd.openxmlformats-officedocument.")
        || name.starts_with("vnd.oasis.opendocument.") && !name.ends_with("-flat-xml");
    is_office
        || matches!(
            name,
            "msword"
                | "vnd.ms-powerpoint"
                | "vnd.ms-outlook"
                | "vnd.ms-outlook-pst"
                | "onenote"
                | "epub+zip"
                | "zip"
        )
}

/// How much of a media type shows that there are no words for, in letters: one can be as long as whoever sent it likes. The
/// longest of an office document has 73.
const SHOWN: usize = 80;

/// What one file of this media type is called: in words, or else as it was sent, on one line, cut where it is long and with
/// what is hidden in it [marked](crate::hidden).
pub fn name_of(media_type: &str) -> String {
    if let Some(called) = Called::of(media_type) {
        return called.one.to_owned();
    }
    let mut letters = media_type.chars();
    let shown: String = letters.by_ref().take(SHOWN).collect();
    let more = if letters.next().is_some() {
        "\u{2026}"
    } else {
        ""
    };
    format!("{}{more}", marked_strictly(&shown))
}

/// What files of a media type are called.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Called {
    /// One of them: "Word document".
    pub one: &'static str,
    /// All of them, as a sentence begins with it: "Word documents".
    pub many: &'static str,
    /// Programs that open them, where most people know some: "LibreOffice or Word".
    pub opened_by: Option<&'static str>,
}

impl Called {
    /// What files of this media type are called, where this client has words for them. Parameters and case don't count.
    pub fn of(media_type: &str) -> Option<Self> {
        let essence = media_type.split(';').next().unwrap_or_default();
        let essence = essence.trim().to_ascii_lowercase();
        let (one, many, opened_by) = match essence.as_str() {
            "text/plain" => ("Plain text", "Plain texts", None),
            "text/markdown" => ("Markdown text", "Markdown texts", None),
            "text/csv" => ("CSV table", "CSV tables", None),
            "text/html" => ("Web page", "Web pages", None),
            "application/json" => ("JSON file", "JSON files", None),
            "application/xml" | "text/xml" => ("XML file", "XML files", None),
            "application/yaml" | "application/x-yaml" | "text/yaml" => {
                ("YAML file", "YAML files", None)
            }
            "application/pdf" => ("PDF document", "PDF documents", None),
            "application/rtf" | "text/rtf" => {
                ("RTF document", "RTF documents", Some("LibreOffice or Word"))
            }
            "application/msword"
            | "application/vnd.openxmlformats-officedocument.wordprocessingml.document" => (
                "Word document",
                "Word documents",
                Some("LibreOffice or Word"),
            ),
            "application/vnd.ms-excel"
            | "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet" => (
                "Excel spreadsheet",
                "Excel spreadsheets",
                Some("LibreOffice or Excel"),
            ),
            "application/vnd.ms-powerpoint"
            | "application/vnd.openxmlformats-officedocument.presentationml.presentation" => (
                "PowerPoint presentation",
                "PowerPoint presentations",
                Some("LibreOffice or PowerPoint"),
            ),
            "application/vnd.oasis.opendocument.text" => (
                "OpenDocument text",
                "OpenDocument texts",
                Some("LibreOffice or Word"),
            ),
            "application/vnd.ms-outlook" => {
                ("Outlook message", "Outlook messages", Some("Outlook"))
            }
            "application/vnd.ms-outlook-pst" => {
                ("Outlook data file", "Outlook data files", Some("Outlook"))
            }
            "application/onenote" => ("OneNote section", "OneNote sections", Some("OneNote")),
            "application/epub+zip" => ("EPUB book", "EPUB books", None),
            "application/zip" => ("ZIP archive", "ZIP archives", None),
            "message/rfc822" => ("Email message", "Email messages", None),
            "image/png" => ("PNG picture", "PNG pictures", None),
            "image/jpeg" => ("JPEG picture", "JPEG pictures", None),
            "image/gif" => ("GIF picture", "GIF pictures", None),
            "image/webp" => ("WebP picture", "WebP pictures", None),
            "image/tiff" => ("TIFF picture", "TIFF pictures", None),
            "image/bmp" => ("BMP picture", "BMP pictures", None),
            "image/heic" | "image/heif" => ("HEIC picture", "HEIC pictures", None),
            "image/svg+xml" => ("SVG picture", "SVG pictures", None),
            "audio/mpeg" => ("MP3 recording", "MP3 recordings", None),
            "audio/wav" => ("WAV recording", "WAV recordings", None),
            "audio/flac" => ("FLAC recording", "FLAC recordings", None),
            "audio/ogg" => ("Ogg recording", "Ogg recordings", None),
            "audio/mp4" => ("M4A recording", "M4A recordings", None),
            "audio/aac" => ("AAC recording", "AAC recordings", None),
            "video/mp4" => ("MP4 video", "MP4 videos", None),
            "video/quicktime" => ("QuickTime video", "QuickTime videos", None),
            "video/x-matroska" => ("Matroska video", "Matroska videos", None),
            "video/webm" => ("WebM video", "WebM videos", None),
            "video/x-msvideo" => ("AVI video", "AVI videos", None),
            _ => return None,
        };
        Some(Self {
            one,
            many,
            opened_by,
        })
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
