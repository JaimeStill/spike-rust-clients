//! The items a context covers as they show: how many there are, each with what there is to say of it, and beneath them the
//! page's size, the steps to the next and the one before, and its number, in the web client's order. The head and the
//! foot stay while the items scroll.

use super::page::UNREAD;
use super::session::Placed;
use super::{Id, Region, Screen};
use crate::Feed;
use mikoshi_domain::id::ItemId;
use mikoshi_domain::items::{IngestState, size_in_words};
use mikoshi_domain::time::Zone;
use mikoshi_state::focus::InView;
use mikoshi_state::request::Covered;
use mikoshi_state::view::View;
use native_components::glyph::octicons;
use native_components::{
    Entry, Theme, entry_height, field_height, mark_button_size, stepper_inline_size,
};
use native_toolkit::{Color, Job, List, Point, Rect, Segment, Ui};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

/// How many lines the items show at the least, as many as two of them have on a phone. Where the window is too low for them between the head and the foot, all of it scrolls
/// as one, as a session does.
const LEAST: f32 = 6.0;
/// The arrows to the page before and the one after.
const ARROWS: [&[Segment]; 2] = [octicons::CHEVRON_LEFT, octicons::CHEVRON_RIGHT];

/// The color of how an ingest stands, as the web client tells it.
fn tone(theme: &Theme, ingest: &IngestState) -> Color {
    match ingest {
        IngestState::Running => theme.accent.ink,
        IngestState::Completed => theme.success.ink,
        IngestState::Incomplete => theme.warning.ink,
        IngestState::Failed => theme.danger.ink,
        _ => theme.muted,
    }
}

/// What an item says.
struct Said {
    name: String,
    ingest: IngestState,
    /// Beside its name and how it stands: its size, its media type with where it is placed below this context, and when
    /// it was made.
    parts: Vec<String>,
}

/// The items on view as a person reads them, and where each goes. Formatting and laying out a hundred costs more than
/// a frame has, so both are kept as long as the items are, and the places as long as the width and the look are too.
pub(super) struct Listing {
    /// Which answer they came in ([`ContextView::edition`](mikoshi_state::view::ContextView::edition)).
    edition: u64,
    said: HashMap<ItemId, Said>,
    placed: RefCell<Option<(f32, Theme, Rc<Placed>)>>,
}

impl Listing {
    fn new(edition: u64, covered: &Covered, zone: &Zone) -> Self {
        let items = covered.page.items.iter().enumerate();
        let said = items.filter_map(|(index, item)| {
            let item = item.as_ref().ok()?;
            let mut media_type = item.media_type.clone();
            if let Some(below) = covered.below.get(index).and_then(Option::as_ref) {
                let names: Vec<_> = below.iter().map(ToString::to_string).collect();
                media_type = format!("{media_type} \u{b7} in {}", names.join("/"));
            }
            let made = item.created.local(zone).in_words();
            let said = Said {
                name: item.name.clone(),
                ingest: item.ingest.clone(),
                parts: vec![size_in_words(item.size), media_type, made],
            };
            Some((item.id, said))
        });
        Self {
            edition,
            said: said.collect(),
            placed: RefCell::new(None),
        }
    }

    /// What a tool is told of an item after its name, all that a person sees of it.
    pub(super) fn told(&self, id: ItemId) -> Option<String> {
        let said = self.said.get(&id)?;
        Some(format!(
            "{}, {}",
            said.ingest.as_str(),
            said.parts.join(", ")
        ))
    }

    /// An item as an entry.
    pub(super) fn entry(&self, theme: &Theme, id: ItemId) -> Option<Entry> {
        let said = self.said.get(&id)?;
        Some(Entry {
            name: said.name.clone(),
            status: (said.ingest.as_str().to_owned(), tone(theme, &said.ingest)),
            parts: said.parts.clone(),
        })
    }
}

impl<F: Feed> Screen<F> {
    fn covered(&self) -> Option<&Covered> {
        match self.feed.state().view() {
            View::Context(view) => view.covered().shown(),
            _ => None,
        }
    }

    /// Why the item at this place of the list can't be read, if it can't.
    pub(super) fn damaged(&self, index: usize) -> Option<String> {
        let entry = self.covered()?.page.items.get(index)?;
        entry.as_ref().err().map(ToString::to_string)
    }

    /// The places in the list of the items that can't be read.
    pub(super) fn all_damaged(&self) -> Vec<usize> {
        let items = self.covered().into_iter().flat_map(|it| &it.page.items);
        let damaged = items.enumerate().filter(|(_, it)| it.is_err());
        damaged.map(|(index, _)| index).collect()
    }

    /// What the items that show say, made once for each answer they come in.
    pub(super) fn listing(&self) -> Option<Rc<Listing>> {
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
        let (width, space, reach) = (inside.width(), theme.space, theme.focus_reach);
        let (mut placed, tools) = self.masthead(ui, theme, width, tools);
        let mut top = placed.rule + space.s;
        // The heading that a person comes to is this one, and not the path.
        let head = Id::View(InView::Top);
        placed.controls.retain(|(id, _)| *id != head);
        let name = ui.control(&head).map(|it| it.name).unwrap_or_default();
        let words = ui.words(&name, theme.title(theme.size.xl2));
        let place = Rect::sized(Point::new(0.0, top), words.width.ceil(), words.height);
        placed.controls.push((head, place));
        placed.said.push((place.corner(), words));
        top = place.bottom + space.xs2;
        top = self.arrange_counted(ui, theme, (top, width), &mut placed) + space.xs2;

        let has = |id: InView| tools.contains(&Id::View(id));
        if has(InView::Reload) {
            let reload = Id::View(InView::Reload);
            let (wide, high) = self.size(ui, &reload, 0.0);
            let place = Rect::sized(Point::new(reach, top), wide, high);
            placed.controls.push((reload, place));
            top = place.bottom + space.xs2;
        }
        // Beside the scroll bar.
        let (within, _) = List::<u8, ()>::divide(Rect::new(0.0, 0.0, width, 0.0));
        let listed = self.entries(ui, theme, within.width());
        let page = self.covered().map(|it| (it.number(), it.page.size));
        self.here.turn_to(page);
        let (foot, foot_height) = if has(InView::PageSize) {
            self.arrange_foot(ui, theme, width)
        } else {
            (Placed::default(), 0.0)
        };
        if listed.bottom > 0.0 {
            let least = LEAST * theme.reading(theme.ink).line;
            // As high as its items, so that the foot follows a short list, as in the web client.
            let room = (inside.height() - top - foot_height).max(least);
            let room = room.min(listed.bottom).floor();
            let place = Rect::new(0.0, top, width, top + room);
            top = place.bottom;
            placed.listed = Some((place, listed));
        }
        placed.append(foot, top);
        placed.bottom = top + foot_height;
        placed
    }

    /// Finds the place of what is said over the list, and returns its bottom.
    fn arrange_counted(
        &self,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        (top, width): (f32, f32),
        placed: &mut Placed,
    ) -> f32 {
        let reach = theme.focus_reach;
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
            (None, standing) => Job::new(standing.map(|it| it.name).unwrap_or_default(), quiet),
        };
        job.width = width - 2.0 * reach;
        let words = ui.backend.lay(job);
        let bottom = top + words.height;
        placed.said.push((Point::new(reach, top), words));
        bottom
    }

    /// The place of each item in the part that scrolls, and of each that can't be read, as they were found last where
    /// nothing has changed since.
    fn entries(&self, ui: &mut Ui<'_, Id>, theme: &Theme, width: f32) -> Rc<Placed> {
        let Some(listing) = self.listing() else {
            return Rc::default();
        };
        let mut kept = listing.placed.borrow_mut();
        if let Some((own, look, placed)) = kept.as_ref()
            && (*own, look) == (width, theme)
        {
            return Rc::clone(placed);
        }
        let placed = Rc::new(self.arrange_entries(ui, theme, &listing, width));
        *kept = Some((width, theme.clone(), Rc::clone(&placed)));
        placed
    }

    fn arrange_entries(
        &self,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        listing: &Listing,
        width: f32,
    ) -> Placed {
        let mut listed = Placed::default();
        let (reach, gap) = (theme.focus_reach, theme.space.xs3);
        let Some(covered) = self.covered().filter(|it| !it.page.items.is_empty()) else {
            return listed;
        };
        let across = width - 2.0 * reach;
        let mut top = reach + gap;
        for item in &covered.page.items {
            match item {
                Ok(item) => {
                    let Some(entry) = listing.entry(theme, item.id) else {
                        continue;
                    };
                    let high = entry_height(ui, theme, &entry, across);
                    let place = Rect::sized(Point::new(reach, top), across, high);
                    listed
                        .entries
                        .push((Id::View(InView::Item(item.id)), place));
                    top = place.bottom + gap;
                }
                Err(unreadable) => {
                    let mut job = Job::new(unreadable.to_string(), theme.small(theme.danger.ink));
                    job.width = across;
                    let words = ui.backend.lay(job);
                    let bottom = top + words.height;
                    listed.said.push((Point::new(reach, top), words));
                    top = bottom + gap;
                }
            }
        }
        listed.bottom = (top + reach).ceil();
        listed
    }

    /// Finds the place of what stands beneath the list, from its own top, and how high it is.
    fn arrange_foot(&self, ui: &mut Ui<'_, Id>, theme: &Theme, width: f32) -> (Placed, f32) {
        let (space, reach) = (theme.space, theme.focus_reach);
        let gap = space.xs2;
        let mut foot = Placed::default();
        let rule = space.xs;
        foot.line = Some(rule);
        let top = rule + theme.width.thin + space.xs;
        let high = field_height(theme, 1, false);
        let size = Id::View(InView::PageSize);
        let (wide, own) = stepper_inline_size(ui, theme, &size);
        let first = Rect::sized(Point::new(reach, top), wide, own);

        let number = self.number();
        let digits = ui.words(&number, theme.control(theme.ink)).width;
        let digit = ui.words("0", theme.control(theme.ink)).width;
        let field = digits.max(3.0 * digit) + 2.0 * (space.xs2 + theme.width.thin) + 2.0;
        let count = self.covered().and_then(Covered::pages);
        let count = count.map(|it| ui.words(&format!("/ {it}"), theme.small(theme.muted)));
        let step = mark_button_size(ui, theme);
        let said = count.as_ref().map_or(0.0, |it| it.width.ceil() + gap);
        let all = 2.0 * (step.0 + gap) + field.ceil() + said;
        let right = width - reach;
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
        let place = put(field.ceil(), high);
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
