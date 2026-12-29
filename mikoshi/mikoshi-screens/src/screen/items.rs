//! The items a context covers as they show: how many there are, each with what there is to say of it, and beneath them the
//! page's size, the steps to the next and the one before, and its number, in the web client's order. The head and the
//! foot stay while the items scroll.

use super::controls::number_size;
use super::icons::icon_of;
use super::names::offered;
use super::page::{UNREAD, refusal};
use super::places::Shows;
use super::session::{Placed, fit};
use super::{Command, Id, Region, Screen};
use crate::Feed;
use mikoshi_domain::content::kind::name_of;
use mikoshi_domain::id::ItemId;
use mikoshi_domain::items::{IngestState, Item, size_in_words};
use mikoshi_domain::time::Zone;
use mikoshi_state::focus::{Focus, InView};
use mikoshi_state::request::Covered;
use mikoshi_state::state::State;
use mikoshi_state::view::View;
use native_components::glyph::octicons;
use native_components::{Asks, Entries, Row, Theme, mark_button_size, stepper_inline_size};
use native_interface::aria::Role;
use native_interface::{Control, Many};
use native_surface::{Job, Point, Rect, Segment};
use native_view::{Page, Ui, width_inside};
use std::collections::HashMap;
use std::rc::Rc;

/// How many lines the items show at the least, as many as two of them have on a phone. Where the window is
/// too low for them between the head and the foot, all of it scrolls as one, as a session does.
const LEAST: f32 = 6.0;
/// The arrows to the page before and the one after.
const ARROWS: [&[Segment]; 2] = [octicons::CHEVRON_LEFT, octicons::CHEVRON_RIGHT];

/// What sets an item apart by its ingest: nothing where that is complete, as nearly every one's is.
pub(super) fn mark(ingest: &IngestState) -> Option<(String, Asks)> {
    let asks = match ingest {
        IngestState::Completed => return None,
        IngestState::Running => Asks::Notice,
        IngestState::Incomplete => Asks::Care,
        IngestState::Failed => Asks::Action,
        _ => Asks::Nothing,
    };
    Some((ingest.as_str().to_owned(), asks))
}

/// The items on view as a person reads them. Formatting a hundred is work, so it is kept as long as the items are.
pub(super) struct Listing {
    /// Which answer they came in ([`ContextView::edition`](mikoshi_state::view::ContextView::edition)).
    edition: u64,
    /// The place of each.
    at: HashMap<ItemId, usize>,
    /// Beside the name of each and how it stands: its size, its kind, where it is placed below this context, and the
    /// date it was made, whose time the item itself says. Nothing of one that can't be read.
    parts: Vec<Vec<String>>,
}

impl Listing {
    fn new(edition: u64, covered: &Covered, zone: &Zone) -> Self {
        let items = covered.page.items.iter().enumerate();
        let mut at = HashMap::new();
        let parts = items.map(|(index, item)| {
            let Ok(item) = item else {
                return Vec::new();
            };
            at.insert(item.id, index);
            let mut parts = vec![size_in_words(item.size), name_of(&item.media_type)];
            if let Some(below) = covered.below.get(index).and_then(Option::as_ref) {
                let names: Vec<_> = below.iter().map(ToString::to_string).collect();
                parts.push(format!("in {}", names.join("/")));
            }
            parts.push(item.created.local(zone).date_in_words());
            parts
        });
        let parts = parts.collect();
        Self { edition, at, parts }
    }
}

/// The items on view as the rows of a list, with the line that says why in the place of one that can't be read.
pub(super) struct Rows<'a> {
    state: &'a State,
    covered: &'a Covered,
    listing: Rc<Listing>,
}

impl<'a> Rows<'a> {
    fn new(state: &'a State, listing: Rc<Listing>) -> Option<Self> {
        let covered = covered(state).filter(|it| !it.page.items.is_empty())?;
        Some(Self {
            state,
            covered,
            listing,
        })
    }

    fn item(&self, index: usize) -> Result<&'a Item, String> {
        let entry = self.covered.page.items.get(index);
        let entry = entry.ok_or_else(String::new)?;
        entry.as_ref().map_err(ToString::to_string)
    }

    fn link(&self, index: usize) -> Result<Control<Command>, String> {
        let item = self.item(index)?;
        let own = self.state.control(&Focus::View(InView::Item(item.id)));
        let own = own.ok_or_else(String::new)?;
        // What a tool is told after its name is all that a person sees of it.
        let parts = self.listing.parts[index].join(", ");
        Ok(Control {
            refused: refusal(&own.kind).map(ToString::to_string),
            about: Some(format!("{}, {parts}", item.ingest.as_str())),
            ..Control::new(own.label, own.kind.map(offered))
        })
    }
}

impl Many<Id, Command> for Rows<'_> {
    fn count(&self) -> usize {
        self.covered.page.items.len()
    }

    fn id(&self, index: usize) -> Id {
        match self.item(index) {
            Ok(item) => Id::View(InView::Item(item.id)),
            Err(_) => Id::Region(Region::Damaged(index)),
        }
    }

    fn index(&self, id: &Id) -> Option<usize> {
        match id {
            Id::View(InView::Item(item)) => self.listing.at.get(item).copied(),
            Id::Region(Region::Damaged(index)) => {
                Some(*index).filter(|it| *it < self.count() && self.item(*it).is_err())
            }
            _ => None,
        }
    }

    fn control(&self, index: usize) -> Control<Command> {
        self.link(index)
            .unwrap_or_else(|why| Control::inert(why, Role::Text))
    }

    fn version(&self) -> u64 {
        self.listing.edition
    }

    fn stop(&self) -> Option<usize> {
        None
    }

    fn is_passed(&self, index: usize) -> bool {
        self.item(index).is_err()
    }
}

impl Entries<Id, Command> for Rows<'_> {
    fn entry(&self, index: usize) -> Result<Row, String> {
        let item = self.item(index)?;
        let parts = &self.listing.parts[index];
        let more = parts.iter().enumerate().map(|(at, part)| {
            // When it was made goes to the next line whole.
            let is_last = at + 1 == parts.len();
            if is_last {
                part.replace(' ', "\u{a0}").into()
            } else {
                part.as_str().into()
            }
        });
        Ok(Row {
            mark: mark(&item.ingest),
            more: more.collect(),
            icon: Some(icon_of(Some(&item.item_type), &item.media_type)),
            ..Row::new(item.name.clone())
        })
    }
}

/// The page of items that shows.
fn covered(state: &State) -> Option<&Covered> {
    match state.view() {
        View::Context(view) => view.covered().shown(),
        _ => None,
    }
}

impl<F: Feed> Screen<F> {
    fn covered(&self) -> Option<&Covered> {
        covered(self.feed.state())
    }

    /// Declares the items that show, in a region of their own.
    pub(super) fn declare_items<'a>(&'a self, page: &mut Page<'a, Id, Command>) {
        let listing = self.listing();
        let rows = listing.and_then(|it| Rows::new(self.feed.state(), it));
        if let Some(rows) = rows {
            let listed = Region::Listed;
            page.open(Id::Region(listed), self.region(listed), Vec::new());
            self.here.items.declare(page, rows);
            page.close();
        }
    }

    /// Shows them in their place.
    pub(super) fn show_items(&mut self, ui: &mut Ui<'_, Id>, theme: &Theme, place: Rect) {
        ui.place(&Id::Region(Region::Listed), place);
        let margin = self.margin();
        let listing = self.listing();
        if let Some(rows) = listing.and_then(|it| Rows::new(self.feed.state(), it)) {
            self.here.items.show(ui, theme, (place, margin), &rows);
        }
    }

    /// What the items that show say, made once for each answer they come in.
    fn listing(&self) -> Option<Rc<Listing>> {
        let View::Context(view) = self.feed.state().view() else {
            return None;
        };
        let covered = view.covered().shown()?;
        let mut kept = self.listing.borrow_mut();
        let known = kept.as_ref().filter(|it| it.edition == view.edition());
        if let Some(known) = known {
            return Some(Rc::clone(known));
        }
        let made = Rc::new(Listing::new(
            view.edition(),
            covered,
            self.feed.state().zone(),
        ));
        *kept = Some(Rc::clone(&made));
        Some(made)
    }

    /// Finds the place of everything, from the top left of `inside` down.
    pub(super) fn arrange_items(
        &mut self,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        inside: Rect,
        tools: Vec<Id>,
    ) -> Placed {
        let (width, space) = (inside.width(), theme.space);
        let (mut placed, tools) = self.masthead(ui, width, tools);
        let mut top = placed.under_mast(theme);
        top = self.arrange_counted(ui, theme, (top, width), &mut placed) + space.xs2;

        let has = |id: InView| tools.contains(&Id::View(id));
        if has(InView::Reload) {
            let reload = Id::View(InView::Reload);
            let (wide, high) = self.size(ui, &reload, width);
            let place = Rect::sized(Point::new(0.0, top), wide, high);
            placed.controls.push((reload, place));
            top = place.bottom + space.xs2;
        }
        let page = self.covered().map(|it| (it.number(), it.page.size));
        self.here
            .turn_to(page.map(|(number, size)| Shows::Page(number, size)));
        let (foot, foot_height) = if has(InView::PageSize) {
            self.arrange_foot(ui, theme, width)
        } else {
            (Placed::default(), 0.0)
        };
        let listing = self.listing();
        if let Some(rows) = listing.and_then(|it| Rows::new(self.feed.state(), it)) {
            // As high as its items, so that the foot follows a short list, as in the web client.
            let free = inside.height() - top - foot_height;
            let room = self.room_of_rows(theme, inside, free);
            let high = self.here.items.fit(ui, theme, room, &rows);
            let place = Rect::sized(Point::new(-room.2, top), room.0, high);
            top = place.bottom;
            placed.items = Some(place);
        }
        placed.append(foot, top);
        placed.bottom = top + foot_height;
        placed
    }

    /// How wide a list is and how high at the most, where this much is `free` for it, and how far its words keep off its edges.
    /// It goes from one edge of the view to the other, while its words begin where all else in the view does.
    pub(super) fn room_of_rows(&self, theme: &Theme, inside: Rect, free: f32) -> (f32, f32, f32) {
        let margin = self.margin();
        let least = LEAST * theme.reading(theme.ink).line;
        let room = fit(theme.focus_reach, inside, free, least);
        let whole = inside.width() + 2.0 * margin;
        // Where the view scrolls too, its bar has the edge.
        let wide = if room > free {
            width_inside(whole)
        } else {
            whole
        };
        (wide, room, margin)
    }

    /// Finds the place of what is said over the list, and returns its bottom.
    fn arrange_counted(
        &self,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        (top, width): (f32, f32),
        placed: &mut Placed,
    ) -> f32 {
        let quiet = theme.small(theme.muted);
        let trouble = ui.control(&Id::Region(Region::Unlisted));
        let standing = ui.control(&Id::Region(Region::Standing));
        let mut job = match (&trouble, standing) {
            (Some(trouble), _) => {
                // What it is in the color of what failed, and why in quiet words.
                let why = trouble.name.strip_prefix(UNREAD).unwrap_or(&trouble.name);
                let mut job =
                    Job::new(UNREAD, theme.small(theme.danger.ink).weighing(theme.strong));
                job.push(why, quiet);
                job
            }
            (None, standing) => Job::new(standing.map_or("", |it| it.name.as_str()), quiet),
        };
        job.width = width;
        let words = ui.backend.lay(job);
        let bottom = top + words.height;
        let region = if trouble.is_some() {
            Region::Unlisted
        } else {
            Region::Standing
        };
        placed.says(ui, region, Point::new(0.0, top), words);
        bottom
    }

    /// Finds the place of what stands beneath the list, from its own top, and how high it is.
    fn arrange_foot(&self, ui: &mut Ui<'_, Id>, theme: &Theme, width: f32) -> (Placed, f32) {
        let space = theme.space;
        let gap = space.xs2;
        let mut foot = Placed::default();
        let rule = space.xs;
        foot.line = Some((rule, width));
        let top = rule + theme.width.thin + space.xs;
        let (field, high) = number_size(ui, theme, &self.number());
        let size = Id::View(InView::PageSize);
        let (wide, own) = stepper_inline_size(ui, theme, &size, f32::INFINITY);
        let first = Rect::sized(Point::new(0.0, top), wide, own);

        let paging = match self.feed.state().view() {
            View::Context(view) => view.paging(),
            _ => None,
        };
        let count = paging.and_then(|it| it.pages());
        let count = count.map(|it| ui.words(&format!("/ {it}"), theme.small(theme.muted)));
        let step = mark_button_size(ui, theme);
        let said = count.as_ref().map_or(0.0, |it| it.width.ceil() + gap);
        let all = 2.0 * (step.0 + gap) + field + said;
        let right = width;
        let is_beside = first.right + space.xs + all <= right;
        let line = if is_beside {
            Rect::new(right - all, top, right, top + own.max(high))
        } else {
            let top = first.bottom + space.xs;
            Rect::new((right - all).max(0.0), top, right, top + high)
        };
        let middle = line.center().y;
        let first = if is_beside {
            first.moved(0.0, (middle - first.center().y).round())
        } else {
            first
        };
        foot.controls.push((size, first));
        let mut left = line.left;
        let mut put = |wide: f32, high: f32| {
            let place = Rect::sized(Point::new(left, (middle - high / 2.0).round()), wide, high);
            left = place.right + gap;
            place
        };
        let place = put(step.0, step.1);
        foot.marks
            .push((Id::View(InView::PreviousPage), ARROWS[0], place));
        let place = put(field, high);
        foot.controls.push((Id::View(InView::PageNumber), place));
        if let Some(count) = count {
            let place = put(count.width.ceil(), count.height);
            foot.said.push((place.corner(), count));
        }
        let place = put(step.0, step.1);
        foot.marks
            .push((Id::View(InView::NextPage), ARROWS[1], place));
        (foot, line.bottom.max(first.bottom) + space.s)
    }

    /// The number of the page, as its field has it.
    pub(super) fn number(&self) -> String {
        match self.feed.state().view() {
            View::Context(view) => view.number(),
            _ => String::new(),
        }
    }
}
