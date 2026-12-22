//! Which links of a conversation can be followed, and where they lead. The transcript asks here for each thing it does
//! with a link: draws it, tells a tool of it, gives it a control, and shows where it leads. A link that can't be
//! followed is its words, as text, as markdown-it's `validateLink` leaves one.

use native_markdown::Text;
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
}

/// Where a link with these words leads: to a page of the web, whose address the toolkit reads, or to a place of the
/// app's own, which is a path in plain ASCII. It leads nowhere where its words name another address.
pub fn lead(words: &str, target: &str) -> Option<Lead> {
    if let Some(page) = WebAddress::read(target) {
        return page.fits(words).then(|| Lead {
            url: page.as_str().to_owned(),
            shown: page.shown(),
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
        shown: target.to_owned(),
    })
}

/// The links in a text that can be followed: where each is, where it leads, and where it stands in the source.
pub fn leads(text: &Text) -> Vec<(Range<usize>, Lead, usize)> {
    let mut links: Vec<(Range<usize>, &str, usize)> = Vec::new();
    for (range, look) in text.spans() {
        let Some(link) = &look.link else {
            continue;
        };
        match links.last_mut() {
            Some((whole, _, source)) if *source == link.source => whole.end = range.end,
            _ => links.push((range.clone(), &link.target, link.source)),
        }
    }
    let links = links.into_iter();
    let found = links.filter_map(|(range, target, source)| {
        let lead = lead(&text.as_str()[range.clone()], target)?;
        Some((range, lead, source))
    });
    found.collect()
}
