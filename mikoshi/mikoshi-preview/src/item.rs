//! An item of the made-up service's, by what is in it.

use mikoshi_domain::content::{Preview, Text};
use mikoshi_domain::items::ItemDetail;
use mikoshi_fixture::answers::item;
use mikoshi_state::location::Location;
use native_core::content::{Kind, format_json};

const ID: &str = "00000000-0000-0000-0001-000000000001";
const MARKDOWN: &str = "# What the warehouse keeps\n\nA **contract** and its [terms](https://example.com/terms), \
     as of 1900:\n\n1. Grain\n2. Timber\n\n| Year | Goods | Weight |\n| --- | --- | ---: |\n| 1900 | Grain | 12 t |\n\
     | 1901 | Timber | 140 t |\n\n```\nkeep(grain)\n```\n";
const JSON: &str = r#"{"title":"Waybill","terms":{"until":1901,"goods":["grain","timber"],"signed":true},"purpose":"What the warehouse keeps for each of its owners, for as long as one pays for it, and no longer."}"#;
/// 2 by 1 pixels.
const DOT: &[u8] = &[
    0x47, 0x49, 0x46, 0x38, 0x39, 0x61, 2, 0, 1, 0, 0x80, 0, 0, 0, 0, 0, 255, 255, 255, 0x2c, 0, 0,
    0, 0, 2, 0, 1, 0, 0, 2, 2, 0x44, 0x0a, 0, 0x3b,
];

/// What is in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Held {
    Markdown,
    Json,
    Picture,
    /// What this client can't show.
    Unshown,
    /// The service hasn't said yet.
    Unread,
}

impl Held {
    /// Where it is, in the context of the made-up conversation.
    pub fn location() -> Option<Location> {
        let context = crate::contexts::name_of(crate::session::IN)?;
        let item = ID.parse().ok()?;
        Some(Location::Item { context, item })
    }

    /// What its own read gives.
    pub fn detail(self) -> Option<ItemDetail> {
        let (name, media) = match self {
            Self::Markdown | Self::Unread => ("keeping.md", "text/markdown"),
            Self::Json => ("waybill-of-the-harbor-warehouse.json", "application/json"),
            Self::Picture => ("harbor.gif", "image/gif"),
            Self::Unshown => ("goods.xlsx", "application/vnd.ms-excel"),
        };
        serde_json::from_str(&item(ID, name).replace("application/pdf", media)).ok()
    }

    /// What is in it, ready to show, once it is read.
    pub fn preview(self) -> Option<Preview> {
        let text = |kind, text| {
            Preview::Text(Text {
                kind,
                text,
                is_whole: true,
                note: None,
            })
        };
        Some(match self {
            Self::Markdown => text(Kind::Markdown, MARKDOWN.to_owned()),
            Self::Json => text(Kind::Json, format_json(JSON).ok()?),
            Self::Picture => Preview::Picture(native_picture::read(DOT).ok()?),
            Self::Unshown => Preview::Unshown(None),
            Self::Unread => return None,
        })
    }
}

/// The longest texts there can be: stress tests (STANDARDS C10), run in release by `mise run stress`.
#[cfg(test)]
mod stress {
    use super::{Held, Kind, Preview, Text, format_json};
    use crate::client::{Client, Open, Options, shipped};
    use mikoshi_domain::content::TEXT_LIMIT;
    use native_toolkit::contract::{Driver, Watched};
    use native_toolkit::{Budget, Point, Wheel};
    use std::time::{Duration, Instant};

    on_each_backend!(
        #[ignore = "a measure, in release"]
        the_longest_text_opens_before_a_person_notices,
    );

    /// Within this what follows a click is felt to follow at once (Nielsen, "Usability Engineering", 1993).
    const NOTICED: Duration = Duration::from_millis(100);

    /// This again and again, as much of it as is ever shown.
    fn filled(with: &str) -> String {
        with.repeat(TEXT_LIMIT / with.len())
    }

    /// As long as a text may be, it opens within [`NOTICED`], and each frame after that has the 16.7 ms of one, with a tool
    /// listening. Whatever else the machine does only adds to them, so each is of the best of five runs.
    fn the_longest_text_opens_before_a_person_notices<D: Driver<Client>>() {
        let deep = format!("{}1{}", "{\"a\":[".repeat(50), "]}".repeat(50));
        let one = format_json(&deep).unwrap_or_default();
        let head = "| a | b | c | d |\n|---|---|---|---|\n";
        for (what, kind, text) in [
            ("one long line", Kind::Text, filled("a word and ")),
            ("many short lines", Kind::Text, filled("a line\n")),
            ("deep JSON", Kind::Json, filled(&(one + ",\n"))),
            (
                "a table",
                Kind::Markdown,
                head.to_owned() + &filled("| 1 | 2 | 3 | 4 |\n"),
            ),
            (
                "a table of words",
                Kind::Markdown,
                head.to_owned() + &filled("| some words | of a cell | that wrap on | a phone |\n"),
            ),
            ("a paragraph", Kind::Markdown, filled("a word and ")),
            (
                "a block of code",
                Kind::Markdown,
                format!("```\n{}```\n", filled("a line\n")),
            ),
            (
                "many paragraphs",
                Kind::Markdown,
                filled("a *word* and\n\n"),
            ),
        ] {
            for width in [1280.0, 390.0] {
                let mut five: Vec<_> = (0..5).map(|_| opened::<D>(width, kind, &text)).collect();
                five.sort_by_key(|(first, _)| *first);
                let (first, [after, scrolling]) = five[0];
                eprintln!("{what} at {width}: {first:?}, then {after:?}, scrolling {scrolling:?}");
                assert!(first < NOTICED, "{what} at {width}: {first:?}");
                assert!(after.max(scrolling) < Duration::from_micros(16_700));
            }
        }
    }

    /// Opens a text in a window that rests, and returns what the first frame of it took, and what the worst of the next
    /// did, while it rests and then as it scrolls.
    fn opened<D: Driver<Client>>(width: f32, kind: Kind, text: &str) -> (Duration, [Duration; 2]) {
        let options = Options {
            open: Open::Item(Held::Unread),
            is_wide: width > 700.0,
            ..Options::default()
        };
        let app = Watched::new(Client::new(options, shipped(), "none"));
        let mut window = D::open((width, 720.0), app);
        window.set_budget(Budget::default());
        window.frame();
        window.rest();
        window.point(Point::new(width * 0.7, 600.0));
        window.frame();
        let content = Preview::Text(Text {
            kind,
            text: text.to_owned(),
            is_whole: false,
            note: None,
        });
        window.app_mut().app.give(content);
        let mut frame = |wheel: f32| {
            if wheel < 0.0 {
                window.wheel(Wheel {
                    points: wheel,
                    ..Wheel::default()
                });
            }
            let began = Instant::now();
            window.frame();
            began.elapsed()
        };
        let first = frame(0.0);
        let mut worst = |wheel| (0..60).map(|_| frame(wheel)).max().unwrap_or_default();
        (first, [worst(0.0), worst(-300.0)])
    }
}
