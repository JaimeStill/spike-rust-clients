//! An item that can't be shown: a card that says what it is and hands it over, and beneath that what Mikoshi made of it, as
//! far as there is something: the passage by which a search found it, and how its reading stands.
//!
//! What is said stands in regions that the page is declared from and the layout is held to. The stages of its ingest come
//! last, beneath the button that opens them, so that it moves nothing over it.

use super::page::Leave;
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
use native_components::glyph::octicons;
use native_components::layout::{Align, Part};
use native_components::{Contents, Marked, Theme, glyph, said};
use native_surface::{Job, Point, Rect, Segment, Style};
use native_view::{Page, Ui};

/// How large the icon is, and how wide the card's words and the passage are at most, in em.
const ICON: f32 = 2.5;
const WORDS: f32 = 36.0;
const PASSAGE: f32 = 48.0;

/// What is said under the heading over the passage.
pub(super) const AS_READ: &str = "As Mikoshi read it in this file.";

const CARD: Id = Id::Region(Region::Card);
/// The one button of the card.
const SAVE: Id = Id::View(InView::Save);

/// What the card says.
struct Card {
    icon: &'static [Segment],
    heading: String,
    more: String,
}

impl Card {
    /// The card of content of this media type that shows so. Nothing where some of it shows, or could.
    fn of(media_type: &str, preview: &Preview) -> Option<Self> {
        if !preview.is_unshown() {
            return None;
        }
        let kind = Kind::of(media_type);
        let plays = matches!(kind, Kind::Audio | Kind::Video);
        let (heading, more) = match (preview, Called::of(media_type)) {
            // Its kind can be shown, and this one can't.
            (Preview::Unshown(Some(why)), _) => {
                let what = match kind {
                    Kind::Pdf => "PDF",
                    Kind::Image => "picture",
                    _ => "file",
                };
                let why = sentence(why);
                (
                    format!("This {what} can\u{2019}t be shown"),
                    format!("{why} Download it to open it in another program."),
                )
            }
            (_, called) if plays => {
                let own = if kind == Kind::Audio {
                    "Recordings"
                } else {
                    "Videos"
                };
                let many = called.map_or(own, |it| it.many);
                (
                    format!("{many} don\u{2019}t play in Mikoshi"),
                    "Download it to open it in a program that plays it.".to_owned(),
                )
            }
            (_, Some(called)) => {
                let such = called.opened_by.map(|it| format!(", such as {it}"));
                let such = such.unwrap_or_default();
                (
                    format!("{} don\u{2019}t show in Mikoshi", called.many),
                    format!("Download it to open it in a program that reads it{such}."),
                )
            }
            (_, None) => (
                "Mikoshi doesn\u{2019}t know this kind of file".to_owned(),
                "Download it if you know what opens it.".to_owned(),
            ),
        };
        let icon = if kind == Kind::Video {
            octicons::VIDEO
        } else {
            octicons::FILE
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

/// A text of the page's in the middle, its lines no wider than so many em.
///
/// Where it breaks, its lines begin at the left of a block that stands in the middle: a text has no alignment yet.
fn middle(ui: &mut Ui<'_, Id>, id: &Id, style: Style, most: f32) -> Piece {
    let name = ui.control(id).map_or("", |it| it.name.as_str());
    let mut job = Job::new(name, style.clone());
    job.width = most;
    let wide = ui.backend.lay(job).width.ceil();
    said(ui, id, style).width(wide.min(most))
}

impl<F: Feed> Screen<F> {
    fn file_card(&self) -> Option<Card> {
        let view = self.item()?;
        let item = &view.detail().shown()?.item;
        Card::of(&item.media_type, view.content()?.shown().shown()?)
    }

    /// Whether the item that shows has the card in place of its content.
    pub(super) fn has_card(&self) -> bool {
        self.preview().is_some_and(Preview::is_unshown)
    }

    /// By which match of which search a person came to the item: the one that has the focus still where they left the search,
    /// or else the first of the item's.
    fn led_by(&self) -> Option<(&Query, &Match)> {
        let item = self.item()?.id();
        let (step, found) = self.feed.state().found_by()?;
        let left = self.places.iter().find(|it| it.step() == step);
        let left = left.and_then(|it| it.focus.as_ref());
        let is_left = |it: &&Match| left == Some(&Id::View(InView::Match(it.text_sha256, item)));
        let own = || found.matches.found.iter().filter(|it| it.item == item);
        let led = own().find(is_left).or_else(|| own().next())?;
        let has_words = !led.snippet.trim().is_empty();
        has_words.then_some((&found.query, led))
    }

    /// What is said of the card, of what led to it, and of its reading, by the region that says it.
    pub(super) fn file_said(&self, region: &Region) -> Option<String> {
        match region {
            Region::Card | Region::CardHead => Some(self.file_card()?.heading),
            Region::CardMore => Some(self.file_card()?.more),
            Region::FoundBy => {
                let (query, _) = self.led_by()?;
                Some(format!(
                    "Found by your search for \u{201c}{}\u{201d}",
                    query.as_str()
                ))
            }
            Region::AsRead => self.led_by().map(|_| AS_READ.to_owned()),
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
        self.declare_said(page, [(Region::CardHead, true), (Region::CardMore, true)]);
        self.declare_controls(page, save, leave);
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

    /// Finds the place of all of it but the stages, from its own corner, where it is this wide.
    pub(super) fn arrange_file(
        &self,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        width: f32,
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

        // The icon is drawn in the room over the heading: the page has none.
        let over = Part::column().height(icon + space.xs);
        let mut own = Part::column().key(CARD).align_items(Align::Center);
        own = own.padding(space.s, space.s).with([over]);
        if let Some(head) = has(Region::CardHead) {
            own = own.with([middle(ui, &head, title(), words)]);
        }
        if let Some(more) = has(Region::CardMore) {
            let more = middle(ui, &more, theme.reading(theme.ink), words);
            own = own.with([more.margin_top(space.xs2)]);
        }
        let save = page.ids().contains(&SAVE);
        own = own.with(save.then(|| Part::named(SAVE).margin_top(space.s)));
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
            let left = (place.center().x - icon / 2.0).round();
            let at = Point::new(left, place.top + space.s);
            placed.signs = vec![
                (place, Sign::Card),
                (Rect::sized(at, icon, icon), Sign::Icon(card.icon)),
            ];
        }
        let quoted = places.get(&Id::Region(Region::Passage)).zip(passage);
        if let Some((place, passage)) = quoted {
            let line = Rect {
                left: place.left - quote,
                right: place.left - space.s,
                ..place
            };
            placed.signs.push((line, Sign::Quoted));
            let laid = placed.said.iter().find(|it| it.0 == place.corner());
            let marks = laid.map_or(Vec::new(), |it| passage.boxes(&it.1));
            let marks = marks
                .into_iter()
                .map(|it| (it.moved(place.left, place.top), Sign::Marked));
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
                | Region::Saved
                | Region::FoundBy
                | Region::AsRead
                | Region::Passage
                | Region::Unwhole
        )
    );
    is_said || *id == SAVE || is_ingest(id)
}
