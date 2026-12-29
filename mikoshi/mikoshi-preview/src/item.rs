//! An item of the made-up service's, by what is in it.

use crate::copying::Copy;
use crate::keeping::Made;
use crate::paper::Paper;
use crate::stages::Ingest;
use crate::tape::{Reel, Tape};
use mikoshi_domain::content::json::format_json;
use mikoshi_domain::content::kind::{Kind, media_type_of};
use mikoshi_domain::content::{Part, Preview, Text};
use mikoshi_domain::items::{ItemDetail, ItemType};
use mikoshi_fixture::answers::item;
use mikoshi_state::location::Location;

const ID: &str = "00000000-0000-0000-0001-000000000001";
const MARKDOWN: &str = "# What the warehouse keeps\n\nA **contract** and its [terms](https://example.com/terms), \
     as of 1900:\n\n1. Grain\n2. Timber\n\n| Year | Goods | Weight |\n| --- | --- | ---: |\n| 1900 | Grain | 12 t |\n\
     | 1901 | Timber | 140 t |\n\n```\nkeep(grain)\n```\n";
const KEPT: &str = "Seven years for the **carrier**, from the end of the contract [h1].\n\nThe warehouse says ten [h2].\n";
const JSON: &str = r#"{"title":"Waybill","terms":{"until":1901,"goods":["grain","timber"],"signed":true},"purpose":"What the warehouse keeps for each of its owners, for as long as one pays for it, and no longer."}"#;
/// The harbor, 960 by 600 pixels, drawn for this alone in ImageMagick.
const HARBOR: &[u8] = include_bytes!("../pictures/harbor.gif");

/// What is in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Held {
    Markdown,
    Json,
    /// A long text, of which this shows.
    Long(Shows),
    Picture,
    /// A PDF, which stands like this.
    Pdf(Paper),
    /// What this client can't show.
    Unshown,
    /// A Word document, whose ingest stands like this, or is complete.
    Word(Option<Ingest>),
    /// A file of which a copy was asked for, for another program.
    Copied(Copy),
    /// A file of a kind that there are no words for.
    Strange,
    /// A sound, with which a person is this far.
    Tape(Tape),
    /// A video, whose picture is this many pixels wide and high.
    Film(Tape, (u32, u32)),
    /// The service hasn't said yet.
    Unread,
    /// A short text that the agent made, which says where it came from.
    Analysis(Made),
    /// A text whose ingest stands like this, with its details open at what happened.
    Ingest(Ingest),
    /// The first, with its details open.
    Details,
}

/// How much of a long text shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Shows {
    /// Its beginning.
    Beginning,
    /// The same, while all of it is read.
    Reading,
    /// The same, once that failed.
    Failed,
    /// The same, of one longer than shows.
    TooLong,
}

impl Held {
    /// The recording in it, where that is what it has.
    pub fn reel(self) -> Option<Reel> {
        let (tape, picture) = match self {
            Self::Tape(tape) => (tape, None),
            Self::Film(tape, size) => (tape, Some(size)),
            _ => return None,
        };
        Some(Reel { tape, picture })
    }

    /// Where it is, in the context of the made-up conversation.
    pub fn location() -> Option<Location> {
        let context = crate::contexts::name_of(crate::session::IN)?;
        let item = ID.parse().ok()?;
        Some(Location::Item { context, item })
    }

    /// What its own read gives.
    pub fn detail(self) -> Option<ItemDetail> {
        if let Self::Copied(copy) = self {
            return copy.held().detail();
        }
        let (name, media) = match self {
            Self::Markdown | Self::Details | Self::Unread | Self::Long(_) | Self::Ingest(_) => {
                ("keeping.md", "text/markdown")
            }
            Self::Json => ("waybill-of-the-harbor-warehouse.json", "application/json"),
            Self::Picture => ("harbor.gif", "image/gif"),
            Self::Pdf(_) => (
                "bill-of-lading-of-the-harbor-warehouse-1900.pdf",
                "application/pdf",
            ),
            Self::Unshown => ("goods.xlsx", "application/vnd.ms-excel"),
            Self::Word(_) => ("harbor-plan.docx", media_type_of("harbor-plan.docx")),
            Self::Copied(_) => return None,
            Self::Strange => ("crane-log.dat", "application/octet-stream"),
            Self::Tape(_) | Self::Film(..) => self.reel()?.named(),
            Self::Analysis(_) => ("Retention.md", "text/markdown"),
        };
        let own = item(ID, name).replace("application/pdf", media);
        let mut detail: ItemDetail = serde_json::from_str(&own).ok()?;
        detail.item.placements = vec![crate::contexts::name_of(crate::session::IN)?];
        match self {
            Self::Long(Shows::TooLong) => detail.item.size = 48_200_000,
            Self::Long(_) => detail.item.size = 7_400_000,
            Self::Pdf(paper) => detail.item.size = paper.size(),
            Self::Ingest(ingest) | Self::Word(Some(ingest)) => {
                detail.item.ingest = ingest.read();
            }
            Self::Tape(_) | Self::Film(..) => {
                let reel = self.reel()?;
                detail.item.duration = Some(reel.duration());
                detail.item.size = reel.size();
            }
            Self::Analysis(made) => {
                detail.item.item_type = ItemType::Analysis;
                detail.item.size = 104;
                return made.origin(detail);
            }
            _ => {}
        }
        Some(detail)
    }

    /// What is in it, ready to show, once it is read.
    pub fn preview(self) -> Option<Preview> {
        let part = match self {
            Self::Long(Shows::TooLong) => Part::TooLong,
            Self::Long(_) => Part::Beginning,
            _ => Part::Whole,
        };
        let text = |kind, text| {
            let text = Text::read(kind, text, part, None, || true);
            text.map(Preview::Text)
        };
        Some(match self {
            Self::Markdown | Self::Details | Self::Ingest(_) => {
                text(Kind::Markdown, MARKDOWN.to_owned()).ok()?
            }
            Self::Long(_) => text(Kind::Markdown, MARKDOWN.repeat(40)).ok()?,
            Self::Json => text(Kind::Json, format_json(JSON, usize::MAX).ok()?).ok()?,
            Self::Picture => Preview::Picture(native_picture::read(HARBOR).ok()?),
            Self::Pdf(paper) => return paper.preview(),
            Self::Unshown | Self::Word(_) | Self::Strange => Preview::Unshown(None),
            Self::Tape(_) | Self::Film(..) => return self.reel()?.preview(),
            Self::Copied(copy) => return copy.held().preview(),
            Self::Unread => return None,
            Self::Analysis(_) => text(Kind::Markdown, KEPT.to_owned()).ok()?,
        })
    }
}

/// Long texts: stress tests (STANDARDS C10), run in release by `mise run stress`.
#[cfg(test)]
mod stress {
    use super::{Held, Kind, Paper, Part, Preview, Text, format_json};
    use crate::client::{Client, Open, Options, shipped};
    use mikoshi_domain::content::WHOLE_BY_ITSELF;
    use native_contract::{Driver, Watched, time_limit};
    use native_interface::{Key, Modifiers};
    use native_surface::{Point, Wheel};
    use native_view::Budget;
    use std::time::{Duration, Instant};

    on_egui!(
        #[ignore = "a measure, in release"]
        the_longest_text_opens_before_a_person_notices,
        #[ignore = "a measure, in release"]
        all_of_a_long_text_scrolls_in_time,
        #[ignore = "a measure, in release"]
        ten_thousand_pages_open_and_scroll_in_time,
    );

    /// Within this what follows a click is felt to follow at once (Nielsen, "Usability Engineering", 1993).
    const NOTICED: Duration = Duration::from_millis(100);
    /// What a frame has, of sixty in a second.
    const FRAME: Duration = Duration::from_micros(16_700);

    /// Each shape that a text can have which costs in its own way, about this long.
    fn shapes(long: usize) -> Vec<(&'static str, Kind, String)> {
        let filled = |with: &str| with.repeat(long / with.len());
        let deep = format!("{}1{}", "{\"a\":[".repeat(50), "]}".repeat(50));
        let one = format_json(&deep, usize::MAX).unwrap_or_default();
        let head = "| a | b | c | d |\n|---|---|---|---|\n";
        let table = |row: &str| head.to_owned() + &filled(row);
        vec![
            ("one long line", Kind::Text, filled("a word and ")),
            ("one long word", Kind::Text, filled("aword")),
            ("many short lines", Kind::Text, filled("a line\n")),
            ("deep JSON", Kind::Json, filled(&(one + ",\n"))),
            ("a table", Kind::Markdown, table("| 1 | 2 | 3 | 4 |\n")),
            (
                "a table of words",
                Kind::Markdown,
                table("| some words | of a cell | that wrap on | a phone |\n"),
            ),
            ("a paragraph", Kind::Markdown, filled("a word and ")),
            (
                "a paragraph from the right",
                Kind::Markdown,
                filled("מילה ועוד "),
            ),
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
        ]
    }

    /// The longest that is shown by itself opens within [`NOTICED`], and each frame after that has the 16.7 ms of one, with a
    /// tool listening, and so has the one in which all of it is copied, twice over. Whatever else the machine does only adds
    /// to them, so each is of the best of five runs. It was read before, off the thread that draws.
    fn the_longest_text_opens_before_a_person_notices<D: Driver<Client>>() {
        let mut slow = Vec::new();
        for (what, kind, text) in shapes(WHOLE_BY_ITSELF as usize) {
            for width in [1280.0, 390.0] {
                let mut five: Vec<_> = (0..5)
                    .filter_map(|_| opened::<D>(width, kind, &text))
                    .collect();
                five.sort_by_key(|it| it.first);
                let best = &five[0];
                best.say(&format!("{what} at {width}"));
                let (noticed, frame) = (time_limit(NOTICED), time_limit(FRAME));
                if best.first > noticed || best.after > frame || best.copied > noticed {
                    slow.push((what, width));
                }
            }
        }
        assert!(slow.is_empty(), "too slow: {slow:?}");
    }

    /// The longest that a person can ask for, in each shape: one that would take too much memory isn't shown, and with any
    /// other each frame after the first is within that of one.
    fn all_of_a_long_text_scrolls_in_time<D: Driver<Client>>() {
        let mut slow = Vec::new();
        for (what, kind, text) in shapes(32 << 20) {
            let Some(one) = opened::<D>(1280.0, kind, &text) else {
                eprintln!("{what}: too much memory");
                continue;
            };
            one.say(what);
            if one.after > time_limit(FRAME) {
                slow.push(what);
            }
        }
        assert!(slow.is_empty(), "too slow: {slow:?}");
    }

    /// As many pages as a PDF may have open, are resized and scroll with each frame within that of one, though each has a row,
    /// and the window comes to rest within a second after the last of each.
    fn ten_thousand_pages_open_and_scroll_in_time<D: Driver<Client>>() {
        let options = Options {
            open: Open::Item(Held::Pdf(Paper::Most)),
            ..Options::default()
        };
        let app = Watched::new(Client::new(options, shipped(), "none"));
        let mut window = D::open((1280.0, 720.0), app);
        window.set_budget(Budget::default());
        let mut slow = Vec::new();
        let mut say = |what: &str, window: &mut D, wheel: f32| {
            let mut worst = Duration::ZERO;
            let mut frames = 0;
            loop {
                if wheel < 0.0 && frames < 30 {
                    window.wheel(Wheel {
                        points: wheel,
                        ..Wheel::default()
                    });
                }
                worst = worst.max(took(window));
                frames += 1;
                if (window.is_resting() && frames > 30) || frames > 90 {
                    break;
                }
            }
            eprintln!("{what}: the worst of {frames} frames took {worst:?}");
            if worst > time_limit(FRAME) || frames > 90 {
                slow.push(what.to_owned());
            }
        };
        say("opened", &mut window, 0.0);
        window.point(Point::new(900.0, 500.0));
        say("scrolled", &mut window, -900.0);
        window.resize((1000.0, 720.0));
        say("another width", &mut window, 0.0);
        assert!(slow.is_empty(), "too slow: {slow:?}");
    }

    /// How much memory this process holds, by the system's own count.
    #[cfg(target_os = "linux")]
    fn held() -> usize {
        let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
        let line = status.lines().find_map(|line| line.strip_prefix("VmRSS:"));
        let count = line.and_then(|line| line.trim().strip_suffix(" kB")?.parse::<usize>().ok());
        count.unwrap_or_default() << 10
    }

    /// The limit is of a text's weight, an estimate of what it takes with the rows of a list and all that a tool is told. In the
    /// shape that weighs the most for its length, the text and its rows take under half of it as the system counts, and
    /// leave the rest to what a tool is told. What the test's own tool keeps is taken off: with the system's library in its
    /// place, the whole process holds 1.7 times the weight (`docs/foundation-proof.md`).
    #[cfg(target_os = "linux")]
    #[test]
    #[ignore = "a measure, in release"]
    fn a_text_and_its_rows_take_under_half_of_its_weight() {
        let table = shapes(WHOLE_BY_ITSELF as usize).into_iter();
        let (_, kind, text) = table.max_by_key(|(what, ..)| *what == "a table").unwrap();
        let options = Options {
            open: Open::Item(Held::Unread),
            ..Options::default()
        };
        let app = Watched::new(Client::new(options, shipped(), "none"));
        // The other window's harness keeps a tree of its own too.
        let mut window = <native_headless::Window<_> as Driver<_>>::open((1280.0, 720.0), app);
        window.keep_no_tree();
        window.set_budget(Budget::default());
        window.frame();
        window.rest();
        let before = held();
        let text = Text::read(kind, text, Part::Whole, None, || true).unwrap();
        let (weight, read) = (text.weight, held() - before);
        window.app_mut().app.give(Preview::Text(text));
        // A tool is told of so many cells in shares.
        window.frame();
        window.rest();
        let shown = held() - before;
        let nodes = window.told(|heard| heard.nodes.clone());
        let kept = held() - before - shown;
        let own = shown.saturating_sub(kept);
        eprintln!(
            "bytes: weight {weight}, read {read}, shown {shown}, of which the test keeps {kept} in {} nodes",
            nodes.len()
        );
        assert!(
            nodes.len() > 200_000,
            "a tool knows of {} alone",
            nodes.len()
        );
        assert!(own < weight / 2, "{own} for {weight}");
    }

    /// What a text took: its first frame, the worst of the next while it rests and then scrolls, and the frame in which all
    /// of it is copied.
    struct Took {
        weight: usize,
        read: Duration,
        first: Duration,
        after: Duration,
        copied: Duration,
        left: Duration,
    }

    impl Took {
        fn say(&self, what: &str) {
            let ms = |it: Duration| (it.as_secs_f64() * 1e4).round() / 10.0;
            eprintln!(
                "{what}: {} MB; read {}, first {}, after {}, copied {}, left {} ms",
                self.weight / 1_000_000,
                ms(self.read),
                ms(self.first),
                ms(self.after),
                ms(self.copied),
                ms(self.left)
            );
        }
    }

    /// How long a frame takes, without what the test does of its own.
    fn took(window: &mut impl Driver<Client>) -> Duration {
        let before = window.told(|heard| heard.spent);
        let began = Instant::now();
        window.frame();
        let whole = began.elapsed();
        whole.saturating_sub(window.told(|heard| heard.spent) - before)
    }

    /// Opens a text in a window that rests.
    fn opened<D: Driver<Client>>(width: f32, kind: Kind, text: &str) -> Option<Took> {
        let began = Instant::now();
        let text = Text::read(kind, text.to_owned(), Part::Whole, None, || true).ok()?;
        let (read, weight, long) = (began.elapsed(), text.weight, text.letters().len());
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
        let began = Instant::now();
        window.app_mut().app.give(Preview::Text(text));
        let taken = began.elapsed();
        let mut frame = |wheel: f32| {
            if wheel < 0.0 {
                window.wheel(Wheel {
                    points: wheel,
                    ..Wheel::default()
                });
            }
            took(&mut window)
        };
        let first = taken + frame(0.0);
        let mut worst = |wheel| (0..60).map(|_| frame(wheel)).max().unwrap_or_default();
        let after = worst(0.0).max(worst(-300.0));
        let at = Point::new(width * 0.7, 600.0);
        window.click(at);
        let mut press = |key| {
            let control = Modifiers {
                control: true,
                ..Modifiers::NONE
            };
            window.key(Key::Char(key), control, true);
            let long = took(&mut window);
            window.key(Key::Char(key), control, false);
            window.frame();
            long
        };
        press('a');
        let copied = press('c');
        assert!(window.copied().is_some_and(|it| it.len() > long / 3));
        let began = Instant::now();
        drop(window);
        Some(Took {
            weight,
            read,
            first,
            after,
            copied,
            left: began.elapsed(),
        })
    }
}
