//! Which links of a conversation can be followed, and where they lead. The transcript asks here for each thing it does
//! with a link: draws it, tells a tool of it, gives it a control, and shows where it leads. What the control sends
//! carries the answer, so the app that opens it asks nothing again. A link that can't be
//! followed is its words, as text, as markdown-it's `validateLink` leaves one.

use native_markdown::{Link, Text};
use native_toolkit::WebAddress;
use std::ops::Range;

/// The longest place of the app's own that a link leads to, in bytes, so that it is shown whole.
const LONGEST: usize = 200;

/// Where a link leads that can be followed, as a person and a tool are told it and as it is opened. Only the transcript
/// makes one, so whoever is asked to open it has nothing left to check.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lead {
    to: To,
    about: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum To {
    Page(WebAddress),
    Own(String),
}

/// What is at the end of a link.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Destination<'a> {
    /// A page of the web.
    Page(&'a WebAddress),
    /// A place of the app's own, by its path.
    Own(&'a str),
}

impl Lead {
    /// Where it leads.
    pub fn to(&self) -> Destination<'_> {
        match &self.to {
            To::Page(page) => Destination::Page(page),
            To::Own(path) => Destination::Own(path),
        }
    }

    /// The whole address.
    pub fn url(&self) -> &str {
        match &self.to {
            To::Page(page) => page.as_str(),
            To::Own(path) => path,
        }
    }

    /// What is shown of it.
    pub(super) fn shown(&self) -> String {
        match (&self.to, &self.about) {
            (To::Page(page), _) => page.shown(),
            (To::Own(_), Some(about)) => about.clone(),
            (To::Own(path), None) => path.clone(),
        }
    }

    /// What the app says it leads to, in place of the address.
    pub(super) fn about(&self) -> Option<&str> {
        self.about.as_deref()
    }
}

/// Where a link with these words leads: to a page of the web, whose address the toolkit reads, or to a place of the
/// app's own, which is a path in plain ASCII. It leads nowhere where its words name another address. Of a place of its
/// own the app may say what is there, `about`; a page of the web is always told by its address.
pub fn lead(words: &str, target: &str, about: Option<&str>) -> Option<Lead> {
    if let Some(page) = WebAddress::read(target) {
        return page.fits(words).then_some(Lead {
            to: To::Page(page),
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
        to: To::Own(target.to_owned()),
        about: about.map(str::to_owned),
    })
}

/// A link in a text that can be followed, or as much of one as is in it.
pub struct Led {
    /// Where it is.
    pub range: Range<usize>,
    pub lead: Lead,
    /// Where it stands in the source.
    pub source: usize,
    /// Its words, all of them.
    pub words: String,
    /// Whether it starts in a piece of the block before this one.
    pub is_rest: bool,
}

/// The links in a text that can be followed. One that its block is cut within is judged by all of its words.
pub fn leads(text: &Text) -> Vec<Led> {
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
        let words = link.words(&text.as_str()[range.clone()]);
        let lead = lead(words, &link.target, link.about.as_deref())?;
        Some(Led {
            range,
            lead,
            source: link.source,
            words: words.to_owned(),
            is_rest: link.cut.as_ref().is_some_and(|it| it.is_rest),
        })
    });
    found.collect()
}
