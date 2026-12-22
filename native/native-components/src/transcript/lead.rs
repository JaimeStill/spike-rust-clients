//! Which links of a conversation can be followed, and where they lead. The transcript asks here for each thing it does
//! with a link: draws it, tells a tool of it, gives it a control, and shows where it leads. A link that can't be
//! followed is its words, as text, as markdown-it's `validateLink` leaves one.

use native_markdown::{Link, Text};
use native_toolkit::WebAddress;
use std::ops::Range;

/// The longest place of the app's own that a link leads to, in bytes, so that it is shown whole.
const LONGEST: usize = 200;

/// Where a link leads, as a person and a tool are told it.
pub struct Lead {
    /// The whole of it.
    pub url: String,
    /// What is shown of it.
    pub shown: String,
    /// What the app says it leads to, in place of the address.
    pub about: Option<String>,
}

/// Where a link with these words leads: to a page of the web, whose address the toolkit reads, or to a place of the
/// app's own, which is a path in plain ASCII. It leads nowhere where its words name another address. Of a place of its
/// own the app may say what is there, `about`; a page of the web is always told by its address.
pub fn lead(words: &str, target: &str, about: Option<&str>) -> Option<Lead> {
    if let Some(page) = WebAddress::read(target) {
        return page.fits(words).then(|| Lead {
            url: page.as_str().to_owned(),
            shown: page.shown(),
            about: None,
        });
    }
    let is_plain = |letter: u8| letter.is_ascii_graphic() && letter != b'\\';
    let is_own = target.starts_with('/')
        && !target.starts_with("//")
        && target.len() <= LONGEST
        && target.bytes().all(is_plain)
        && !words.contains("://");
    is_own.then(|| Lead {
        url: target.to_owned(),
        shown: about.unwrap_or(target).to_owned(),
        about: about.map(str::to_owned),
    })
}

/// The links in a text that can be followed: where each is, where it leads, and where it stands in the source.
pub fn leads(text: &Text) -> Vec<(Range<usize>, Lead, usize)> {
    let mut links: Vec<(Range<usize>, &Link)> = Vec::new();
    for (range, look) in text.spans() {
        let Some(link) = &look.link else {
            continue;
        };
        match links.last_mut() {
            Some((whole, last)) if last.source == link.source => whole.end = range.end,
            _ => links.push((range.clone(), link)),
        }
    }
    let links = links.into_iter();
    let found = links.filter_map(|(range, link)| {
        let lead = lead(
            &text.as_str()[range.clone()],
            &link.target,
            link.about.as_deref(),
        )?;
        Some((range, lead, link.source))
    });
    found.collect()
}
