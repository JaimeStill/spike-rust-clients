//! The items a context covers as they show: how many there are, each with what there is to say of it, and beneath them the
//! page's size, the steps to the next and the one before, and its number, in the web client's order. The head and the
//! foot stay while the items scroll.

use super::page::UNREAD;
use super::session::Placed;
use super::{Id, Region, Screen};
use crate::Feed;
use mikoshi_domain::id::ItemId;
use mikoshi_domain::items::{IngestState, Item, size_in_words};
use mikoshi_state::focus::InView;
use mikoshi_state::request::Covered;
use mikoshi_state::view::View;
use native_components::{Entry, Theme, entry_height, field_height, mark_button_size};
use native_components::{stepper_height, stepper_width};
use native_toolkit::{Color, Job, List, Point, Rect, Ui};

/// How many items show at the least. Where the window is too low for them between the head and the foot, all of it scrolls
/// as one, as a session does.
const LEAST: f32 = 2.0;
/// The arrows to the page before and the one after.
const ARROWS: [&str; 2] = ["\u{2039}", "\u{203a}"];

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

    /// What there is to say of an item beside its name and how it stands: its size, its media type with where it is placed
    /// below this context, and when it was made.
    fn parts(&self, item: &Item, below: Option<&[mikoshi_domain::contexts::Name]>) -> Vec<String> {
        let mut media_type = item.media_type.clone();
        if let Some(below) = below {
            let names: Vec<_> = below.iter().map(ToString::to_string).collect();
            media_type = format!("{media_type} \u{b7} in {}", names.join("/"));
        }
        let made = item.created.local(self.feed.state().zone()).in_words();
        vec![size_in_words(item.size), media_type, made]
    }

    fn item(&self, id: ItemId) -> Option<(&Item, Vec<String>)> {
        let covered = self.covered()?;
        let mut items = covered.page.items.iter().enumerate();
        let (index, item) = items.find_map(|(index, it)| {
            let item = it.as_ref().ok().filter(|it| it.id == id)?;
            Some((index, item))
        })?;
        let below = covered.below.get(index).and_then(|it| it.as_deref());
        Some((item, self.parts(item, below)))
    }

    /// What a tool is told of an item after its name, all that a person sees of it.
    pub(super) fn said_of_item(&self, id: ItemId) -> Option<String> {
        let (item, parts) = self.item(id)?;
        let said = std::iter::once(item.ingest.as_str().to_owned()).chain(parts);
        Some(said.collect::<Vec<_>>().join(", "))
    }

    pub(super) fn entry_of(&self, theme: &Theme, id: ItemId) -> Option<Entry> {
        let (item, parts) = self.item(id)?;
        Some(Entry {
            name: item.name.clone(),
            status: (item.ingest.as_str().to_owned(), tone(theme, &item.ingest)),
            parts,
        })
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
        let listed = self.arrange_entries(ui, theme, within.width());
        let (foot, foot_height) = if has(InView::PageSize) {
            self.arrange_foot(ui, theme, width)
        } else {
            (Placed::default(), 0.0)
        };
        if listed.bottom > 0.0 {
            let own = listed.entries.first().map_or(0.0, |(_, it)| it.height());
            let least = (LEAST * (own + space.xs3)).min(listed.bottom);
            let room = (inside.height() - top - foot_height).max(least).floor();
            let place = Rect::new(0.0, top, width, top + room);
            top = place.bottom;
            placed.listed = Some((place, Box::new(listed)));
        } else {
            // The foot stays where it is while there are none.
            top = top.max(inside.height() - foot_height).floor();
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

    /// Finds the place of each item in the part that scrolls, and of each that can't be read.
    fn arrange_entries(&self, ui: &mut Ui<'_, Id>, theme: &Theme, width: f32) -> Placed {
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
                    let Some(entry) = self.entry_of(theme, item.id) else {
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
        listed.bottom = top + reach;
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
        let wide = stepper_width(ui, theme, &size).min(width);
        let own = stepper_height(ui, theme, &size, wide);
        // Its words begin at its own space within, which stands where the web client's label does.
        let first = Rect::sized(Point::new(0.0, top), wide, own);

        let number = self.number();
        let digits = ui.words(&number, theme.control(theme.ink)).width;
        let digit = ui.words("0", theme.control(theme.ink)).width;
        let field = digits.max(3.0 * digit) + 2.0 * (space.xs2 + theme.width.thin) + 2.0;
        let count = self.covered().and_then(Covered::pages);
        let count = count.map(|it| ui.words(&format!("/ {it}"), theme.small(theme.muted)));
        let step = mark_button_size(ui, theme, ARROWS[0]);
        let said = count.as_ref().map_or(0.0, |it| it.width.ceil() + gap);
        let all = 2.0 * (step.0 + gap) + field.ceil() + said;
        let right = width - reach;
        let is_beside = wide + space.xs + all <= right;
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
        (foot, line.bottom.max(first.bottom))
    }

    /// The number of the page, as its field has it.
    pub(super) fn number(&self) -> String {
        match self.feed.state().view() {
            View::Context(view) => view.number(),
            _ => String::new(),
        }
    }
}
