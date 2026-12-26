//! The items a context covers as they show: how many there are, each with what there is to say of it, and beneath them the
//! page's size, the steps to the next and the one before, and its number, in the web client's order. The head and the
//! foot stay while the items scroll.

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
use native_components::{
    Entries, Entry, Theme, field_height, mark_button_size, stepper_inline_size,
};
use native_interface::aria::Role;
use native_interface::{Control, Many};
use native_surface::{Color, Job, Point, Rect, Segment};
use native_view::{Page, Ui};
use std::collections::HashMap;
use std::rc::Rc;

/// How many lines the items show at the least, as many as two of them have on a phone. Where the window is
/// too low for them between the head and the foot, all of it scrolls as one, as a session does.
pub(super) const LEAST: f32 = 6.0;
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

/// The items on view as a person reads them. Formatting a hundred is work, so it is kept as long as the items are.
pub(super) struct Listing {
    /// Which answer they came in ([`ContextView::edition`](mikoshi_state::view::ContextView::edition)).
    edition: u64,
    /// The place of each.
    at: HashMap<ItemId, usize>,
    /// Beside the name of each and how it stands: its size, its kind with where it is placed below this context,
    /// and when it was made. Nothing of one that can't be read.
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
            let mut media_type = name_of(&item.media_type);
            if let Some(below) = covered.below.get(index).and_then(Option::as_ref) {
                let names: Vec<_> = below.iter().map(ToString::to_string).collect();
                media_type = format!("{media_type} \u{b7} in {}", names.join("/"));
            }
            let made = item.created.local(zone).in_words();
            vec![size_in_words(item.size), media_type, made]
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
    theme: &'a Theme,
}

impl<'a> Rows<'a> {
    fn new(state: &'a State, listing: Rc<Listing>, theme: &'a Theme) -> Option<Self> {
        let covered = covered(state).filter(|it| !it.page.items.is_empty())?;
        Some(Self {
            state,
            covered,
            listing,
            theme,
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
    fn entry(&self, index: usize) -> Result<Entry, String> {
        let item = self.item(index)?;
        Ok(Entry {
            name: item.name.clone().into(),
            status: (
                item.ingest.as_str().to_owned(),
                tone(self.theme, &item.ingest),
            ),
            parts: self.listing.parts[index]
                .iter()
                .cloned()
                .map(Into::into)
                .collect(),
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
        let rows = listing.and_then(|it| Rows::new(self.feed.state(), it, &self.theme));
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
        let listing = self.listing();
        if let Some(rows) = listing.and_then(|it| Rows::new(self.feed.state(), it, theme)) {
            self.here.items.show(ui, theme, place, &rows);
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
        let (width, space, reach) = (inside.width(), theme.space, theme.focus_reach);
        let (mut placed, tools) = self.masthead(ui, width, tools);
        let mut top = placed.rule + space.s;
        // The heading that a person comes to is this one, and not the path.
        let head = Id::View(InView::Top);
        placed.controls.retain(|(id, _)| *id != head);
        let name = ui.control(&head).map_or("", |it| it.name.as_str());
        let words = ui.words(name, theme.title(theme.size.xl2));
        let place = Rect::sized(Point::new(0.0, top), words.width.ceil(), words.height);
        placed.controls.push((head, place));
        placed.said.push((place.corner(), words));
        top = place.bottom + space.xs2;
        top = self.arrange_counted(ui, theme, (top, width), &mut placed) + space.xs2;

        let has = |id: InView| tools.contains(&Id::View(id));
        if has(InView::Reload) {
            let reload = Id::View(InView::Reload);
            let (wide, high) = self.size(ui, &reload, width - 2.0 * reach);
            let place = Rect::sized(Point::new(reach, top), wide, high);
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
        if let Some(rows) = listing.and_then(|it| Rows::new(self.feed.state(), it, theme)) {
            let least = LEAST * theme.reading(theme.ink).line;
            // As high as its items, so that the foot follows a short list, as in the web client.
            let room = fit(
                theme.focus_reach,
                inside,
                inside.height() - top - foot_height,
                least,
            );
            let high = self.here.items.fit(ui, theme, (width, room), &rows);
            let place = Rect::new(0.0, top, width, top + high);
            top = place.bottom;
            placed.items = Some(place);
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
            (None, standing) => Job::new(standing.map_or("", |it| it.name.as_str()), quiet),
        };
        job.width = width - 2.0 * reach;
        let words = ui.backend.lay(job);
        let bottom = top + words.height;
        let region = if trouble.is_some() {
            Region::Unlisted
        } else {
            Region::Standing
        };
        placed.says(ui, region, Point::new(reach, top), words);
        bottom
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
        let (wide, own) = stepper_inline_size(ui, theme, &size, f32::INFINITY);
        let first = Rect::sized(Point::new(reach, top), wide, own);

        let number = self.number();
        let digits = ui.words(&number, theme.control(theme.ink)).width;
        let digit = ui.words("0", theme.control(theme.ink)).width;
        let field = digits.max(3.0 * digit) + 2.0 * (space.xs2 + theme.width.thin) + 2.0;
        let paging = match self.feed.state().view() {
            View::Context(view) => view.paging(),
            _ => None,
        };
        let count = paging.and_then(|it| it.pages());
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
