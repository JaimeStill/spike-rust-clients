//! The calls that wait for a person, at the end of what their agent has done: what each would do, whole, what is chosen on
//! it, and the button that sends that together with what is chosen on the others.
//!
//! They scroll with the conversation, as its last part, so a call is read as the words before it are, however long it is.
//!
//! An approval acts for the person, so nothing here moves under a press. What a choice opens has its room before anything
//! is chosen, and whatever a second press on the same spot finds, it isn't the button that sends. What a press on that
//! button sends is what the state had chosen as the page was made that takes the press in, which it checks once more. Where a
//! call went while the button was down, that is less than was drawn as the press began.

use super::page::Leave;
use super::session::{Measures, Placed};
use super::{Command, Id, Region, Screen};
use crate::Feed;
use mikoshi_domain::chat::{Decision, Pending};
use mikoshi_domain::hidden::marked_strictly;
use mikoshi_domain::id::InteractionId;
use mikoshi_domain::legible;
use mikoshi_state::focus::{Focus, InView, NOTE};
use mikoshi_state::view::View;
use native_components::layout::{Length, Measure, Part, Room};
use native_components::{Theme, check_size, named_height};
use native_interface::aria::Role;
use native_interface::{Control, Stop};
use native_surface::{Job, Laid, Point, Rect, Style};
use native_view::{List, Page, Ui};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

/// What is said of a call that can't be decided yet.
const LATER: &str = "Decidable once the answer stops.";
/// What is said of a call that can't be decided at all, since the service gave its id to another too.
const TWICE: &str = "Another call that waits has the same id, so this one can't be decided here.";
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

fn is_of(id: &Id, ask: InteractionId) -> bool {
    matches!(id, Id::View(InView::Verdict(it) | InView::Always(it) | InView::Note(it)) if *it == ask)
}

/// Which controls of the state's are a call's own, in its order.
fn own_controls(controls: &[Focus], ask: InteractionId) -> impl Iterator<Item = &Focus> {
    let is_own =
        move |at: &&Focus| matches!(at, Focus::View(it) if is_of(&Id::View(it.clone()), ask));
    controls.iter().filter(is_own)
}

/// What a call was given, as it shows. It is kept, since a frame may not cost by how long that is.
pub(super) struct Given {
    id: InteractionId,
    /// As the model wrote it.
    given: Arc<str>,
    is_json: bool,
    /// All of it, set out.
    said: String,
    laid: RefCell<Option<Pieces>>,
    /// The call's card as it was last laid out, from its own corner, and by what.
    card: RefCell<Option<(CardLook, Rc<Placed>)>>,
}

/// Whether a call can be decided as it shows.
#[derive(Clone, Copy, PartialEq)]
enum Stands {
    Open,
    /// Its agent hasn't ended yet.
    Later,
    /// Its id is another call's as well.
    Twice,
}

impl Stands {
    /// Why it can't be decided, and whether that is a warning.
    fn why_not(self) -> Option<(&'static str, bool)> {
        match self {
            Self::Open => None,
            Self::Later => Some((LATER, false)),
            Self::Twice => Some((TWICE, true)),
        }
    }
}

/// All that a card is laid out by but what the call was given, which has a card of its own. While that is the same, the card
/// is: laying one out takes longer than all else that a call costs a frame, and any number of them may wait.
///
/// Two things aren't here, since the parts change with each: the choice, which is as large as its options and the tool's name
/// make it, and which controls the page has, by which the parts are declared.
#[derive(PartialEq)]
struct CardLook {
    parts: Part<Of>,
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

/// What a card is made of: what has a name on the page, and what the call was given.
#[derive(Clone, Debug, PartialEq)]
enum Of {
    Id(Id),
    Given,
}

/// Says how large what one call's card is made of is, as it is laid out.
struct Card<'m, 'a, 'u, F> {
    measures: &'m mut Measures<'a, 'u, F>,
    /// What stands beside the box that allows always.
    always: &'m str,
    given: &'m Given,
}

impl<F: Feed> Measure<Of> for Card<'_, '_, '_, F> {
    fn lay(&mut self, job: Job) -> Rc<Laid> {
        self.measures.ui.backend.lay(job)
    }

    /// Known are the page's own controls, and what a choice may open, whether it is open or not. The width of what is as wide
    /// as its room is nothing here, and no room is wider than the card: a text of any length is laid out for no other.
    fn size(&mut self, key: &Of, room: Room) -> Option<(f32, f32)> {
        let Measures {
            screen, ui, width, ..
        } = &mut *self.measures;
        let width = match room {
            Room::Px(room) => room.min(*width),
            Room::MinContent | Room::MaxContent => *width,
        };
        let theme = &screen.theme;
        Some(match key {
            Of::Id(Id::View(InView::Always(_))) => check_size(ui, theme, self.always, width),
            Of::Id(Id::View(InView::Note(_))) => (0.0, note_height(ui, theme, width)),
            Of::Id(id) => return self.measures.size(id, room),
            Of::Given => {
                let pieces = self.given.lay(ui, theme, width);
                (0.0, pieces.iter().map(|it| it.height.ceil()).sum())
            }
        })
    }
}

/// How high the note to the model is, with its name.
pub(super) fn note_height(ui: &mut Ui<'_, Id>, theme: &Theme, width: f32) -> f32 {
    named_height(ui, theme, (NOTE, width), LINES)
}

impl Given {
    fn of(ask: &Pending) -> Self {
        let given = Arc::clone(&ask.call.arguments);
        let json = legible::json(&given);
        let is_empty = given.trim().is_empty();
        Self {
            id: ask.id,
            is_json: json.is_some() || is_empty,
            said: match json {
                Some(json) => json,
                None if is_empty => "No arguments.".to_owned(),
                None => legible::plain(&given).into_owned(),
            },
            given,
            laid: RefCell::default(),
            card: RefCell::default(),
        }
    }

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
    /// What a call was given, made once for as long as the call shows.
    fn given(&self, ask: &Pending) -> Rc<Given> {
        let mut kept = self.given.borrow_mut();
        let known = kept.iter().position(|it| it.id == ask.id);
        if let Some(own) = known.map(|at| &kept[at])
            && own.given == ask.call.arguments
        {
            return Rc::clone(own);
        }
        let shown = self.cards().0;
        kept.retain(|it| it.id != ask.id && shown.iter().any(|own| own.id == it.id));
        let made = Rc::new(Given::of(ask));
        kept.push(Rc::clone(&made));
        made
    }

    /// The calls of the agent that shows: those to decide, or while an answer goes on those it will wait with.
    fn cards(&self) -> (Vec<&Pending>, bool) {
        let state = self.feed.state();
        let (View::Session(view), Some(chat)) = (state.view(), state.shown_chat()) else {
            return (Vec::new(), true);
        };
        let asks = chat.asks(view.agent);
        if asks.is_empty() {
            return (chat.asks_later(view.agent), false);
        }
        (asks, true)
    }

    /// How one of the [cards](Self::cards) stands, where they are open or not.
    fn stands(&self, ask: &Pending, is_open: bool) -> Stands {
        let chat = self.feed.state().shown_chat();
        match is_open {
            false => Stands::Later,
            true if chat.is_some_and(|chat| chat.takes_choices(ask)) => Stands::Open,
            true => Stands::Twice,
        }
    }

    /// Whether any call waits, on whichever side.
    pub(super) fn has_decisions(&self) -> bool {
        !self.cards().0.is_empty() || self.chosen_count().is_some()
    }

    /// The first call that shows.
    pub(super) fn first_card(&self) -> Option<InteractionId> {
        self.cards().0.first().map(|it| it.id)
    }

    /// What a call is of, and whose it is.
    fn card_title(&self, ask: &Pending) -> (String, String) {
        let whose = self.feed.state().whose(ask).unwrap_or_default();
        (marked_strictly(&ask.call.name), whose)
    }

    fn card_name(&self, ask: &Pending) -> String {
        let (tool, whose) = self.card_title(ask);
        format!("{tool}, {whose}")
    }

    /// What there is to know of a call before its arguments, and whether that is a warning.
    fn card_notes(&self, ask: &Pending) -> Vec<(String, bool)> {
        let state = self.feed.state();
        let mut notes = Vec::new();
        if state.lists_tool(ask) == Some(false) {
            let tool = marked_strictly(&ask.call.name);
            let said =
                format!("The service lists no tool called {tool}: what it does isn't known.");
            notes.push((said, true));
        }
        if let Some(target) = ask.target() {
            notes.push((format!("target: {}", state.called(target)), false));
        }
        if let Some(key) = ask.twice() {
            let said = format!(
                "\u{201c}{}\u{201d} stands twice in its arguments. Which of the two counts isn't known.",
                marked_strictly(key)
            );
            notes.push((said, true));
        }
        if !self.given(ask).is_json {
            let said = "Its arguments can't be read as JSON. They show as they were written.";
            notes.push((said.to_owned(), true));
        }
        notes
    }

    /// What is told of a call: all that shows of it.
    fn card_said(&self, ask: &Pending, stands: Stands) -> String {
        let mut said: Vec<String> = self.card_notes(ask).into_iter().map(|it| it.0).collect();
        said.push(self.given(ask).said.clone());
        said.extend(stands.why_not().map(|(why, _)| why.to_owned()));
        said.join("\n")
    }

    /// How many of the calls are chosen on, and once all are what was chosen, each call counted once; or why that can't be said.
    pub(super) fn chosen_count(&self) -> Option<String> {
        let chat = self.feed.state().shown_chat()?;
        let thread = chat.thread().shown()?;
        if thread.asks().next().is_none() && thread.unreadable_asks().next().is_none() {
            return None;
        }
        Some(match chat.decisions() {
            Ok(all) => {
                let count =
                    |is: fn(&Decision) -> bool| all.iter().filter(|it| is(&it.decision)).count();
                let each = [
                    (
                        count(|it| matches!(it, Decision::Approve { always: false })),
                        "approved",
                    ),
                    (
                        count(|it| matches!(it, Decision::Approve { always: true })),
                        "allowed always",
                    ),
                    (count(|it| matches!(it, Decision::Deny { .. })), "denied"),
                ];
                let each = each.iter().filter(|(count, _)| *count > 0);
                let each: Vec<_> = each
                    .map(|(count, what)| format!("{count} {what}"))
                    .collect();
                format!("{0} of {0} chosen: {1}", all.len(), each.join(", "))
            }
            Err(why) => why.to_string(),
        })
    }

    /// Declares the calls, each with what can be chosen on it, and the button that sends that.
    pub(super) fn declare_decisions(
        &self,
        page: &mut Page<'_, Id, Command>,
        controls: &[Focus],
        leave: Leave<'_>,
    ) {
        if !self.has_decisions() {
            return;
        }
        let all = Region::Decisions;
        page.open(Id::Region(all), self.region(all), Vec::new());
        page.scrolls(super::places::TALK);
        let (cards, is_open) = self.cards();
        let inert = |said: String, role| Control {
            stop: Stop::Never,
            ..Control::inert(said, role)
        };
        for ask in cards {
            let own = inert(self.card_name(ask), Role::Group);
            page.open(Id::Region(Region::Ask(ask.id)), own, Vec::new());
            let stands = self.stands(ask, is_open);
            let said = inert(self.card_said(ask, stands), Role::Text);
            page.add(Id::Region(Region::Asked(ask.id)), said);
            // Those of its id are the other's, where it stands twice.
            let own = own_controls(controls, ask.id).filter(|_| stands == Stands::Open);
            for at in own {
                self.declare_control(page, at, leave);
            }
            page.close();
        }
        self.declare_said(page, [(Region::Count, self.chosen_count().is_some())]);
        for at in controls {
            if matches!(at, Focus::View(InView::Undecided | InView::Decide)) {
                self.declare_control(page, at, leave);
            }
        }
        page.close();
    }

    /// Finds the place of them, from the end of the conversation down, where that is this wide.
    pub(super) fn arrange_decisions(
        &self,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        width: f32,
    ) -> Option<Placed> {
        if !self.has_decisions() {
            return None;
        }
        let mut placed = Placed::default();
        let (space, gap) = (theme.space, theme.space.xs2);
        let (across, _) = List::<u8, ()>::divide(Rect::new(0.0, 0.0, width, 0.0));
        let row = Rect::new(
            space.s,
            0.0,
            (across.width() - space.s).max(space.s + 1.0),
            0.0,
        );
        let (cards, is_open) = self.cards();
        let mut top = gap;
        // What the state has here, as the page does: that is what has to have a place.
        let controls = self.ids(is_decision);
        for ask in cards {
            let stands = self.stands(ask, is_open);
            let own = controls.iter();
            let own = own.filter(|id| stands == Stands::Open && is_of(id, ask.id));
            let page: Vec<_> = own.cloned().map(Of::Id).collect();
            let [always, note] = [InView::Always(ask.id), InView::Note(ask.id)];
            let opens = [always, note].map(|it| page.contains(&Of::Id(Id::View(it))));
            let card = self.arrange_card(ui, (ask, page), (stands, opens), row.width());
            let bottom = card.bottom;
            placed.take_in(&card, (row.left, top));
            top += bottom + gap;
        }
        if let Some(count) = self.chosen_count() {
            top = self.arrange_count(ui, theme, &mut placed, &count, (row, top)) + gap;
        }
        placed.regions.insert(
            0,
            (
                Id::Region(Region::Decisions),
                Rect::new(row.left, 0.0, row.right, top),
            ),
        );
        placed.bottom = top.ceil();
        Some(placed)
    }

    /// Finds the place of one card's parts, from its own corner, or knows it from the last frame.
    fn arrange_card(
        &self,
        ui: &mut Ui<'_, Id>,
        (ask, page): (&Pending, Vec<Of>),
        (stands, opens): (Stands, [bool; 2]),
        width: f32,
    ) -> Rc<Placed> {
        let given = self.given(ask);
        let look = CardLook {
            parts: self.card(ask, stands, opens),
            always: self.feed.state().always_label(ask),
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
        let mut placed = Placed::default();
        for (of, place) in places.keyed() {
            match of {
                Of::Given => {
                    let mut at = place.corner();
                    for piece in given.lay(ui, &self.theme, place.width()).iter() {
                        placed.pieces.push((at, Rc::clone(piece)));
                        at = at.moved(0.0, piece.height.ceil());
                    }
                }
                Of::Id(id @ Id::Region(region)) => {
                    if matches!(region, Region::Ask(_)) {
                        placed.boxes.push(place);
                    }
                    placed.regions.push((id.clone(), place));
                }
                Of::Id(id) => placed.controls.push((id.clone(), place)),
            }
        }
        placed.pieces.extend(places.words());
        placed.outlines = self.outlines(&places).collect();
        placed.bottom = places.height();
        let placed = Rc::new(placed);
        *given.card.borrow_mut() = Some((look, Rc::clone(&placed)));
        placed
    }

    /// One call: what it is and what it was given, over what can be chosen on it. `opens` says whether the choice opens the
    /// box that allows always, or the note.
    fn card(&self, ask: &Pending, stands: Stands, opens: [bool; 2]) -> Part<Of> {
        let theme = &self.theme;
        let (space, gap) = (theme.space, theme.space.xs2);
        let quiet = theme.small(theme.muted);
        let (tool, whose) = self.card_title(ask);
        let notes = self.card_notes(ask).into_iter().map(|(note, is_warning)| {
            let ink = if is_warning {
                theme.danger.ink
            } else {
                theme.ink
            };
            Part::words(Job::new(note, theme.small(ink)))
        });
        let asked = Part::column().gap(space.xs3).with([
            Part::words(Job::new(tool, theme.code(theme.success.ink))),
            Part::words(Job::new(whose, quiet.clone())),
        ]);
        let asked = asked.with(notes).with([Part::named(Of::Given)]);
        let card = Part::column().key(Of::Id(Id::Region(Region::Ask(ask.id))));
        let card = card.padding(space.xs, space.xs).with([asked
            .key(Of::Id(Id::Region(Region::Asked(ask.id))))
            .margin_bottom(space.xs3)]);
        if let Some((why, is_warning)) = stands.why_not() {
            let warning = theme.small(theme.danger.ink);
            let style = if is_warning { warning } else { quiet };
            return card.with([Part::words(Job::new(why, style))]);
        }
        let verdict = Part::named(Of::Id(Id::View(InView::Verdict(ask.id))));
        card.with([
            verdict.width(Length::Share(1.0)).margin_top(gap),
            self.more(ask, opens).margin_top(gap),
        ])
    }

    /// What a choice opens. All that it may be is there, one over the other, and what isn't chosen is hidden: so it has the room of
    /// the highest, and what follows stays where it is.
    fn more(&self, ask: &Pending, [is_always, is_noted]: [bool; 2]) -> Part<Of> {
        let quiet = self.theme.small(self.theme.muted);
        let adds = self.feed.state().allows(ask.id);
        let adds = adds.map(|it| it.to_string()).unwrap_or_default();
        let [always, note] = [InView::Always(ask.id), InView::Note(ask.id)];
        let [always, note] = [always, note].map(|it| Part::named(Of::Id(Id::View(it))));
        // What it adds stands before the box, so that whoever comes down to the box has passed it.
        let adds = Part::words(Job::new(adds, quiet.clone()));
        Part::stack().with([
            Part::column().with([adds, always]).hidden(!is_always),
            Part::column().with([note]).hidden(!is_noted),
            Part::words(Job::new(UNCHOSEN, quiet)).hidden(is_always || is_noted),
        ])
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
