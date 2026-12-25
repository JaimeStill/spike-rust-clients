//! The calls that wait for a person, at the end of what their agent has done: what each would do, whole, what is chosen on
//! it, and the button that sends that together with what is chosen on the others.
//!
//! They scroll with the conversation, as its last part, so a call is read as the words before it are, however long it is.
//!
//! An approval acts for the person, so nothing here moves under a press. What a choice opens has its room before anything
//! is chosen, and whatever a second press on the same spot finds, it isn't the button that sends. What a press on that
//! button sends is what the state had chosen as the page was made that takes the press in, which it checks once more. Where a
//! call went while the button was down, that is less than was drawn as the press began.

use super::places::TALK;
use super::session::{Measures, Placed};
use super::{Command, Id, Region, Screen};
use crate::Feed;
use mikoshi_domain::id::InteractionId;
use mikoshi_state::focus::{InCalls, InView, NOTE, Which};
use native_components::layout::{Length, Measure, Part, Room, parts_of};
use native_components::{Theme, check_size, named_height};
use native_interface::{Control, Text};
use native_surface::{Job, Laid, Point, Rect, Style};
use native_view::{List, Page, Ui};
use std::cell::RefCell;
use std::rc::Rc;

/// What stands where a choice opens more, before there is one.
const UNCHOSEN: &str = "Nothing chosen yet.";
/// How much of what a call was given is laid out in one piece, in bytes.
const PIECE: usize = 8 * 1024;
/// How many lines of a note show. The rest scrolls.
const LINES: u16 = 2;
/// How much of the view the first call takes at least as it comes: the words before it stay beside it.
const COMES: f32 = 0.5;

/// What of the calls that wait showed in the last frame.
#[derive(Default)]
pub(super) struct Cards {
    first: Option<InteractionId>,
    /// How much of the view the first takes as it comes into view, where it has come so that it does.
    share: Option<f32>,
    /// Whether that is said in the next frame, in which it has its place.
    is_due: bool,
    /// Whether a person has just come here by a link, as a notice is.
    has_arrived: bool,
}

impl Cards {
    /// Notes that a person has come here by a link. That leads to the first call that waits, wherever they had left the
    /// conversation: a place that is kept at its end would show the end of the last call.
    pub(super) fn arrive(&mut self) {
        self.has_arrived = true;
    }

    /// Takes in the first call that waits now, where the conversation `was_at_end`. Says whether the first is to
    /// be brought into view, once, and whether the conversation goes on without them, which is
    /// followed as before.
    pub(super) fn turn_to(
        &mut self,
        first: Option<InteractionId>,
        was_at_end: bool,
    ) -> (bool, bool) {
        let is_new = self.first != first;
        self.first = first;
        let has_arrived = std::mem::take(&mut self.has_arrived);
        if is_new || has_arrived {
            // Whoever is led to it has it from the top of the view, of which a low window may show no more than a strip.
            let share = if has_arrived { 1.0 } else { COMES };
            self.share = first.filter(|_| was_at_end || has_arrived).map(|_| share);
            self.is_due = self.share.is_some();
            return (false, is_new && was_at_end && first.is_none());
        }
        (std::mem::take(&mut self.is_due), false)
    }

    /// How much of the view the first takes, where it was brought into it, or is still to be.
    pub(super) fn share(&self) -> Option<f32> {
        self.share
    }

    /// Whether another frame has to come.
    pub(super) fn is_due(&self) -> bool {
        self.is_due
    }
}

/// Whether a control is of the calls that wait.
pub(super) fn is_decision(id: &Id) -> bool {
    matches!(
        id,
        Id::View(
            InView::Verdict(_)
                | InView::Always(_)
                | InView::Note(_)
                | InView::Undecided
                | InView::Decide
        )
    )
}

/// A text of any length as it is laid out, in pieces of which a frame draws those that show, and the card that it is in. Both
/// are kept, since a frame may not cost by how long the text is, nor by how many cards there are.
pub(super) struct Given {
    id: Which,
    said: Text,
    laid: RefCell<Option<Pieces>>,
    /// The call's card as it was last laid out, from its own corner, and by what.
    card: RefCell<Option<(CardLook, Rc<Placed>)>>,
}

/// All that a card is laid out by but its long text, by which [`Given`] is found. While that is the same, the card is.
#[derive(PartialEq)]
struct CardLook {
    parts: Part<Id>,
    /// What stands beside the box that allows always. It is measured by this, and the declaration has only its key.
    always: String,
    /// What was given is drawn in its ink, which no part has.
    theme: Theme,
    /// What a text is laid out in may arrive late.
    fonts: u64,
    width: f32,
}

/// What a text is laid out by: its style, its width, and the fonts there are.
type Look = (Style, f32, u64);
/// A text in the pieces it is laid out in.
type Pieces = (Look, Rc<[Rc<Laid>]>);

/// Says how large what one call's card is made of is, as it is laid out.
struct Card<'m, 'a, 'u, F> {
    measures: &'m mut Measures<'a, 'u, F>,
    /// What stands beside the box that allows always.
    always: &'m str,
    given: &'m Given,
}

impl<F: Feed> Measure<Id> for Card<'_, '_, '_, F> {
    fn lay(&mut self, job: Job) -> Rc<Laid> {
        self.measures.ui.backend.lay(job)
    }

    /// Known are the page's own controls, and what a choice may open, whether it is open or not.
    fn size(&mut self, id: &Id, room: Room) -> Option<(f32, f32)> {
        let Measures {
            screen, ui, width, ..
        } = &mut *self.measures;
        let (theme, width) = (&screen.theme, room.width().min(*width));
        Some(match id {
            Id::View(InView::Always(_)) => check_size(ui, theme, self.always, width),
            Id::View(InView::Note(_)) => (0.0, note_height(ui, theme, width)),
            Id::Region(Region::Part(InCalls::Given(_))) => {
                let pieces = self.given.lay(ui, theme, width);
                (0.0, pieces.iter().map(|it| it.height.ceil()).sum())
            }
            _ => return self.measures.size(id, room),
        })
    }
}

/// How high the note to the model is, with its name.
pub(super) fn note_height(ui: &mut Ui<'_, Id>, theme: &Theme, width: f32) -> f32 {
    named_height(ui, theme, (NOTE, width), LINES)
}

impl Given {
    /// Lays it out in pieces, one under the other, so that a frame draws those that show and no more.
    fn lay(&self, ui: &mut Ui<'_, Id>, theme: &Theme, width: f32) -> Rc<[Rc<Laid>]> {
        let style = theme.code(theme.ink);
        let look = (style.clone(), width, ui.backend.fonts());
        let mut kept = self.laid.borrow_mut();
        if let Some((_, laid)) = kept.as_ref().filter(|it| it.0 == look) {
            return Rc::clone(laid);
        }
        let mut lay = |text: &str| {
            let mut job = Job::new(text, style.clone());
            job.width = width;
            ui.backend.lay(job)
        };
        let mut pieces = Vec::new();
        let mut rest = self.said.as_str();
        while rest.len() > PIECE {
            let piece = &rest[..rest.floor_char_boundary(PIECE)];
            // It ends where the text breaks, or else where a line of it does.
            let (laid, next) = if let Some(end) = piece.rfind('\n') {
                (lay(&piece[..end]), end + 1)
            } else {
                let laid = lay(piece);
                let last = laid.lines().last().and_then(|it| it.stops.first());
                match last.map_or(0, |it| it.0) {
                    0 => (laid, piece.len()),
                    end => (lay(&piece[..end]), end),
                }
            };
            pieces.push(laid);
            rest = &rest[next..];
        }
        pieces.push(lay(rest));
        let pieces: Rc<[_]> = pieces.into();
        *kept = Some((look, Rc::clone(&pieces)));
        pieces
    }
}

impl<F: Feed> Screen<F> {
    /// The text of this call as it is laid out, made once for as long as the text shows.
    fn given(&self, id: Which, said: &Text, shown: &[Which]) -> Rc<Given> {
        let mut kept = self.given.borrow_mut();
        if let Some(own) = kept.iter().find(|it| it.id == id && it.said == *said) {
            return Rc::clone(own);
        }
        kept.retain(|it| it.id != id && shown.contains(&it.id));
        let made = Rc::new(Given {
            id,
            said: said.clone(),
            laid: RefCell::default(),
            card: RefCell::default(),
        });
        kept.push(Rc::clone(&made));
        made
    }

    /// The first call that shows.
    pub(super) fn first_card(&self) -> Option<InteractionId> {
        self.feed.state().calls().0.first().map(|it| it.id)
    }

    /// Declares the calls, as the state has them.
    pub(super) fn declare_decisions(&self, page: &mut Page<'_, Id, Command>) {
        let name = |of| match of {
            Ok(control) => Id::View(control),
            Err(InCalls::All) => Id::Region(Region::Decisions),
            Err(InCalls::Call((id, 0))) => Id::Region(Region::Ask(id)),
            Err(InCalls::Told((id, 0))) => Id::Region(Region::Asked(id)),
            Err(InCalls::Count) => Id::Region(Region::Count),
            Err(part) => Id::Region(Region::Part(part)),
        };
        let state = self.feed.state();
        state.declare_calls(page, TALK, &name, super::names::offered);
    }

    /// Finds the place of them, from the end of the conversation down, where that is this wide.
    pub(super) fn arrange_decisions(
        &self,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        width: f32,
    ) -> Option<Placed> {
        let all = Id::Region(Region::Decisions);
        ui.control(&all)?;
        let mut placed = Placed::default();
        let (space, gap) = (theme.space, theme.space.xs2);
        let (across, _) = List::<u8, ()>::divide(Rect::new(0.0, 0.0, width, 0.0));
        let right = (across.width() - space.s).max(space.s + 1.0);
        let row = Rect::new(space.s, 0.0, right, 0.0);
        let mut top = gap;
        let calls = ui.inside(&all).filter_map(|(_, id, _)| match id {
            Id::Region(Region::Ask(id)) => Some((*id, 0)),
            Id::Region(Region::Part(InCalls::Call(which))) => Some(*which),
            _ => None,
        });
        let calls: Vec<_> = calls.collect();
        for call in &calls {
            let card = self.arrange_card(ui, *call, &calls, row.width());
            placed.take_in(&card, (row.left, top));
            top += card.bottom + gap;
        }
        if let Some(count) = ui.control(&Id::Region(Region::Count)) {
            top = self.arrange_count(ui, theme, &mut placed, &count.name, (row, top)) + gap;
        }
        placed
            .regions
            .insert(0, (all, Rect::new(row.left, 0.0, row.right, top)));
        placed.bottom = top.ceil();
        Some(placed)
    }

    /// Finds the place of one card's parts, from its own corner, or knows it from the last frame.
    fn arrange_card(
        &self,
        ui: &mut Ui<'_, Id>,
        call: Which,
        calls: &[Which],
        width: f32,
    ) -> Rc<Placed> {
        let whole = Id::Region(match call {
            (id, 0) => Region::Ask(id),
            which => Region::Part(InCalls::Call(which)),
        });
        let id = call.0;
        let said = Id::Region(Region::Part(InCalls::Given(call)));
        let said = ui
            .control(&said)
            .map(|it| it.name.clone())
            .unwrap_or_default();
        let given = self.given(call, &said, calls);
        let page: Vec<_> = ui.inside(&whole).map(|(_, id, _)| id.clone()).collect();
        let document = ui
            .inside(&whole)
            .map(|(depth, id, own)| (depth, id.clone(), own));
        let inside = parts_of(document, |id, own, inside| self.part(id, own, inside));
        let look = CardLook {
            parts: self.card(whole, inside, id),
            always: self.feed.state().always_name(id),
            theme: self.theme.clone(),
            fonts: ui.backend.fonts(),
            width,
        };
        if let Some((own, placed)) = &*given.card.borrow()
            && *own == look
        {
            return Rc::clone(placed);
        }
        let card = &mut Card {
            measures: &mut self.measures(ui, (width, f32::INFINITY)),
            always: &look.always,
            given: &given,
        };
        let places = self.laid(look.parts.clone(), &page, card, width);
        let mut placed = Placed::of(&places);
        placed
            .boxes
            .push(Rect::new(0.0, 0.0, width, places.height()));
        for (id, place) in &placed.regions {
            if matches!(id, Id::Region(Region::Part(InCalls::Given(_)))) {
                let mut at = place.corner();
                for piece in given.lay(ui, &self.theme, place.width()).iter() {
                    placed.pieces.push((at, Rc::clone(piece)));
                    at = at.moved(0.0, piece.height.ceil());
                }
            }
        }
        placed.pieces.append(&mut placed.said);
        placed.outlines = self.outlines(&places).collect();
        let placed = Rc::new(placed);
        *given.card.borrow_mut() = Some((look, Rc::clone(&placed)));
        placed
    }

    /// How each thing on a card looks, with what is in it.
    fn part(&self, id: &Id, own: &Control<()>, inside: Vec<Part<Id>>) -> Part<Id> {
        let theme = &self.theme;
        let words = |style| Part::words(Job::new(&own.name, style)).key(id.clone());
        match id {
            Id::Region(Region::Asked(_) | Region::Part(InCalls::Told(_))) => {
                let all = Part::column().gap(theme.space.xs3).with(inside);
                all.key(id.clone()).margin_bottom(theme.space.xs3)
            }
            Id::Region(Region::Part(part)) => match part {
                InCalls::Given(_) => Part::named(id.clone()),
                InCalls::Tool(_) => words(theme.code(theme.success.ink)),
                InCalls::Whose(_) | InCalls::Later(_) => words(theme.small(theme.muted)),
                InCalls::Warning(..) | InCalls::Twice(_) => words(theme.small(theme.danger.ink)),
                _ => words(theme.small(theme.ink)),
            },
            _ => Part::named(id.clone())
                .width(Length::Share(1.0))
                .margin_top(theme.space.xs2),
        }
    }

    /// One call: what it is and what it was given, over what can be chosen on it. What a choice opens, the box that allows
    /// always or the note, is there from the start, one over the other, and what isn't chosen is hidden: so it has the room of the
    /// highest, and what follows stays where it is.
    fn card(&self, whole: Id, mut inside: Vec<Part<Id>>, call: InteractionId) -> Part<Id> {
        let (theme, space) = (&self.theme, self.theme.space);
        let quiet = theme.small(theme.muted);
        let [verdict, always, note] = [
            InView::Verdict(call),
            InView::Always(call),
            InView::Note(call),
        ]
        .map(Id::View);
        let has = |id: &Id| inside.iter().any(|it| it.name() == Some(id));
        let [can_choose, is_always, is_noted] = [&verdict, &always, &note].map(has);
        inside.retain(|it| ![Some(&always), Some(&note)].contains(&it.name()));
        let adds = self.feed.state().allows(call);
        let adds = Part::words(Job::new(
            adds.map(|it| it.to_string()).unwrap_or_default(),
            quiet.clone(),
        ));
        let more = Part::stack().margin_top(space.xs2).with([
            // What it adds stands before the box, so that whoever comes down to the box has passed it.
            Part::column()
                .with([adds, Part::named(always)])
                .hidden(!is_always),
            Part::column().with([Part::named(note)]).hidden(!is_noted),
            Part::words(Job::new(UNCHOSEN, quiet)).hidden(is_always || is_noted),
        ]);
        let card = Part::column()
            .key(whole)
            .padding(space.xs, space.xs)
            .with(inside);
        card.with(can_choose.then_some(more))
    }

    /// Finds the place of what stands under them all: how many are chosen on, and the button at the end, on one row where
    /// there is room for one.
    fn arrange_count(
        &self,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        placed: &mut Placed,
        count: &str,
        (row, top): (Rect, f32),
    ) -> f32 {
        let gap = theme.space.xs2;
        let mut job = Job::new(count, theme.small(theme.muted));
        job.width = row.width();
        let words = ui.backend.lay(job);
        let (wide, high) = (words.width.ceil(), words.height.ceil());
        let ids = [InView::Undecided, InView::Decide].map(Id::View);
        let there: Vec<Id> = ids
            .into_iter()
            .filter(|id| ui.control(id).is_some())
            .collect();
        let sizes: Vec<_> = there
            .iter()
            .map(|id| self.size(ui, id, row.width()))
            .collect();
        let all: f32 = sizes.iter().map(|it| it.0 + gap).sum();
        let mut said = Rect::sized(Point::new(row.left, top), wide, high);
        let bottom = if wide + all <= row.width() {
            let tallest = sizes.iter().map(|it| it.1).fold(high, f32::max);
            let mut left = row.right - all + gap;
            for (id, (wide, high)) in there.into_iter().zip(sizes) {
                let corner = Point::new(left, top + (tallest - high) / 2.0);
                placed.controls.push((id, Rect::sized(corner, wide, high)));
                left += wide + gap;
            }
            said = said.moved(0.0, ((tallest - high) / 2.0).round());
            top + tallest
        } else {
            let mut at = said.bottom + gap;
            for (id, (wide, high)) in there.into_iter().zip(sizes) {
                placed
                    .controls
                    .push((id, Rect::sized(Point::new(row.left, at), wide, high)));
                at += high + gap;
            }
            at - gap
        };
        placed.said.push((said.corner(), words));
        placed.regions.push((Id::Region(Region::Count), said));
        bottom
    }
}
