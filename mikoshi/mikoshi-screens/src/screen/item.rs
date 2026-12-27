//! An item as it shows: its name, what there is to say of it, and what is in it, in the web client's order. All of it
//! scrolls beneath the context's path and tabs. A text scrolls it all, since only what is in view of a long one is laid
//! out.

use super::copying::OPEN;
use super::page::Leave;
use super::session::{Placed, fit};
use super::{Command, Id, Region, Screen};
use crate::Feed;
use mikoshi_domain::content::json::Unlaid;
use mikoshi_domain::content::kind::{Kind, name_of};
use mikoshi_domain::content::{Part, Preview, Text, WHOLE_AT_MOST};
use mikoshi_domain::error::Error;
use mikoshi_domain::items::{ItemDetail, ItemType, size_in_words};
use mikoshi_domain::signals::duration_text;
use mikoshi_state::focus::{Focus, InView};
use mikoshi_state::state::Saving;
use mikoshi_state::view::{ItemView, Remainder, View};
use native_components::{Theme, flow, glyph_button_size, link_size};
use native_interface::aria::Role;
use native_surface::{Job, Laid, Level, Picture, Point, Rect, Style};
use native_view::{Page, Ui, width_inside};
use std::rc::Rc;

/// How the ingest stands, among what is said of an item, which is told when it changes.
const INGEST: &str = "Ingest";
/// Over why, where what was read shows on.
const UNREAD_AGAIN: &str = "Couldn't load this artifact again.";

/// What is said where the content would be, or over it.
struct Says {
    /// What it is, which stands out.
    strong: &'static str,
    /// What more there is to say.
    more: String,
    /// Whether something failed.
    is_trouble: bool,
    /// Whether it stands in a box of its own, for there is nothing else.
    is_all: bool,
}

impl Says {
    /// The same as a tool is told it.
    fn told(&self) -> String {
        let both = [self.strong, &self.more].into_iter();
        let both: Vec<_> = both.filter(|it| !it.is_empty()).collect();
        both.join(" ")
    }
}

/// How it is said how far a text is read.
#[derive(Clone, Copy)]
pub(super) enum Far {
    /// To the byte, on the screen.
    Exact,
    /// In quarters, to a tool, which reads each change out.
    Quarters,
}

impl Far {
    /// How much of so many bytes is here.
    pub(super) fn said(self, read: u64, size: u64) -> String {
        let all = size_in_words(size);
        match (self, read * 4 / size.max(1)) {
            (Self::Exact, _) => format!("{} of {all}.", size_in_words(read)),
            (Self::Quarters, 0) => format!("The file has {all}."),
            (Self::Quarters, 1) => format!("A quarter of {all} is here."),
            (Self::Quarters, 2) => format!("Half of {all} is here."),
            (Self::Quarters, _) => format!("Three quarters of {all} are here."),
        }
    }
}

impl<F: Feed> Screen<F> {
    /// The item that shows, if one does.
    pub(super) fn item(&self) -> Option<&ItemView> {
        match self.feed.state().view() {
            View::Item(view) => Some(view),
            _ => None,
        }
    }

    pub(super) fn detail(&self) -> Option<&ItemDetail> {
        self.item()?.detail().shown()
    }

    /// What the item that shows is called.
    pub(super) fn item_name(&self) -> String {
        let detail = self.detail();
        detail.map(|it| it.item.name.clone()).unwrap_or_default()
    }

    /// What there is to say of the item, each by what it is and as a person reads it.
    fn facts(&self) -> Vec<(&'static str, String)> {
        let Some((view, detail)) = self.item().zip(self.detail()) else {
            return Vec::new();
        };
        let item = &detail.item;
        let kind = match &item.item_type {
            ItemType::File => "File",
            ItemType::Record => "Record",
            ItemType::Analysis => "Analysis",
            other => other.as_str(),
        };
        let made = item.created.local(self.feed.state().zone()).in_words();
        let ingest = view.ingest().unwrap_or_else(|| item.ingest.clone());
        let length = item.duration.map(|it| ("Length", duration_text(it)));
        let mut facts = vec![
            ("Type", kind.to_owned()),
            ("Kind", name_of(&item.media_type)),
        ];
        facts.extend(length);
        facts.extend([
            ("Size", size_in_words(item.size)),
            ("Created", made),
            (INGEST, ingest.as_str().to_owned()),
        ]);
        facts
    }

    /// One of those as a tool is told it.
    pub(super) fn fact(&self, at: usize) -> (String, Role) {
        let said = self.facts().into_iter().nth(at);
        let is_ingest = said.as_ref().is_some_and(|it| it.0 == INGEST);
        let said = said.map(|(what, it)| format!("{what}: {it}"));
        let stage = self.stage_told().filter(|_| is_ingest);
        let said = said.map(|said| match stage {
            Some(stage) => format!("{said}. {stage}"),
            None => said,
        });
        let role = if is_ingest { Role::Status } else { Role::Text };
        (said.unwrap_or_default(), role)
    }

    /// Declares an item: under the tabs all of it scrolls, what there is to say of it, what is in it, and what there is to
    /// do about each.
    pub(super) fn declare_item<'a>(
        &'a self,
        page: &mut Page<'a, Id, Command>,
        controls: &[Focus],
        leave: Leave<'_>,
    ) {
        let is_tab = |id: &Id| matches!(id, Id::View(InView::Context | InView::Chat));
        // Where these stand, what is said of the content is over them. The download is one where that has its place.
        let is_after = |id: &Id| match id {
            Id::View(
                InView::Reload
                | InView::Fetch
                | InView::FetchBelow
                | InView::SaveBelow
                | InView::Origin(_)
                | InView::Prompt,
            ) => true,
            Id::View(InView::Save) => self.says_all(),
            _ => false,
        };
        // Of a PDF these stand beneath what scrolls.
        let has_pages = self.pdf().is_some();
        let is_foot = |id: &Id| has_pages && matches!(id, Id::View(InView::TryPage | InView::Save));
        let (controls, foot) = self.before(controls, is_foot);
        let (tabs, own) = self.before(controls, |id| !is_tab(id));
        // Within what scrolls, so that the wheel and the keys at it turn that.
        let (name, own) = self.before(own, |id| *id != Id::View(InView::Top));
        let (delete, rest) = self.before(own, |id| *id != Id::View(InView::Delete));
        // The row beneath the facts. In a card the copy is with the download.
        let is_ingest = |id: &Id| {
            matches!(
                id,
                Id::View(InView::Retry | InView::Stages | InView::OpenCopy)
            )
        };
        // In place of what can't be shown there is a card, with the download first.
        let has_card = self.has_card();
        let (save, rest) = self.before(rest, |id| {
            !has_card || !matches!(id, Id::View(InView::Play | InView::Save | InView::OpenCopy))
        });
        let (ingest, rest) = self.before(rest, |id| !is_ingest(id));
        let (tools, rest) = self.before(rest, is_after);
        // What reads the item again, and the button for the rest of a text, stand over that.
        let is_over = |id: &Id| matches!(id, Id::View(InView::Reload | InView::Fetch));
        let (over, rest) = self.before(rest, |id| !is_over(id));
        let (after, _) = self.before(rest, |id| {
            matches!(id, Id::View(InView::Origin(_) | InView::Prompt))
        });
        self.declare_controls(page, tabs, leave);
        let listed = Region::Listed;
        page.open(Id::Region(listed), self.region(listed), Vec::new());
        if self.has_text() {
            self.here.transcript.declare_around(page);
        } else if has_pages {
            self.here.leaves.declare_around(page);
        } else {
            self.here.listed.declare(page);
        }
        self.declare_controls(page, name, leave);
        self.declare_controls(page, delete, leave);
        self.facts_said(page);
        if has_card {
            self.declare_file(page, (save, ingest), leave);
            // Beneath it, that the item couldn't be read again.
            self.declare_said(page, [(Region::Failure, self.content_told(true).is_some())]);
        } else {
            self.declare_controls(page, ingest, leave);
            let is_told = self.copying_said(Far::Exact).is_some();
            self.declare_said(page, [(Region::Copied, is_told)]);
            self.declare_stages(page);
            self.declare_controls(page, tools, leave);
            self.content_said(page);
        }
        self.declare_controls(page, over, leave);
        self.text_said(page);
        self.declare_pages(page);
        self.declare_controls(page, after, leave);
        self.declare_origin(page, leave);
        page.close();
        self.declare_page_read(page);
        self.declare_controls(page, foot, leave);
    }

    /// Declares what there is to say of the item.
    fn facts_said(&self, page: &mut Page<'_, Id, Command>) {
        for at in 0..self.facts().len() {
            page.add(Id::Region(Region::Fact(at)), self.region(Region::Fact(at)));
        }
    }

    /// Declares what is said of what is in the item.
    fn content_said(&self, page: &mut Page<'_, Id, Command>) {
        for (said, there) in [
            (Region::Standing, self.content_told(false).is_some()),
            (Region::Failure, self.content_told(true).is_some()),
            (Region::Picture, self.picture().is_some()),
            (
                Region::Saved,
                self.saving_said().is_some() && self.pdf().is_none(),
            ),
        ] {
            if there {
                page.add(Id::Region(said), self.region(said));
            }
        }
    }

    /// Declares the text in the item, under what is said of it and the button for the rest, and where only its beginning
    /// shows what is said of that again, at its end.
    fn text_said<'a>(&'a self, page: &mut Page<'a, Id, Command>) {
        if self.has_text() {
            self.here.transcript.declare(page, Command::Conversation);
        }
        if self.below_told().is_some() {
            page.add(Id::Region(Region::Below), self.region(Region::Below));
        }
    }

    pub(super) fn preview(&self) -> Option<&Preview> {
        self.item()?.content()?.shown().shown()
    }

    pub(super) fn has_text(&self) -> bool {
        matches!(self.preview(), Some(Preview::Text(_)))
    }

    /// The picture in the item, as the toolkit takes it.
    fn picture(&self) -> Option<Picture> {
        let Some(Preview::Picture(picture)) = self.preview() else {
            return None;
        };
        let levels = picture.levels().iter().map(|level| Level {
            size: level.size(),
            pixels: level.pixels().clone(),
        });
        Picture::new(picture.size(), levels)
    }

    /// Whether a text shows, and only its beginning.
    fn is_cut(&self) -> bool {
        matches!(self.preview(), Some(Preview::Text(text)) if text.part != Part::Whole)
    }

    /// What a tool is told at the end of a beginning: what it was told over it.
    pub(super) fn below_told(&self) -> Option<String> {
        let says = self
            .says_of_content(Far::Quarters)
            .filter(|_| self.is_cut());
        says.map(|it| it.told())
    }

    /// Why the program that opens the content failed, for who looks closer. What the connection's errors leave out is said
    /// where that is told.
    pub(super) fn content_why(&self) -> Option<String> {
        let error = self.item()?.content()?.shown().error()?;
        let technical = matches!(error, Error::Undrawn(_)).then(|| error.technical());
        technical.flatten().as_deref().map(super::pdf::why)
    }

    /// What is said of the item and its content. Where it couldn't be read again, that stands before all else that is said of what
    /// was read, which shows on.
    fn says(&self, far: Far) -> Option<Says> {
        let own = self.says_of_content(far);
        let view = self.item()?;
        let Some(error) = view.detail().shown().and(view.detail().error()) else {
            return own;
        };
        let (rest, is_all) = own.map_or((String::new(), false), |it| {
            (format!(" {}", it.told()), it.is_all)
        });
        Some(Says {
            strong: UNREAD_AGAIN,
            more: format!("{error}{rest}"),
            is_trouble: true,
            is_all,
        })
    }

    /// What is said of the content, in the web client's words where it has the same to say. How far it is read is said as
    /// `far` says it.
    fn says_of_content(&self, far: Far) -> Option<Says> {
        let view = self.item()?;
        let says = |strong, more: String| Says {
            strong,
            more,
            is_trouble: false,
            is_all: true,
        };
        let failed = |error: String| Says {
            is_trouble: true,
            ..says("Couldn't load this artifact.", error)
        };
        let Some(detail) = view.detail().shown() else {
            return Some(match view.detail().error() {
                Some(error) => failed(error.to_string()),
                None => says("", "Loading\u{2026}".to_owned()),
            });
        };
        let item = &detail.item;
        // The card says it.
        if self.has_card() {
            return None;
        }
        let content = view.content()?.shown();
        if let Some(error) = content.error() {
            return Some(failed(error.to_string()));
        }
        Some(match content.shown() {
            None => says("", "Loading\u{2026}".to_owned()),
            Some(Preview::Empty) => says("This artifact is empty.", String::new()),
            Some(Preview::Picture(_) | Preview::Pdf(_)) => return None,
            Some(Preview::Text(text)) => {
                let note = text.note.as_ref().map(|why| {
                    let strong = match (text.kind, why) {
                        (Kind::Json, Unlaid::Invalid(_)) => {
                            "Invalid JSON, laid out only where it begins."
                        }
                        (Kind::Json, _) => "JSON, laid out only where it begins.",
                        (_, Unlaid::Invalid(_)) => "Invalid JSON, shown as text.",
                        (_, Unlaid::TooLong | Unlaid::TooDeep) => "JSON, shown as it was sent.",
                    };
                    (strong, why.to_string())
                });
                let is_trouble = matches!(view.content()?.rest(), Some(Remainder::Failed(_)));
                let cut = self.says_of_part(text, far);
                let (strong, more) = match (cut, note) {
                    (Some((strong, more)), Some((also, why))) => {
                        (strong, format!("{more} {also} {why}"))
                    }
                    (cut, note) => cut.or(note)?,
                };
                Says {
                    is_all: false,
                    is_trouble,
                    ..says(strong, more)
                }
            }
            Some(
                Preview::NotYet(_)
                | Preview::Unshown(_)
                | Preview::Playable(..)
                | Preview::Recording(_),
            ) => return None,
            Some(Preview::Large(_)) => says(
                "This is large, and isn't read until you ask for it.",
                size_in_words(item.size),
            ),
        })
    }

    /// What is said where only the beginning of a text shows: why, and how all of it stands, where a person can ask for
    /// that. How much shows isn't said: laid out or decoded, a text has another size than its file.
    fn says_of_part(&self, text: &Text, far: Far) -> Option<(&'static str, String)> {
        let content = self.item()?.content()?;
        let size = self.detail()?.item.size;
        let all = size_in_words(size);
        let beginning = "Only the beginning shows.";
        Some(match text.part {
            Part::Whole => return None,
            Part::Beginning => match content.rest()? {
                Remainder::Unasked if text.may_be_heavy => {
                    let more = format!(
                        "The file has {all}. All of it may take more memory than a text may here, and then only this shows."
                    );
                    (beginning, more)
                }
                Remainder::Unasked => (beginning, format!("The file has {all}.")),
                Remainder::LetGo => (
                    beginning,
                    format!(
                        "The file has {all}. All of it showed before, and was let go of to free memory."
                    ),
                ),
                Remainder::Failed(error) => ("Couldn't read all of it.", error.to_string()),
                Remainder::Reading if content.read() >= size => (
                    "Reading all of it.",
                    format!("All {all} are here, and are made ready to show."),
                ),
                Remainder::Reading => ("Reading all of it.", far.said(content.read(), size)),
            },
            Part::TooLong => {
                let most = size_in_words(WHOLE_AT_MOST);
                let more = format!(
                    "The file has {all}, and at most {most} show here: download it for all of it."
                );
                (beginning, more)
            }
            Part::TooHeavy => {
                let more = "All of it would take more memory than a text may here: download it for all of it.";
                (beginning, more.to_owned())
            }
        })
    }

    /// Whether its download goes on.
    pub(super) fn is_saving(&self) -> bool {
        let item = self.detail().map(|it| it.item.id);
        let saving = item.and_then(|it| self.feed.state().saving_of(it));
        matches!(saving, Some(Saving::On(_)))
    }

    /// How the item's download stands, if one was asked for, and whether it failed.
    pub(super) fn saving_said(&self) -> Option<(String, bool)> {
        let item = &self.detail()?.item;
        Some(match self.feed.state().saving_of(item.id)? {
            Saving::On(written) => {
                let (written, all) = (size_in_words(written), size_in_words(item.size));
                (format!("Saving: {written} of {all}."), false)
            }
            Saving::Done(said) => (said, false),
            Saving::Failed(said) => (said, true),
        })
    }

    /// How that looks.
    pub(super) fn saving_style(&self, theme: &Theme) -> Style {
        let has_failed = self.saving_said().is_some_and(|it| it.1);
        theme.small(if has_failed {
            theme.danger.ink
        } else {
            theme.muted
        })
    }

    /// The same laid out, this wide.
    fn lay_saving(&self, ui: &mut Ui<'_, Id>, theme: &Theme, width: f32) -> Option<Rc<Laid>> {
        let (said, _) = self.saving_said()?;
        let mut job = Job::new(&said, self.saving_style(theme));
        job.width = width.max(1.0);
        Some(ui.backend.lay(job))
    }

    /// Whether what is said of the content stands in its place.
    pub(super) fn says_all(&self) -> bool {
        self.says(Far::Exact).is_some_and(|it| it.is_all)
    }

    /// The same as a tool is told it, where it is a trouble or where it isn't.
    pub(super) fn content_told(&self, is_trouble: bool) -> Option<String> {
        let says = self
            .says(Far::Quarters)
            .filter(|it| it.is_trouble == is_trouble)?;
        Some(says.told())
    }

    /// Finds the place of everything, from the top left of `inside` down.
    pub(super) fn arrange_item(
        &mut self,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        inside: Rect,
        tools: Vec<Id>,
    ) -> Placed {
        let width = inside.width();
        let (mut placed, tools) = self.masthead(ui, width, tools);
        placed
            .controls
            .retain(|(id, _)| *id != Id::View(InView::Top));
        let top = placed.rule + theme.space.xs;
        let least = 6.0 * theme.reading(theme.ink).line;
        let has_pages = self.pdf().is_some();
        let foot = has_pages.then(|| self.arrange_page_read(ui, theme, width));
        let high = foot.as_ref().map_or(0.0, |it| it.bottom);
        // Where the item's head and the line beneath the pages would leave too little of them, that line would be cut. It stands
        // over them there and scrolls away with the head, and they have all of the view once a person has scrolled to them. What
        // is said over its buttons for a while doesn't count, or the line would jump by it.
        let line = foot.as_ref().map_or(0.0, |it| high - it.tops());
        let is_low = has_pages && inside.height() - top - line < least;
        let room = inside.height() - top - high;
        let least = if is_low { inside.height() } else { least };
        let room = fit(theme.focus_reach, inside, room, least);
        let top = if is_low { top + high } else { top };
        let place = Rect::new(0.0, top, width, top + room);
        let (own, under) = self.arrange_own(ui, theme, (width, room), &tools);
        if self.has_text() || has_pages {
            placed.around = Some((place, Rc::new([own, under])));
        } else {
            placed.listed = Some((place, Rc::new(own)));
        }
        placed.bottom = if is_low {
            place.bottom
        } else {
            place.bottom + high
        };
        if let Some(foot) = foot {
            let from = if is_low { top - high } else { place.bottom };
            placed.append(foot, from);
            placed.line = Some(if is_low { top } else { from });
        }
        placed
    }

    /// Finds the place of what scrolls, all of the item's own, but for a text or the pages of a PDF, which stand between the two parts it
    /// returns then: the second is empty otherwise. So much of it shows at once.
    fn arrange_own(
        &self,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        (width, high): (f32, f32),
        tools: &[Id],
    ) -> (Placed, Placed) {
        let (space, reach) = (theme.space, theme.focus_reach);
        let has = |id: InView| Some(Id::View(id)).filter(|id| tools.contains(id));
        let (left, right) = (reach, (width_inside(width) - reach).max(reach + 1.0));
        let across = right - left;
        let room = high;
        let mut own = Placed::default();
        // The name, and Delete at the row's end.
        let mut beside = 0.0;
        let mut high: f32 = 0.0;
        if let Some(delete) = has(InView::Delete) {
            let size = glyph_button_size(ui, theme, None);
            let place = Rect::sized(Point::new(right - size.0, reach), size.0, size.1);
            own.glyphs.push((delete, place));
            (beside, high) = (size.0 + space.s, size.1);
        }
        let head = Id::View(InView::Top);
        let name = ui.control(&head).map_or("", |it| it.name.as_str());
        let mut job = Job::new(name, theme.title(theme.size.xl2));
        job.width = (across - beside).max(1.0);
        let words = ui.backend.lay(job);
        let place = Rect::sized(Point::new(left, reach), words.width.ceil(), words.height);
        own.controls.push((head, place));
        own.said.push((place.corner(), words));
        let mut top = reach + high.max(place.height()) + space.xs2;
        let put = |own: &mut Placed, ui: &mut Ui<'_, Id>, id: Id, top: f32| {
            let (wide, high) = self.size(ui, &id, across);
            let place = Rect::sized(Point::new(left, top), wide, high);
            own.controls.push((id, place));
            place.bottom + space.s
        };
        if self.detail().is_some() {
            top = self.arrange_facts(ui, theme, (top, left, right), &mut own) + space.s;
        }
        let card = self.arrange_file(ui, theme, (across, room));
        let has_card = card.is_some();
        if let Some(card) = card {
            own.take_in(&card, (left, top));
            top += card.bottom + space.s;
        }
        // Retry stands last in its row, so that nothing to press takes its place as it goes.
        let row_of = [InView::Stages, InView::OpenCopy, InView::Retry].map(has);
        let row_of: Vec<_> = row_of.into_iter().flatten().collect();
        if !row_of.is_empty() && !has_card {
            let sizes: Vec<_> = row_of.iter().map(|id| self.size(ui, id, across)).collect();
            // A place as wide as the widest of what it says, so that Retry stays where it is.
            let wide = self.open_width(ui, theme, across);
            let rooms = row_of.iter().zip(&sizes);
            let rooms = rooms.map(|(id, size)| (if *id == OPEN { wide } else { size.0 }, size.1));
            let row = Rect::new(left, top, right, top);
            let (places, bottom) = flow(row, (space.s, space.xs), rooms.collect::<Vec<_>>());
            let places = places.into_iter().zip(&sizes);
            let places = places.map(|(room, size)| Rect::sized(room.corner(), size.0, size.1));
            own.controls.extend(row_of.into_iter().zip(places));
            top = bottom + space.s;
            if let Some(told) = self.arrange_copying(ui, theme, across) {
                let at = bottom + reach;
                own.take_in(&told, (left, at));
                top = at + told.bottom + space.s;
            }
        }
        if let Some(stages) = self.arrange_stages(ui, theme, across) {
            own.take_in(&stages, (left, top));
            top += stages.bottom + space.s;
        }
        let says = self.says(Far::Exact);
        // Where there is nothing to show, what is said of that offers the file.
        let is_all = says.as_ref().is_some_and(|it| it.is_all);
        let has_pages = self.pdf().is_some();
        let mut save = has(InView::Save).filter(|_| !has_pages && !has_card);
        if let Some(save) = save.take_if(|_| !is_all) {
            let (wide, high) = link_size(ui, theme, &save, across);
            let place = Rect::sized(Point::new(left, top), wide, high);
            own.links.push((save, place));
            top = place.bottom + space.xs;
            if let Some(words) = self.lay_saving(ui, theme, across) {
                // Clear of the ring around what was pressed.
                let at = Point::new(left, place.bottom + theme.focus_reach);
                top = at.y + words.height + space.xs;
                let place = Rect::sized(at, words.width, words.height);
                own.stands(ui, Region::Saved, place);
                own.said.push((at, words));
            }
        }
        if let Some(says) = &says {
            let inner = across - 2.0 * space.s;
            let saved = save
                .as_ref()
                .and_then(|_| self.lay_saving(ui, theme, inner));
            let offers = (save, saved);
            let bottom = say(ui, theme, (top, left, right), (says, offers), &mut own);
            // The page has the one or the other.
            for region in [Region::Failure, Region::Standing] {
                own.stands(ui, region, Rect::new(left, top, right, bottom));
            }
            top = bottom + space.xs;
        }
        // Beneath why it is there, as over a list.
        if let Some(reload) = has(InView::Reload) {
            top = put(&mut own, ui, reload, top);
        }
        if let Some(fetch) = has(InView::Fetch) {
            top = put(&mut own, ui, fetch, top);
        }
        if let Some(picture) = self.picture() {
            // As large as it is, or as wide as there is room.
            let (wide, high) = picture.size();
            let part = (across / wide as f32).min(1.0);
            let size = (wide as f32 * part, (high as f32 * part).max(1.0));
            let place = Rect::sized(Point::new(left, top), size.0, size.1);
            own.picture = Some((place, picture));
            own.boxes.push(place);
            top = place.bottom + space.s;
        }
        let mut under = Placed::default();
        let has_text = self.has_text();
        let is_around = has_text || has_pages;
        if is_around {
            own.bottom = top;
            top = space.s;
            if let Some(says) = self.says_of_content(Far::Exact).filter(|_| self.is_cut()) {
                let place = (top, left, right);
                let bottom = say(ui, theme, place, (&says, (None, None)), &mut under);
                under.stands(ui, Region::Below, Rect::new(left, top, right, bottom));
                top = bottom + space.xs;
            }
            if let Some(fetch) = has(InView::FetchBelow) {
                top = put(&mut under, ui, fetch, top);
            }
            if let Some(save) = has(InView::SaveBelow) {
                let (wide, high) = link_size(ui, theme, &save, across);
                let place = Rect::sized(Point::new(left, top), wide, high);
                under.links.push((save, place));
                top = place.bottom + space.xs;
            }
        }
        let last = if is_around { &mut under } else { &mut own };
        let has_origin = self.has_origin();
        if has_origin {
            top = self.arrange_origin(ui, theme, (top, left, right), last);
        }
        last.bottom = if !has_origin && is_around && !self.is_cut() {
            reach
        } else {
            top + reach
        };
        (own, under)
    }

    /// Finds the place of what there is to say of the item, each under its name, side by side in as many rows as they
    /// need, with Retry beside how the ingest stands, and returns their bottom.
    fn arrange_facts(
        &self,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        (top, left, right): (f32, f32, f32),
        own: &mut Placed,
    ) -> f32 {
        let space = theme.space;
        let what = theme.small(theme.muted).weighing(theme.strong);
        let facts = self.facts();
        let laid: Vec<_> = facts
            .iter()
            .map(|(name, said)| {
                let name = ui.words(name, what.clone());
                let mut job = Job::new(said, theme.reading(theme.ink));
                job.width = right - left;
                (name, ui.backend.lay(job))
            })
            .collect();
        let sizes = laid.iter().map(|(name, said)| {
            let wide = name.width.max(said.width).ceil();
            (wide, name.height + said.height)
        });
        let sizes: Vec<_> = sizes.collect();
        let row = Rect::new(left, top, right, top);
        let (places, bottom) = flow(row, (space.m, space.xs2), sizes);
        // A row's facts share a top, where the flow gives them a middle.
        let tops: Vec<_> = places
            .iter()
            .map(|place| {
                let beside = places
                    .iter()
                    .filter(|it| it.top < place.bottom && place.top < it.bottom);
                beside.fold(place.top, |top, it| top.min(it.top))
            })
            .collect();
        let places = places
            .iter()
            .zip(tops)
            .map(|(place, top)| place.moved(0.0, top - place.top));
        for (at, (place, (name, said))) in places.zip(laid).enumerate() {
            own.stands(ui, Region::Fact(at), place);
            let under = place.corner().moved(0.0, name.height);
            own.said.push((place.corner(), name));
            own.said.push((under, said));
        }
        bottom
    }
}

/// Finds the place of what is said of the content, with what offers the file beneath it and how that stands, and returns its bottom.
fn say(
    ui: &mut Ui<'_, Id>,
    theme: &Theme,
    (top, left, right): (f32, f32, f32),
    (says, (save, saved)): (&Says, (Option<Id>, Option<Rc<Laid>>)),
    own: &mut Placed,
) -> f32 {
    let space = theme.space;
    let pad = if says.is_all {
        (space.s, space.xs)
    } else {
        (0.0, 0.0)
    };
    let ink = if says.is_trouble {
        theme.danger.ink
    } else {
        theme.ink
    };
    let mut at = Point::new(left + pad.0, top + pad.1);
    let parts = [
        (says.strong, theme.reading(ink).weighing(theme.strong)),
        (&says.more, theme.small(theme.muted)),
    ];
    for (words, style) in parts {
        if words.is_empty() {
            continue;
        }
        let mut job = Job::new(words, style);
        job.width = (right - left - 2.0 * pad.0).max(1.0);
        let words = ui.backend.lay(job);
        let next = at.moved(0.0, words.height);
        own.said.push((at, words));
        at = next;
    }
    let mut bottom_of = at.y;
    if let Some(save) = save {
        let at = at.moved(0.0, space.xs3);
        let (wide, high) = link_size(ui, theme, &save, right - pad.0 - at.x);
        own.links.push((save, Rect::sized(at, wide, high)));
        bottom_of = at.y + high;
        if let Some(words) = saved {
            let at = at.moved(0.0, high + theme.focus_reach);
            bottom_of = at.y + words.height;
            let place = Rect::sized(at, words.width, words.height);
            own.stands(ui, Region::Saved, place);
            own.said.push((at, words));
        }
    }
    let bottom = bottom_of + pad.1;
    if says.is_all {
        own.boxes.push(Rect::new(left, top, right, bottom));
    }
    bottom
}
