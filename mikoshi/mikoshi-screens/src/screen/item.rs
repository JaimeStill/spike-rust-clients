//! An item as it shows: its name and what can be done with it, and beneath that what there is to say of it and what is in it,
//! which scrolls. A text scrolls it all, since only what is in view of a long one is laid
//! out.

use super::actions::is_action;
use super::page::Leave;
use super::session::{Piece, Placed, fit, place_path};
use super::{Command, Id, Region, Screen};
use crate::Feed;
use mikoshi_domain::content::json::Unlaid;
use mikoshi_domain::content::kind::Kind;
use mikoshi_domain::content::{Part as Shown, Preview, Text, WHOLE_AT_MOST};
use mikoshi_domain::error::Error;
use mikoshi_domain::items::{ItemDetail, size_in_words};
use mikoshi_state::focus::{Focus, InView};
use mikoshi_state::state::Saving;
use mikoshi_state::view::{ItemView, Remainder, View};
use native_components::layout::{Align, Part};
use native_components::{Contents, Theme};
use native_surface::{Job, Level, Picture, Point, Rect};
use native_view::{Page, Ui, width_inside};
use std::rc::Rc;

/// How many lines of the content show at the least over a strip that stays in view.
const SEEN: f32 = 4.0;
/// How wide the head has to be, in em, for what is said of the reading to stand beside what can be done about it, whichever of
/// that is there: a few words to a line, as a phone has room for, are more lines than the content can spare.
const BESIDE: f32 = 33.0;

/// Whether an item's name and what can be done with it scroll with its content, for want of room for both. The page says so before
/// anything is laid out, so what a frame finds holds from the next on.
#[derive(Default)]
pub(super) struct Heading {
    pub(super) scrolls: bool,
    /// What the last frame found.
    pub(super) is_to_scroll: bool,
}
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

    /// One of the facts of the item, as a tool is told it.
    pub(super) fn fact(&self, at: usize) -> String {
        let said = self.facts().into_iter().nth(at);
        let said = said.map(|(what, it)| format!("{what}: {it}"));
        said.unwrap_or_default()
    }

    /// Declares an item: its name and what can be done with it, how its reading stands where that is to be known, what is in
    /// it, which scrolls, and beneath that the strip with the viewer's own controls.
    pub(super) fn declare_item<'a>(
        &'a self,
        page: &mut Page<'a, Id, Command>,
        controls: &[Focus],
        leave: Leave<'_>,
    ) {
        let is_tab = |id: &Id| matches!(id, Id::View(InView::Context | InView::Chat));
        // Where these stand, what is said of the content is over them.
        let is_after = |id: &Id| {
            matches!(
                id,
                Id::View(
                    InView::Reload
                        | InView::Fetch
                        | InView::FetchBelow
                        | InView::Origin(_)
                        | InView::Prompt
                )
            )
        };
        let is_strip = |id: &Id| matches!(id, Id::View(InView::Play | InView::TryPage));
        let (controls, strip) = self.before(controls, is_strip);
        let (tabs, own) = self.before(controls, |id| !is_tab(id));
        let (name, own) = self.before(own, |id| *id != Id::View(InView::Top));
        let (actions, rest) = self.before(own, |id| !is_action(id));
        // In place of what can't be shown there is a card.
        let has_card = self.has_card();
        let (again, rest) = self.before(rest, |id| !is_of_reading(id));
        let (tools, rest) = self.before(rest, is_after);
        // What reads the item again, and the button for the rest of a text, stand over that.
        let is_over = |id: &Id| matches!(id, Id::View(InView::Reload | InView::Fetch));
        let (over, rest) = self.before(rest, |id| !is_over(id));
        let (after, _) = self.before(rest, |id| {
            matches!(id, Id::View(InView::Origin(_) | InView::Prompt))
        });
        if self.here.head.scrolls {
            self.open_listed(page);
            self.declare_said(page, [(Region::Path, self.has_path_over())]);
        }
        self.declare_controls(page, tabs, leave);
        self.declare_controls(page, name, leave);
        self.declare_path_under(page);
        self.declare_actions(page, actions, leave);
        self.declare_said(page, [(Region::Unwhole, self.unwhole_told().is_some())]);
        self.declare_controls(page, again, leave);
        let is_told = self.copying_said(Far::Exact).is_some();
        let is_saved = self.saving_said().is_some();
        self.declare_said(page, [(Region::Saved, is_saved), (Region::Copied, is_told)]);
        if !self.here.head.scrolls {
            self.open_listed(page);
        }
        if has_card {
            self.declare_file(page);
            // Beneath it, that the item couldn't be read again.
            self.declare_said(page, [(Region::Failure, self.content_told(true).is_some())]);
        } else {
            self.declare_controls(page, tools, leave);
            self.content_said(page);
        }
        self.declare_controls(page, over, leave);
        self.text_said(page);
        self.declare_pages(page);
        self.declare_controls(page, after, leave);
        self.declare_origin(page, leave);
        page.close();
        if self.is_recording() {
            self.declare_playing(page, strip, leave);
        } else {
            self.declare_page_read(page);
            self.declare_controls(page, strip, leave);
        }
    }

    /// Opens what scrolls.
    fn open_listed(&self, page: &mut Page<'_, Id, Command>) {
        let listed = Region::Listed;
        page.open(Id::Region(listed), self.region(listed), Vec::new());
        if self.has_text() {
            self.here.transcript.declare_around(page);
        } else if self.pdf().is_some() {
            self.here.leaves.declare_around(page);
        } else {
            self.here.listed.declare(page);
        }
    }

    /// Declares what is said of what is in the item.
    fn content_said(&self, page: &mut Page<'_, Id, Command>) {
        for (said, there) in [
            (Region::Standing, self.content_told(false).is_some()),
            (Region::Failure, self.content_told(true).is_some()),
            (Region::Picture, self.picture().is_some()),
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
        matches!(self.preview(), Some(Preview::Text(text)) if text.part != Shown::Whole)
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
            Shown::Whole => return None,
            Shown::Beginning => match content.rest()? {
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
            Shown::TooLong => {
                let most = size_in_words(WHOLE_AT_MOST);
                let more = format!(
                    "The file has {all}, and at most {most} show here: download it for all of it."
                );
                (beginning, more)
            }
            Shown::TooHeavy => {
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

    /// The words beneath the bar that say it.
    fn lay_saving(&self, theme: &Theme) -> Option<Piece> {
        let (said, has_failed) = self.saving_said()?;
        let ink = if has_failed {
            theme.danger.ink
        } else {
            theme.muted
        };
        let words = Part::words(Job::new(said, theme.small(ink)));
        Some(words.key(Id::Region(Region::Saved)))
    }

    /// The same as a tool is told it, where it is a trouble or where it isn't.
    pub(super) fn content_told(&self, is_trouble: bool) -> Option<String> {
        let says = self
            .says(Far::Quarters)
            .filter(|it| it.is_trouble == is_trouble)?;
        Some(says.told())
    }

    /// How the item's reading stands, for as long as not all of it is read, with what leads to why and what reads it again beside
    /// that, or beneath where the room is a phone's. It goes as
    /// the reading succeeds, and never by itself.
    fn lay_unwhole(&self, ui: &mut Ui<'_, Id>, theme: &Theme, width: f32) -> Option<Piece> {
        let ingest = self.item()?.ingest()?;
        // What is over has the color that it has in a list, and one that goes on is a plain note.
        let asks = super::items::mark(&ingest).filter(|_| ingest.is_ended());
        let ink = asks.map_or(theme.muted, |(_, asks)| asks.color(theme));
        let words = Part::words(Job::new(self.unwhole()?, theme.reading(ink)));
        let words = words.key(Id::Region(Region::Unwhole));
        let own = [InView::Why, InView::Retry].into_iter();
        let own = own.filter(|it| self.control(&Focus::View(it.clone())).is_some());
        let own: Vec<_> = own.map(Id::View).collect();
        let gap = theme.space.xs;
        let sizes = own.iter().map(|it| self.size(ui, it, width).0 + gap);
        let is_one_row = sizes.sum::<f32>() - gap <= width;
        let own = own
            .into_iter()
            .map(|it| Part::named(it).shrink(0.0).align_self(Align::End));
        let own: Vec<_> = own.collect();
        let row = || Part::row().gap(gap).align_items(Align::Center);
        if own.is_empty() || width >= theme.em(BESIDE) {
            let words = words.flex_share(1.0).min_width(0.0);
            return Some(row().with([words]).with(own));
        }
        // The largest letters leave a phone room for one of them.
        let own = if is_one_row {
            row().align_self(Align::End).with(own)
        } else {
            Part::column().gap(theme.space.xs2).with(own)
        };
        Some(Part::column().gap(theme.space.xs2).with([words, own]))
    }

    /// Finds the place of the item's name, of what can be done with it beside that, and beneath of how its reading stands, and
    /// of how what was done went, at the side where it was asked for. Those come and go, and move only what is under them.
    fn arrange_head(&self, ui: &mut Ui<'_, Id>, theme: &Theme, width: f32) -> Placed {
        // A tool alone is told that all of it is read.
        let is_quiet = self.unwhole().is_none();
        let is_there = |id: &Id| is_told(id) && !(is_quiet && *id == Id::Region(Region::Unwhole));
        let says_path = self.has_path_under() && !self.is_path_beside();
        let page = Contents::of(ui, &Id::Region(Region::View)).only(|id| {
            let is_own = *id == Id::View(InView::Top) || is_of_reading(id);
            let is_path = says_path && *id == Id::Region(Region::Path);
            is_there(id) || is_own || is_path || is_action(id)
        });
        let told = [self.lay_saving(theme), self.lay_copying(theme)];
        let told = told
            .into_iter()
            .flatten()
            .map(|it| it.align_self(Align::End));
        let head = Part::column()
            .gap(theme.space.xs3)
            .with([self.lay_head(theme)])
            .with(self.lay_unwhole(ui, theme, width));
        let mut head = self.settled(ui, &page, head.with(told), width);
        if self.has_path_under() {
            place_path(ui, &mut head);
        }
        head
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
        // Where it scrolls with the content it stands beside the content's scroll bar.
        let is_one = self.here.head.scrolls;
        let beside = if is_one { width_inside(width) } else { width };
        let (mut placed, tools) = self.masthead(ui, beside, tools);
        let head = self.arrange_head(ui, theme, beside);
        let mast = placed.under_mast(theme);
        let top = mast + head.bottom + theme.space.xs2;
        let told = head.regions.iter().find(|it| is_told(&it.0));
        let told = told.map_or(0.0, |it| head.bottom - it.1.top + theme.space.xs3);
        // How its reading stands and how a download went comes and goes over what a person reads, which stays where it is meanwhile.
        let here = &mut self.here;
        let began = here.began.replace((width, top));
        if began.is_some_and(|it| it.0 == width && it.1 != top) {
            here.transcript.outstay();
            here.leaves.outstay();
            here.listed.outstay();
        }
        // What is told for a while takes its room from what scrolls, also where that has the least: else the view would grow by it,
        // and with that what a person reads would move.
        let line = theme.reading(theme.ink).line;
        let least = (6.0 * line - told).max(2.0 * line);
        // Its details stand beside the content and the strip beneath that, where they are open and there is room for both.
        let details = self.details_beside();
        let across = width - details.map_or(0.0, |it| it + theme.space.s);
        let strip = self.arrange_strip(ui, theme, across);
        let alone = details.and_then(|_| self.arrange_strip(ui, theme, width));
        // The strip stands at the end of the view, and the rest scrolls over it. The ring around the content has room before it.
        let high = strip
            .as_ref()
            .map_or(0.0, |it| it.bottom + theme.focus_reach);
        // What is said on it for a while doesn't count for how the rest is laid out, or the content would jump by it. Where the strip
        // would leave but a few lines of the content, as in a low window with the largest letters, it scrolls with the rest, beneath the
        // content. Nor may what it can come to say leave next to none of it, so that is known from the start.
        let few = SEEN * line;
        let may_say = self.may_say(ui, theme, width);
        let mut leaves = |strip: Option<&Placed>, across: f32| {
            let high = strip.map_or(0.0, |it| it.bottom + theme.focus_reach);
            let said = strip.map_or(0.0, |it| self.strip_said(ui, theme, it, across));
            let left = inside.height() - (high - said);
            (left, left >= few && left - said.max(may_say) >= few / 2.0)
        };
        let (_, stays) = leaves(strip.as_ref(), across);
        // Whether the head scrolls doesn't go by the details beside the content, or they would come and go with it.
        let (left, could_stay) = leaves(
            alone.as_ref().or(strip.as_ref()),
            alone.as_ref().map_or(across, |_| width),
        );
        let beneath = if stays { high } else { 0.0 };
        let over = Rect {
            bottom: inside.bottom - beneath,
            ..inside
        };
        // Where the item's head would leave the content too little, all of it scrolls as one: the content has all that the strip leaves of
        // the view, and the head goes away over it. So there is one scroll bar, and not one of the page beside one of the content.
        // What is said on the strip now has no part in it, or the content would jump as that comes.
        let is_low = left - may_say - top < least;
        self.here.head.is_to_scroll = is_low && could_stay;
        if self.here.head.is_to_scroll != is_one {
            ui.backend.wake();
        }
        let reach = theme.focus_reach;
        // It begins at the view's own edge then, over which the ring around the first of the tabs has room as before.
        let (top, from) = if is_one {
            (-reach, top + reach)
        } else {
            (top, 0.0)
        };
        let room = if strip.is_some() && !stays && !is_one {
            fit(reach, inside, 0.0, few)
        } else {
            // What is said on the strip for a while takes its room from the content, or the view would scroll beside that.
            let least = match strip {
                _ if is_one => 0.0,
                Some(_) if is_low => over.height(),
                Some(_) => 0.0,
                None => least,
            };
            fit(reach, over, over.height() - top, least)
        };
        let place = Rect::new(0.0, top, across, top + room);
        let (mut own, under) = self.arrange_own(ui, theme, (from, across, room), &tools);
        if is_one {
            own.append(std::mem::take(&mut placed), reach);
            own.append(head, reach + mast);
        } else {
            placed.append(head, mast);
        }
        if self.has_text() || self.pdf().is_some() {
            placed.around = Some((place, Rc::new([own, under])));
        } else {
            placed.listed = Some((place, Rc::new(own)));
        }
        placed.bottom = place.bottom;
        placed.details = details.map(|wide| Rect {
            left: width - wide,
            right: width,
            bottom: place.bottom + high,
            ..place
        });
        match strip {
            Some(mut strip) if stays => {
                strip.line = Some((0.0, across));
                placed.strip = Some(Rc::new(strip));
            }
            Some(mut strip) => {
                let from = place.bottom + theme.focus_reach;
                placed.bottom = from + strip.bottom;
                placed.strip_from = Some(from);
                strip.line = Some((0.0, across));
                placed.append(strip, from);
            }
            None => {}
        }
        placed
    }

    /// How much of the strip is what is said on it for a while, over what is always there.
    fn strip_said(&self, ui: &mut Ui<'_, Id>, theme: &Theme, strip: &Placed, width: f32) -> f32 {
        if self.pdf().is_some() {
            return strip.tops();
        }
        let always = self.bar_height(ui, width) + 2.0 * theme.space.xs2;
        (strip.bottom - always).max(0.0)
    }

    /// How much room a page of a PDF may need on the strip for what is wrong with it. Which page says so changes as a person
    /// scrolls, and whether the strip stays in view may not.
    fn may_say(&self, ui: &mut Ui<'_, Id>, theme: &Theme, width: f32) -> f32 {
        if self.pdf().is_none() {
            return 0.0;
        }
        let mut job = Job::new(super::pdf::LACKS, theme.small(theme.ink));
        job.width = width;
        ui.backend.lay(job).height + theme.space.xs3
    }

    /// The strip beneath the content: the viewer's own controls, for each kind of file that has any.
    fn arrange_strip(&self, ui: &mut Ui<'_, Id>, theme: &Theme, width: f32) -> Option<Placed> {
        if self.pdf().is_some() {
            return Some(self.arrange_page_read(ui, theme, width));
        }
        self.arrange_playing(ui, theme, width)
    }

    /// Finds the place of what scrolls, all of the item's own, but for a text or the pages of a PDF, which stand between the two parts it
    /// returns then: the second is empty otherwise. It begins `from` so far down, and so much of it shows at once.
    fn arrange_own(
        &self,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        (from, width, high): (f32, f32, f32),
        tools: &[Id],
    ) -> (Placed, Placed) {
        let (space, reach) = (theme.space, theme.focus_reach);
        let has = |id: InView| Some(Id::View(id)).filter(|id| tools.contains(id));
        let (left, right) = (reach, (width_inside(width) - reach).max(reach + 1.0));
        let across = right - left;
        let room = high;
        let mut own = Placed::default();
        let mut top = from + reach;
        let put = |own: &mut Placed, ui: &mut Ui<'_, Id>, id: Id, top: f32| {
            let (wide, high) = self.size(ui, &id, across);
            let place = Rect::sized(Point::new(left, top), wide, high);
            own.controls.push((id, place));
            place.bottom + space.s
        };
        // What stands beneath the last of it is for something that follows.
        let mut gap = 0.0;
        let card = self.arrange_file(ui, theme, (across, room));
        if let Some(card) = card {
            own.take_in(&card, (left, top));
            top += card.bottom + space.s;
            gap = space.s;
        }
        let says = self.says(Far::Exact);
        if let Some(says) = &says {
            let bottom = say(ui, theme, (top, left, right), says, &mut own);
            // The page has the one or the other.
            for region in [Region::Failure, Region::Standing] {
                own.stands(ui, region, Rect::new(left, top, right, bottom));
            }
            top = bottom + space.xs;
            gap = space.xs;
        }
        // Beneath why it is there, as over a list.
        if let Some(reload) = has(InView::Reload) {
            top = put(&mut own, ui, reload, top);
            gap = space.s;
        }
        if let Some(fetch) = has(InView::Fetch) {
            top = put(&mut own, ui, fetch, top);
            gap = space.s;
        }
        if let Some(picture) = self.picture() {
            // As large as it is, or as wide as there is room.
            let (wide, high) = picture.size();
            let part = (across / wide as f32).min(1.0);
            let size = (wide as f32 * part, (high as f32 * part).max(1.0));
            let place = Rect::sized(Point::new(left, top), size.0, size.1);
            own.picture = Some((place, picture));
            top = place.bottom + space.s;
            gap = space.s;
        }
        let has_pages = self.pdf().is_some();
        let mut under = Placed::default();
        let has_text = self.has_text();
        let is_around = has_text || has_pages;
        if is_around {
            own.bottom = top;
            top = space.s;
            gap = 0.0;
            if let Some(says) = self.says_of_content(Far::Exact).filter(|_| self.is_cut()) {
                let place = (top, left, right);
                let bottom = say(ui, theme, place, &says, &mut under);
                under.stands(ui, Region::Below, Rect::new(left, top, right, bottom));
                top = bottom + space.xs;
            }
            if let Some(fetch) = has(InView::FetchBelow) {
                top = put(&mut under, ui, fetch, top);
            }
        }
        let last = if is_around { &mut under } else { &mut own };
        let has_origin = self.has_origin();
        if has_origin {
            top = self.arrange_origin(ui, theme, (top, left, right), last);
            gap = 0.0;
        }
        last.bottom = if !has_origin && is_around && !self.is_cut() {
            reach
        } else {
            top - gap + reach
        };
        (own, under)
    }
}

/// Whether it is what can be done where not all of the item was read.
fn is_of_reading(id: &Id) -> bool {
    matches!(id, Id::View(InView::Why | InView::Retry))
}

/// Whether it says how something went that was asked for of the item, or how its reading stands.
fn is_told(id: &Id) -> bool {
    matches!(
        id,
        Id::Region(Region::Unwhole | Region::Saved | Region::Copied)
    )
}

/// Finds the place of what is said of the content, and returns its bottom.
fn say(
    ui: &mut Ui<'_, Id>,
    theme: &Theme,
    (top, left, right): (f32, f32, f32),
    says: &Says,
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
    let bottom = at.y + pad.1;
    if says.is_all {
        own.boxes.push(Rect::new(left, top, right, bottom));
    }
    bottom
}
