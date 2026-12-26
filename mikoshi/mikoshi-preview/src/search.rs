//! What a search of the made-up service finds, by how it went.

use crate::contexts::name_of;
use crate::session::IN;
use mikoshi_domain::error::Error;
use mikoshi_domain::filter::Condition;
use mikoshi_domain::occurrence::SourceKind;
use mikoshi_domain::search::{
    Conditions, Match, Matches, Query, Reason, SEARCH_FIELDS, Search, Semantic,
};
use mikoshi_state::location::{Location, Terms};
use mikoshi_state::request::{Answer, Found};

/// How a search went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Went {
    /// It wasn't asked yet.
    Unasked,
    /// It found these texts.
    Found(Texts),
    /// It found nothing.
    Nothing,
    /// The service refused a filter.
    Refused,
    /// The service hasn't answered yet.
    Reading,
}

/// Which texts it found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Texts {
    /// A dozen, by words alone, with one that has no name and one that can't be read.
    Dozen,
    /// One, in a Word document.
    Passage,
    /// One, in what the service keeps about a file that nobody could read.
    Record,
    /// As many as show, each as long as a part of a text that shows.
    Most,
}

/// A name, and what is found of its text.
const TEXTS: [(&str, &str); 6] = [
    (
        "ghost-tape-no-10.ogg",
        "file name: ghost-tape-no-10.ogg size: 3228201 bytes kind: ogg route: audio",
    ),
    (
        "keeping.md",
        "\u{2026}the reserves were moved before the \u{2018}ghost fleet\u{2019} left the harbor, and Ghost stories with it\u{2026}",
    ),
    (
        "Lagervereinbarungen-und-Zusatzvereinbarungen-f\u{fc}r-Gefahrgut-im-Nordhafen.pdf",
        "CreationDate: 1900-04-01T16:08:57 ModDate: 1901-05-12T09:05:50",
    ),
    (
        "\u{6771}\u{4eac}\u{5009}\u{5eab}\u{3068}\u{306e}\u{5951}\u{7d04}.pdf",
        "\u{5009}\u{5eab}\u{306e} ghost \u{306f}\u{8ab0}\u{3082}\u{898b}\u{3066}\u{3044}\u{306a}\u{3044}",
    ),
    (
        "Gh\u{f4}st of the caf\u{e9}.txt",
        "a ghost at the caf\u{e9}, and a gh\u{f4}st, whose accent makes it another word",
    ),
    (
        "haunt.rs",
        "fn haunt(ghost: &Ghost) -> Result<(), Exorcised> { ghost.rattle(CHAINS)?; Ok(()) }",
    ),
];

/// What is found of a file that this client can't show.
const PASSAGE: (&str, &str) = (
    "harbor-plan.docx",
    "A loaded barge needs 3.2 m of water over the sill, which the harbor has for about two hours on either side of high \
     tide. The depth at the north quay is 4.1 m, so a barge waits there\u{2026}",
);

/// What is found of a file by its record, as the service writes that.
const RECORD: (&str, &str) = (
    "crane-log.dat",
    "file name: crane-log.dat type: application/octet-stream size: 3000 route: unrouted",
);

impl Went {
    /// Where it was asked, in the context of the made-up conversation.
    pub fn location(self) -> Option<Location> {
        let filters: &[(&str, &str)] = match self {
            Self::Refused => &[("route[in]", "document,by-the-moon"), ("kind[eq]", "pdf")],
            Self::Found(Texts::Dozen) => &[
                ("route[in]", "document,audio"),
                ("created_at[ge]", "2026-01-01T05:00:00Z"),
            ],
            _ => &[],
        };
        let filters = filters
            .iter()
            .map(|(name, text)| Condition::from_param(SEARCH_FIELDS, name, text));
        let conditions = Conditions::new(filters.collect::<Result<_, _>>().ok()?).ok()?;
        let query = match self {
            Self::Unasked => None,
            Self::Found(Texts::Passage) => Some(Query::new("barge").ok()?),
            Self::Found(Texts::Record) => Some(Query::new("crane").ok()?),
            _ => Some(Query::new("ghost").ok()?),
        };
        Some(Location::Search {
            context: name_of(IN)?,
            terms: Terms { query, conditions },
        })
    }

    /// What the service says to it, or nothing while it doesn't.
    pub fn answer(self, search: &Search) -> Option<Answer> {
        let (count, semantic) = match self {
            Self::Unasked | Self::Reading => return None,
            Self::Refused => {
                let detail = "query route[in]: there is no route \"by-the-moon\"".to_owned();
                let refused = vec![0];
                return Some(Answer::Search(Err(Error::Conditions { refused, detail })));
            }
            Self::Nothing => (0, Semantic::Ran),
            Self::Found(Texts::Dozen) => (12, Semantic::LexicalOnly(Reason::EndpointUnreachable)),
            Self::Found(Texts::Passage | Texts::Record) => (1, Semantic::Ran),
            Self::Found(Texts::Most) => (200, Semantic::Ran),
        };
        let found = (0..count).map(|at| {
            let (name, snippet) = TEXTS[at % TEXTS.len()];
            let (at, name, snippet) = match self {
                Self::Found(Texts::Passage) => (1, PASSAGE.0, PASSAGE.1),
                Self::Found(Texts::Record) => (1, RECORD.0, RECORD.1),
                _ => (at, name, snippet),
            };
            let snippet = match self {
                Self::Found(Texts::Most) => {
                    let whole = [snippet; 4].join(" ");
                    whole.chars().take(200).collect()
                }
                _ => snippet.to_owned(),
            };
            Some(Match {
                item: format!("00000000-0000-0000-0001-{at:012}").parse().ok()?,
                name: (at != 6).then(|| name.to_owned()),
                text_sha256: format!("{at:064x}").parse().ok()?,
                snippet,
                source: match self {
                    Self::Found(Texts::Record) => SourceKind::Metadata,
                    _ => SourceKind::Output,
                },
            })
        });
        Some(Answer::Search(Ok(Found {
            query: search.query.clone(),
            matches: Matches {
                found: found.collect::<Option<_>>()?,
                total: if count == 200 { 312 } else { count },
                unreadable: Vec::new(),
            },
            semantic,
        })))
    }
}
