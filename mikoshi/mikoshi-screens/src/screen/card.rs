//! An item that can't be shown: a card that says what it is and hands it over, and beneath that what Mikoshi made of it, as
//! far as there is something: the passage by which a search found it, and how its reading stands.
//!
//! What is said stands in regions that the page is declared from and the layout is held to. The stages of its ingest come
//! last, beneath the button that opens them, so that it moves nothing over it.

use super::copying::OPEN;
use super::item::Far;
use super::page::Leave;
use super::recording::is_playing;
use super::session::{Piece, Placed};
use super::{Command, Id, Region, Screen};
use crate::Feed;
use mikoshi_domain::content::Preview;
use mikoshi_domain::content::kind::{Called, Kind};
use mikoshi_domain::error::sentence;
use mikoshi_domain::items::IngestState;
use mikoshi_domain::phrase::Phrase;
use mikoshi_domain::search::{Match, Query};
use mikoshi_state::focus::{Focus, InView};
use mikoshi_state::view::{ContentView, ItemView};
use native_components::glyph::octicons;
use native_components::layout::{Align, Part};
use native_components::{Content, Contents, Marked, Theme, glyph, label_size_within, said};
use native_surface::{Job, Point, Rect, Segment, Style, TextAlign};
use native_view::{Page, Ui};

/// How large the icon is, and how wide the card's words and the passage are at most, in em.
const ICON: f32 = 2.5;
const WORDS: f32 = 36.0;
const PASSAGE: f32 = 48.0;

const CARD: Id = Id::Region(Region::Card);
/// The first of what hands the file over, and what it says.
const SAVE: Id = Id::View(InView::Save);
pub(super) const SAVES: [&str; 2] = ["Download", "Stop saving"];

/// How a person gets it open in another program: at once where the button for a copy stands beside the download, or by that.
pub(super) fn to_open(opens: bool) -> &'static str {
    if opens {
        "Open it"
    } else {
        "Download it to open it"
    }
}

/// What the card says.
pub(super) struct Card {
    pub icon: &'static [Segment],
    pub heading: String,
    pub more: String,
}

impl Card {
    /// The card of content of this media type that shows so, and that this system `opens` a copy of or not. Nothing where some of it shows, or
    /// could.
    fn of(media_type: &str, preview: &Preview, opens: bool) -> Option<Self> {
        let open = to_open(opens);
        let kind = Kind::of(media_type);
        let (heading, more) = match preview {
            Preview::NotYet(kind @ (Kind::Audio | Kind::Video)) => {
                let many = match kind {
                    Kind::Audio => "Recordings",
                    _ => "Videos",
                };
                (
                    format!("{many} don\u{2019}t play in Mikoshi"),
                    format!("{open} in a program that plays it."),
                )
            }
            // Its kind can be shown, and this one can't.
            Preview::Unshown(Some(why)) => {
                let (what, done) = match kind {
                    Kind::Pdf => ("PDF", "shown"),
                    Kind::Image => ("picture", "shown"),
                    Kind::Audio => ("recording", "played"),
                    Kind::Video => ("video", "played"),
                    _ => ("file", "shown"),
                };
                let why = sentence(why);
                (
                    format!("This {what} can\u{2019}t be {done}"),
                    format!("{why} {open} in another program."),
                )
            }
            Preview::NotYet(_) | Preview::Unshown(None) => match Called::of(media_type) {
                Some(called) => {
                    let such = called.opened_by.map(|it| format!(", such as {it}"));
                    let such = such.unwrap_or_default();
                    (
                        format!("{} don\u{2019}t show in Mikoshi", called.many),
                        format!("{open} in a program that reads it{such}."),
                    )
                }
                // Mikoshi may well have read it: it is this client that has no word for its kind.
                None => (
                    "Files of this kind don\u{2019}t show in Mikoshi".to_owned(),
                    "Download it if you know what opens it.".to_owned(),
                ),
            },
            Preview::Empty
            | Preview::Text(_)
            | Preview::Picture(_)
            | Preview::Pdf(_)
            | Preview::Large(_)
            | Preview::Playable(..)
            | Preview::Recording(_) => return None,
        };
        let icon = match preview {
            Preview::NotYet(Kind::Video) => octicons::VIDEO,
            _ if kind == Kind::Audio => octicons::SOUND,
            _ => octicons::FILE,
        };
        Some(Self {
            icon,
            heading,
            more,
        })
    }
}

/// What is drawn behind or beside the words of the card and the passage.
#[derive(Clone, Copy, Debug)]
pub(super) enum Sign {
    /// The card's edge.
    Card,
    /// Its icon, which a tool isn't told of.
    Icon(&'static [Segment]),
    /// What stands behind words that are over a picture, to be read there.
    Behind,
    /// The line at the left of what is quoted.
    Quoted,
    /// What stands behind a word that was searched for.
    Marked,
}

impl Sign {
    pub(super) fn show(self, ui: &mut Ui<'_, Id>, theme: &Theme, place: Rect) {
        match self {
            Self::Card => {
                let (round, thin) = (theme.radius.m, theme.width.thin);
                ui.backend.edge(place, round, thin, theme.rule);
            }
            Self::Icon(icon) => {
                glyph(ui.backend, icon, place.corner(), place.width(), theme.muted);
            }
            Self::Behind => ui.backend.fill(place, theme.radius.m, theme.bg.base),
            Self::Quoted => ui.backend.fill(place, 0.0, theme.primary.solid),
            Self::Marked => ui.backend.fill(place, 0.0, theme.mark),
        }
    }
}

/// Where the reading isn't whole, what that means for who searches. Nothing of a state that this client doesn't know.
fn reading(state: &IngestState) -> Option<&'static str> {
    Some(match state {
        IngestState::Pending => "Mikoshi hasn\u{2019}t begun to read this file.",
        IngestState::Running => {
            "Mikoshi is still reading this file. A search finds all of it once that is done."
        }
        IngestState::Failed => {
            "Mikoshi couldn\u{2019}t read all of this file, so a search may miss what is in it."
        }
        IngestState::Incomplete => {
            "Mikoshi read only part of this file, so a search may miss some of it."
        }
        IngestState::Cancelled => {
            "The reading of this file was stopped, so a search may miss what is in it."
        }
        IngestState::Completed | IngestState::Unknown(_) => return None,
    })
}

/// A text of the page's, each of its lines in the middle, and none wider than so many em.
fn middle(ui: &mut Ui<'_, Id>, id: &Id, style: Style, most: f32) -> Piece {
    let name = ui.control(id).map_or("", |it| it.name.as_str());
    let mut job = Job::new(name, style);
    job.align = TextAlign::Center;
    Part::words(job).key(id.clone()).width(most)
}

impl<F: Feed> Screen<F> {
    fn file_card(&self) -> Option<Card> {
        let view = self.item()?;
        let item = &view.detail().shown()?.item;
        if self.is_recording() {
            return self.recording_card(Far::Exact);
        }
        let opens = self.feed.state().may_be_opened(item);
        Card::of(&item.media_type, view.content()?.shown().shown()?, opens)
    }

    /// Whether the item that shows has the card in place of its content.
    pub(super) fn has_card(&self) -> bool {
        let content = self.item().and_then(ItemView::content);
        content.is_some_and(ContentView::has_card)
    }

    /// By which match of which search a person came to the item, where there is a passage to show of it.
    fn led_by(&self) -> Option<(&Query, &Match)> {
        let led = self.feed.state().found_by()?;
        (!led.1.snippet.trim().is_empty()).then_some(led)
    }

    /// What is said of the card, of what led to it, and of its reading, by the region that says it.
    pub(super) fn file_said(&self, region: &Region) -> Option<String> {
        match region {
            Region::Card | Region::CardHead => Some(self.file_card()?.heading),
            // A tool isn't told of each byte that comes.
            Region::CardNote => self.recording_note(),
            Region::CardMore if self.is_recording() => {
                Some(self.recording_card(Far::Quarters)?.more)
            }
            Region::CardMore => Some(self.file_card()?.more),
            Region::FoundBy => {
                let (query, _) = self.led_by()?;
                Some(format!(
                    "Found by your search for \u{201c}{}\u{201d}",
                    query.as_str()
                ))
            }
            Region::AsRead => Some(self.led_by()?.1.source.whose().to_owned()),
            Region::Passage => Some(self.led_by()?.1.snippet.clone()),
            Region::Unwhole => Some(reading(&self.item()?.ingest()?)?.to_owned()),
            _ => None,
        }
    }

    /// Declares the card, and what stands beneath it: what is said of the reading, `ingest`, and its stages.
    pub(super) fn declare_file(
        &self,
        page: &mut Page<'_, Id, Command>,
        (save, ingest): (&[Focus], &[Focus]),
        leave: Leave<'_>,
    ) {
        page.open(CARD, self.region(Region::Card), Vec::new());
        let more = self.file_said(&Region::CardMore);
        let has_more = more.is_some_and(|it| !it.is_empty());
        // A picture says for itself what it is.
        let has_head = has_more || !self.is_watched();
        let said = [
            (Region::Picture, self.is_watched()),
            (Region::CardHead, has_head),
            (Region::CardMore, has_more),
        ];
        self.declare_said(page, said);
        let (play, save) = self.before(save, |id| *id == SAVE);
        self.declare_controls(page, play, leave);
        self.declare_bar(page);
        self.declare_said(page, [(Region::CardNote, self.recording_note().is_some())]);
        self.declare_controls(page, save, leave);
        let is_told = self.copying_said(Far::Exact).is_some();
        self.declare_said(page, [(Region::Copied, is_told)]);
        self.declare_said(page, [(Region::Saved, self.saving_said().is_some())]);
        page.close();
        for region in [
            Region::FoundBy,
            Region::AsRead,
            Region::Passage,
            Region::Unwhole,
        ] {
            let holds = self.file_said(&region).is_some();
            self.declare_said(page, [(region, holds)]);
        }
        self.declare_controls(page, ingest, leave);
        self.declare_stages(page);
    }

    /// What hands the file over: the download, and a copy opened in another program beside it, beneath it where there is no
    /// room. Each is in a place as wide as the widest of what it says, so that neither moves the other.
    fn lay_handing(&self, ui: &mut Ui<'_, Id>, theme: &Theme, ids: &[Id], width: f32) -> Piece {
        let space = theme.space;
        let mut widths = Vec::new();
        let mut parts = Vec::new();
        if ids.contains(&SAVE) {
            let first = Content {
                icon: Some(octicons::DOWNLOAD),
                words: Some(SAVES[0]),
                key: None,
            };
            let sizes = [first, SAVES[1].into()];
            let sizes = sizes.map(|it| label_size_within(ui, theme, it, width).0);
            let wide = sizes[0].max(sizes[1]);
            let place = Part::column().align_items(Align::Center).width(wide);
            widths.push(wide);
            parts.push(place.with([Part::named(SAVE)]));
        }
        if ids.contains(&OPEN) {
            let wide = self.open_width(ui, theme, width);
            widths.push(wide);
            parts.push(self.lay_open(wide));
        }
        let fits = widths.iter().sum::<f32>() + space.xs <= width;
        let all = if fits { Part::row() } else { Part::column() };
        all.gap(space.xs).margin_top(space.s).with(parts)
    }

    /// Finds the place of all of it but the stages, from its own corner, where it is this wide.
    pub(super) fn arrange_file(
        &self,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        (width, room): (f32, f32),
    ) -> Option<Placed> {
        let card = self.file_card()?;
        let space = theme.space;
        let page = Contents::of(ui, &Id::Region(Region::Listed)).only(is_here);
        let has = |region| {
            let id = Id::Region(region);
            page.ids().contains(&id).then_some(id)
        };
        let title = || theme.title(theme.size.l);
        let words = theme.em(WORDS).min(width - 2.0 * space.s).max(1.0);
        let icon = theme.em(ICON);

        let inner = (width - 2.0 * space.s).max(1.0);
        // The icon is drawn in the room over the heading: the page has none.
        let over = || Part::column().height(icon + space.xs);
        let mut own = Part::column().key(CARD).align_items(Align::Center);
        own = own.padding(space.s, space.s);
        let middle_of = |text: &str, style| {
            let mut job = Job::new(text, style);
            job.align = TextAlign::Center;
            Part::words(job).width(words)
        };
        let reading = theme.reading(theme.ink);
        let more_of = |more: &str| middle_of(more, reading.clone()).margin_top(space.xs2);
        let mut told = Part::column();
        if let Some(head) = has(Region::CardHead) {
            told = told.with([over(), middle(ui, &head, title(), words)]);
        }
        if let Some(more) = has(Region::CardMore) {
            told = told.with([more_of(&card.more).key(more)]);
        }
        // As high as the highest of what may stand there, so that the button beneath keeps its place.
        let sayings = self.recording_sayings().into_iter();
        let others = sayings.map(|(head, more)| {
            let other = Part::column().with([over(), middle_of(&head, title()), more_of(&more)]);
            other.hidden(true)
        });
        let words_all = Part::stack().with([told]).with(others);
        let button = self.lay_button(ui, theme, page.ids());
        let told = Part::column().align_items(Align::Center);
        let told = told.with([words_all]).with(button);
        // Over the picture of a video, whose place is as high as all that is said there.
        let most = self.most_watched(ui, theme, (inner, room));
        let stage = most.map(|it| (inner * 9.0 / 16.0).min(it).round());
        let watched = has(Region::Picture).map(Part::open);
        let place = Part::column().height(stage.unwrap_or_default());
        let told = told.align_self(Align::Center);
        let parts = Part::stack()
            .width(inner)
            .with([place])
            .with(watched)
            .with([told]);
        own = own.with([parts]);
        own = own.with(self.lay_playing(ui, theme, page.ids(), inner));
        // Beside what it is of. It comes with the bar, or as the sound server goes, and only then moves the download.
        let quiet = theme.small(theme.muted);
        let note = has(Region::CardNote).map(|id| middle(ui, &id, quiet, words));
        own = own.with(note.map(|it| it.margin_top(space.xs)));
        own = own.with([self.lay_handing(ui, theme, page.ids(), inner)]);
        let copied = has(Region::Copied).and_then(|_| {
            let told = self.lay_copying(theme, (words, TextAlign::Center))?;
            // Clear of the ring around what was pressed.
            Some(told.margin_top(theme.focus_reach))
        });
        own = own.with(copied);
        if let Some(saved) = has(Region::Saved) {
            let saved = middle(ui, &saved, self.saving_style(theme), words);
            // Clear of the ring around what was pressed.
            own = own.with([saved.margin_top(theme.focus_reach)]);
        }

        let quote = theme.width.thick + space.s;
        let passage = self.passage();
        let quoted = has(Region::Passage).zip(passage.as_ref());
        let found = quoted.map(|(id, passage)| {
            let most = theme.em(PASSAGE).min(width - quote).max(1.0);
            let job = passage.job(&theme.reading(theme.ink), theme.ink);
            let words = Part::words(job).key(id).width(most);
            let line = Part::column().width(quote).shrink(0.0);
            let row = Part::row().margin_top(space.xs).with([line, words]);
            let quiet = theme.small(theme.muted);
            let head = has(Region::FoundBy).map(|id| said(ui, &id, title()));
            let note = has(Region::AsRead).map(|id| said(ui, &id, quiet));
            Part::column().with(head).with(note).with([row])
        });
        let unwhole = has(Region::Unwhole).map(|id| said(ui, &id, theme.reading(theme.ink)));
        let ingest: Vec<_> = page.ids().iter().filter(|id| is_ingest(id)).collect();
        let buttons = (!ingest.is_empty()).then(|| {
            let row = Part::row().wrap().gap(space.s).row_gap(space.xs);
            row.with(ingest.into_iter().cloned().map(Part::named))
        });
        let parts = Part::column().gap(space.s).with([own]);
        let parts = parts.with(found).with(unwhole).with(buttons);

        let measures = &mut self.measures(ui, (width, f32::INFINITY));
        let places = self.laid(parts, &page, measures, width);
        let mut placed = Placed::of(&places);
        placed.outlines = self.outlines(&places).collect();
        if let Some(place) = places.get(&CARD) {
            placed.signs = vec![(place, Sign::Card)];
        }
        if let Some(most) = most {
            placed.keep_film(most);
        }
        if let Some(head) = places.get(&Id::Region(Region::CardHead)) {
            let left = (head.center().x - icon / 2.0).round();
            let at = Point::new(left, head.top - space.xs - icon);
            if placed.film.is_some() {
                let more = places.get(&Id::Region(Region::CardMore)).unwrap_or(head);
                // No wider than the picture's place, beside which is the card's own edge.
                let own = places.get(&CARD).unwrap_or(head);
                let behind = Rect::new(
                    (head.left - space.s).max(own.left + space.s),
                    (at.y - space.s).max(own.top + space.s),
                    (head.right + space.s).min(own.right - space.s),
                    more.bottom + space.s,
                );
                placed.signs.push((behind, Sign::Behind));
            }
            placed
                .signs
                .push((Rect::sized(at, icon, icon), Sign::Icon(card.icon)));
        }
        let quoted = Id::Region(Region::Passage);
        let laid = places.get(&quoted).zip(places.laid(&quoted));
        if let Some(((place, (corner, laid)), passage)) = laid.zip(passage) {
            let line = Rect {
                left: place.left - quote,
                right: place.left - space.s,
                ..place
            };
            placed.signs.push((line, Sign::Quoted));
            let marks = passage.boxes(&laid).into_iter();
            let marks = marks.map(|it| (it.moved(corner.x, corner.y), Sign::Marked));
            placed.signs.extend(marks);
        }
        placed.pieces = std::mem::take(&mut placed.said);
        Some(placed)
    }

    /// The passage as it shows, with the search's words marked where they stand in it.
    fn passage(&self) -> Option<Marked> {
        let (query, led) = self.led_by()?;
        let marks = Phrase::new(query).places_in(&led.snippet);
        Some(Marked::new(led.snippet.clone(), marks))
    }
}

fn is_ingest(id: &Id) -> bool {
    matches!(id, Id::View(InView::Stages | InView::Retry))
}

/// Whether [`Screen::arrange_file`] has to give this a place.
fn is_here(id: &Id) -> bool {
    let is_said = matches!(
        id,
        Id::Region(
            Region::Card
                | Region::CardHead
                | Region::CardMore
                | Region::CardNote
                | Region::Picture
                | Region::Saved
                | Region::Copied
                | Region::FoundBy
                | Region::AsRead
                | Region::Passage
                | Region::Unwhole
        )
    );
    is_said || *id == SAVE || *id == OPEN || is_playing(id) || is_ingest(id)
}
