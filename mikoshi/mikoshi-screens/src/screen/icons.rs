//! The icon that tells one kind of content from another: in a list that holds several, and where something can't be shown.

use mikoshi_domain::content::kind::Kind;
use mikoshi_domain::items::ItemType;
use native_components::glyph::octicons;
use native_surface::Segment;

/// The icon of an item of this media type, with what made it where that is known. A kind that this client doesn't know has a
/// plain file's.
pub(super) fn icon_of(made: Option<&ItemType>, media_type: &str) -> &'static [Segment] {
    if made == Some(&ItemType::Analysis) {
        return octicons::ANALYSIS;
    }
    let essence = media_type.split(';').next().unwrap_or_default();
    let essence = essence.trim().to_ascii_lowercase();
    // What these are isn't told by how they are shown.
    match essence.as_str() {
        "text/csv"
        | "application/csv"
        | "application/vnd.ms-excel"
        | "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet" => {
            return octicons::TABLE;
        }
        "image/svg+xml" => return octicons::IMAGE,
        "application/xml" | "text/xml" | "application/yaml" | "application/x-yaml"
        | "text/yaml" => return octicons::DATA,
        "application/rtf"
        | "application/msword"
        | "application/vnd.openxmlformats-officedocument.wordprocessingml.document"
        | "application/vnd.ms-powerpoint"
        | "application/vnd.openxmlformats-officedocument.presentationml.presentation"
        | "application/vnd.oasis.opendocument.text"
        | "application/epub+zip"
        | "application/onenote" => return octicons::DOCUMENT,
        "application/zip" => return octicons::ARCHIVE,
        "message/rfc822" | "application/vnd.ms-outlook" => return octicons::MAIL,
        _ => {}
    }
    match Kind::of(media_type) {
        Kind::Text | Kind::Markdown | Kind::Pdf => octicons::DOCUMENT,
        Kind::Json => octicons::DATA,
        Kind::Image => octicons::IMAGE,
        Kind::Audio => octicons::SOUND,
        Kind::Video => octicons::VIDEO,
        Kind::Closed | Kind::Unknown => octicons::FILE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_kind_has_its_icon_and_one_that_is_not_known_has_a_plain_files() {
        for (media_type, icon) in [
            ("application/pdf", octicons::DOCUMENT),
            ("text/markdown; charset=utf-8", octicons::DOCUMENT),
            ("Text/CSV", octicons::TABLE),
            ("image/jpeg", octicons::IMAGE),
            ("image/svg+xml", octicons::IMAGE),
            ("audio/wav", octicons::SOUND),
            ("video/mp4", octicons::VIDEO),
            ("application/json", octicons::DATA),
            ("application/zip", octicons::ARCHIVE),
            ("message/rfc822", octicons::MAIL),
            ("application/octet-stream", octicons::FILE),
            ("", octicons::FILE),
        ] {
            assert_eq!(icon_of(None, media_type), icon, "{media_type:?}");
            let made = Some(&ItemType::File);
            assert_eq!(icon_of(made, media_type), icon, "{media_type:?}");
        }
        let made = Some(&ItemType::Analysis);
        assert_eq!(icon_of(made, "text/markdown"), octicons::ANALYSIS);
    }
}
