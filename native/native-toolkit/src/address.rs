//! The address of a page of the web, read from a link that anyone may have written.
//!
//! The idiom is the browser's own: the WHATWG's URL standard reads the address, and its serialization is what is shown and
//! opened, so the two can't differ. That is ASCII throughout: a host as IDNA writes it, `xn--` and all, and any other
//! letter percent-encoded, so that nothing in it looks like another letter, hides, or turns the reading direction.
//! Three things are ours, since a browser lets through what only a person is misled by: what the standard mends or
//! takes for a mistake at the host is refused, the lengths have limits, and words that name another address are told
//! ([`WebAddress::fits`]).
//!
//! What guards a person is that the true address shows, whole up to its host, while the pointer or the keyboard is on a
//! link (a tap shows nothing first yet). The check of a link's words is a help beside that and not the guard: it reads
//! the addresses that words write out, and words can mislead in ways that no check reads, by a site's name alone or by
//! letters that look like others.

use icu_properties::CodePointMapData;
use icu_properties::props::GeneralCategory;
use std::cell::Cell;
use url::{Position, SyntaxViolation, Url};

/// The longest address read, in bytes: what RFC 9110 (section 4.1) asks everyone to support at the least.
const LONGEST: usize = 8000;

/// The longest host: DNS has room for no longer name.
const LONGEST_HOST: usize = 253;

/// How much of an address is shown, where its host takes no more.
const SHOWN: usize = 200;

/// The address of a page of the web, by `http` or `https`. A backend opens nothing else, so that no link in what a
/// person reads can start a program of the system's or open a file, whoever wrote it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WebAddress(Url);

impl WebAddress {
    /// The address a link leads to, where it is one that a person can be shown for what it is. It isn't with a user's
    /// name before its host, a backslash, a control or format character, a host of over 253 letters, or over 8,000
    /// bytes in all.
    pub fn read(target: &str) -> Option<Self> {
        if target.len() > LONGEST || target.contains(is_misleading) {
            return None;
        }
        let is_mended = Cell::new(false);
        let note = |what| {
            let is_harmless = matches!(
                what,
                SyntaxViolation::NonUrlCodePoint | SyntaxViolation::PercentDecode
            );
            is_mended.set(is_mended.get() || !is_harmless);
        };
        let options = Url::options().syntax_violation_callback(Some(&note));
        let url = options.parse(target).ok()?;
        let is_web = matches!(url.scheme(), "http" | "https");
        let has_room = url.as_str().len() <= LONGEST && url.host_str()?.len() <= LONGEST_HOST;
        (is_web && has_room && !is_mended.get()).then_some(Self(url))
    }

    /// The whole address, as it is opened.
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }

    /// The address as a person is shown it: up to its host always, and as much of the rest as makes 200 letters. A `…`
    /// stands for what is left out, which no address holds itself.
    pub fn shown(&self) -> String {
        let whole = self.as_str();
        // With the slash after the host, which shows that it ends there.
        let host = self.0[..Position::BeforePath].len() + 1;
        match whole.get(..SHOWN.max(host)) {
            Some(start) if start.len() < whole.len() => format!("{start}…"),
            _ => whole.to_owned(),
        }
    }

    /// Its host, without a leading `www.`.
    fn site(&self) -> Option<&str> {
        let host = self.0.host_str()?;
        Some(host.strip_prefix("www.").unwrap_or(host))
    }

    /// Whether a link's words can stand for this address, which is a help and not the guard: they name no address of another host's, nor one that can't
    /// be read. A leading `www.` makes no other host, since a site is commonly reached with it and without.
    pub fn fits(&self, words: &str) -> bool {
        let mut named = words.split_whitespace().filter_map(named);
        named.all(|it| it.is_some_and(|it| it.site() == self.site()))
    }
}

/// Whether a letter in an address makes it read as another: the backslash, which a browser takes for a slash, and what
/// can't be seen.
fn is_misleading(letter: char) -> bool {
    let is_format =
        || CodePointMapData::<GeneralCategory>::new().get(letter) == GeneralCategory::Format;
    letter == '\\' || letter.is_control() || is_format()
}

/// The address that a word names, if it names one: `None` within where that can't be read.
fn named(word: &str) -> Option<Option<WebAddress>> {
    let word = word.trim_end_matches(|it: char| !it.is_alphanumeric() && !"/]".contains(it));
    let start = word.trim_start_matches(|it: char| !it.is_alphanumeric());
    let is_www = start
        .get(..4)
        .is_some_and(|it| it.eq_ignore_ascii_case("www."));
    let host = word.split_once("://").map(|(_, rest)| rest);
    let host = host.or(is_www.then_some(start))?;
    Some(WebAddress::read(&format!("https://{host}")))
}
