//! The calls that wait for a person, at the end of what their agent has done: what each would do, whole, and the buttons that
//! decide it. The last of them to be decided sends them all, and says so on its buttons and above these.
//!
//! They scroll with the conversation, as its last part, so a call is read as the words before it are, however long it is.
//!
//! An approval acts for the person, so nothing here moves under a press. What belongs to a decision comes before its buttons:
//! what it would allow always, the reason for a denial, which opens downward, and what a press does. That line and the buttons
//! have the room of the longest that they may say, so neither moves as they say something else. A press sends what the button
//! named as the page was made that takes the press in, which the state checks once more.

use super::names::{name, offered};
use super::page::{Leave, refusal};
use super::session::{Measures, Placed};
use super::{AskedPart, Command, Id, Region, Screen};
use crate::Feed;
use mikoshi_domain::chat::{Decided, Pending};
use mikoshi_domain::error::sentence;
use mikoshi_domain::hidden::marked_strictly;
use mikoshi_domain::legible;
use mikoshi_state::always::{Called, Reach};
use mikoshi_state::chat::{Chat, Standing};
use mikoshi_state::command::Refusal;
use mikoshi_state::decisions::{Again, Chosen};
use mikoshi_state::focus::{ADD_NOTE, APPROVE, DENY, Focus, InView, KEPT, NOTE, SENDS_ALL};
use mikoshi_state::numbers::CallNumber;
use mikoshi_state::request::Source;
use mikoshi_state::view::View;
use native_components::glyph::octicons;
use native_components::layout::{Align, Measure, Part, Room};
use native_components::{Content, Contents, Kind, Theme, busy, button_filling, check_size};
use native_components::{label_size_within, named_height, said};
use native_interface::aria::{Action, Role};
use native_interface::{Control, Stop, Text, node_id};
use native_surface::{Event, Input, Job, Laid, Point, Rect, Style};
use native_view::{Page, Ui, Waiting, width_inside};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

/// What is said of a call that can't be decided yet.
const LATER: &str = "Decidable once the answer stops.";
/// What is said of a call that can't be decided while another that waits has the name that the model gave it, by which the
/// service takes a decision.
const TWICE: &str = "The model gave this call the name of another that waits, so no decision can be sent. \
                     Sending a message ends the wait, and denies every call.";
/// What is said of a call in view that waits no more, where its buttons were.
const GONE: &str = "This call no longer waits.";
/// The same where the person had sent a decision on it, and no answer came.
const GONE_UNCLEAR: &str = "This call no longer waits. Whether your choice decided it isn't known.";
/// What stands beside the count then.
const SHARED: &str = "Two calls have one name, so nothing can be sent.";
/// What stands above the buttons of a call that waits alone.
const ALONE: &str = "Nothing runs until you decide.";
/// The same of one that is chosen on while others are still open.
const APPROVED: &str = "Approved. You can change it until all are decided.";
const DENIED: &str = "Denied. You can change it until all are decided.";
/// As long as most of what is said about allowing always once the rules are read. It never shows: the room is kept for it, so that
/// the buttons beneath don't move by that. A longer one does move them, and they take no press then before they have stood there.
const RULE: &str = "Adds a rule to a context of some length and everything below it.";
/// How much of what a call was given is laid out in one piece, in bytes.
const PIECE: usize = 8 * 1024;
/// How many lines of a note show. The rest scrolls.
const LINES: u16 = 2;
/// How long the calls are read again before a person is told in words that nothing has gone yet. Most reads take a small
/// part of it, and words that come and go at once are no help.
const CHECKS: Duration = Duration::from_secs(1);
/// How much of the view the first call takes at least as it comes: the words before it stay beside it.
const COMES: f32 = 0.5;
/// How much of a call has to show, in em, for a person to know that it is there.
pub(super) const SEEN: f32 = 3.0;

/// What is said of a call's target: on one line with its name, so that who reads which one it is has this before them, and
/// nothing moves as it is known.
fn target_said(reach: &Reach) -> String {
    let named = |session: &Called| match session {
        Called::Path(path) => path.clone(),
        Called::Reading | Called::Unread | Called::Unasked => "this session's context".to_owned(),
    };
    match reach {
        Reach::Within(target) => format!("target: {target}"),
        Reach::Outside { target, session } => {
            format!("target: {target}, outside {}", named(session))
        }
        Reach::Unknown { target, session } => {
            let what = target.as_ref().map_or_else(
                || "what it names is no context's id".to_owned(),
                Called::to_string,
            );
            let session = named(session);
            format!("target: {what}. Whether it is outside {session} isn't known.")
        }
    }
}

/// What a page is laid out by: the window's size, how large text is, and the fonts there are.
type LaidBy = ((f32, f32), f32, u64);

/// What of the calls that wait showed in the last frame.
#[derive(Default)]
pub(super) struct Cards {
    first: Option<CallNumber>,
    /// How much of the view the first takes as it comes into view, where it has come so that it does.
    share: Option<f32>,
    /// Whether a person has just come here by a link, as a notice is.
    has_arrived: bool,
    /// The one that was brought into view last, where that isn't the first.
    brought: Option<CallNumber>,
    /// Those that were out of view in the last frame, from the next one on.
    away: Vec<CallNumber>,
    /// The strip of the view that each showed in.
    places: Vec<(CallNumber, Rect)>,
    /// Those of which nothing shows since the view got smaller, each with the size that it was last seen in: a phone's keyboard comes and
    /// goes, and nobody has scrolled past them.
    cut: Vec<(CallNumber, (f32, f32))>,
    /// How large the view was in the last frame.
    size: (f32, f32),
    /// Those that were in view. One that has just come is among neither until it has its place.
    seen: Vec<CallNumber>,
    /// The first whose top showed in the last frame, with enough of it to be [in view](SEEN).
    begins: Option<CallNumber>,
    /// What all of it was laid out by in the last frame, and the view that they had by that.
    room: Option<(LaidBy, Rect)>,
    /// Whether that changed in this frame, so that lines may break elsewhere.
    is_laid_anew: bool,
    /// Whether the end of the last of them was in view, where more of the session stands under it.
    pub(super) shows_end: bool,
}

impl Cards {
    /// Notes that a person has come here by a link. That leads to the first call that waits, wherever they had left the
    /// conversation: a place that is kept at its end would show the end of the last call.
    pub(super) fn arrive(&mut self) {
        self.has_arrived = true;
        self.brought = None;
    }

    /// Leads a person who asks for it to this call.
    pub(super) fn lead(&mut self, call: CallNumber) {
        self.has_arrived = true;
        self.brought = Some(call);
    }

    /// Whether anything of this one was in view in the last frame, be it a line at the edge, or would be were the view as large as it was.
    fn shows_any(&self, call: CallNumber) -> bool {
        let is_cut = self.cut.iter().any(|it| it.0 == call);
        is_cut || self.showing().any(|it| it == call)
    }

    fn showing(&self) -> impl Iterator<Item = CallNumber> {
        let shows = self.places.iter().filter(|it| it.1.height() > 0.0);
        shows.map(|it| it.0)
    }

    /// Notes which were cut off, where they stand by now and were `seen_in` a view of these sizes.
    fn note_cut(&mut self, mut seen_in: Vec<(CallNumber, (f32, f32))>, now: (f32, f32)) {
        let shows: Vec<CallNumber> = self.showing().collect();
        let is_smaller = |was: (f32, f32)| now.0 < was.0 || now.1 < was.1;
        seen_in.retain(|(call, was)| is_smaller(*was) && !shows.contains(call));
        (self.cut, self.size) = (seen_in, now);
    }

    /// Whether they were just led to a call, which isn't brought into view yet.
    pub(super) fn is_led(&self) -> bool {
        self.brought.is_some() && self.has_arrived
    }

    /// Takes in the first call that waits now, where the conversation `was_at_end`, and whether another `shows`, which stays
    /// where it is. Says whether one is to be brought into view, once, and whether the conversation goes on without them, which
    /// is followed as before.
    pub(super) fn turn_to(
        &mut self,
        first: Option<CallNumber>,
        (was_at_end, shows): (bool, bool),
    ) -> (bool, bool) {
        let is_new = self.first != first;
        self.first = first;
        let has_arrived = std::mem::take(&mut self.has_arrived);
        if is_new || has_arrived {
            if !has_arrived {
                self.brought = None;
            }
            // Whoever is led to it has it from the top of the view, of which a low window may show no more than a strip.
            let share = if has_arrived { 1.0 } else { COMES };
            let comes = has_arrived || was_at_end && !shows;
            self.share = first.filter(|_| comes).map(|_| share);
            // At once: no frame shows the end of a call that nobody has read.
            return (
                self.share.is_some(),
                is_new && was_at_end && first.is_none(),
            );
        }
        (false, false)
    }

    /// Takes in what all of it is laid out by now and the view that leaves, and says whether a call is to be brought into view
    /// by that: one whose title was in view still shows it. What stands over the view may be higher then, or have come out of what scrolls,
    /// and would lie over its title.
    pub(super) fn fit(&mut self, by: LaidBy, view: Rect, has_come: bool) -> bool {
        let was = self.room.replace((by, view));
        // Another height breaks no line elsewhere.
        let is_same = |it: LaidBy| (it.0.0, it.1, it.2) == (by.0.0, by.1, by.2);
        self.is_laid_anew = was.is_some_and(|it| !is_same(it.0));
        let is_other = was.is_some_and(|it| it.0 != by && it.1 != view);
        let Some(call) = self.begins.filter(|_| is_other && !has_come) else {
            return false;
        };
        (self.brought, self.share) = (Some(call), Some(0.0));
        true
    }

    /// Whether lines may break elsewhere in this frame, by what it [fits](Self::fit).
    ///
    /// That is a session's half of one question: whether what is read stays where it is in the window, or goes with the view. For a file
    /// `arrange_item` answers it by its own means, and one owner for both is issue 407.
    pub(super) fn is_laid_anew(&self) -> bool {
        self.is_laid_anew
    }

    /// Where the one is that was brought into view, or is still to be, from the top of them all, and how much of it is to show
    /// there, `least` or more: they are `under` high, in a view this high. None, where that one is gone.
    pub(super) fn brought(
        &self,
        placed: &Placed,
        (under, high): (f32, f32),
        least: f32,
    ) -> Option<(f32, f32)> {
        let most = (high * self.share?).max(least);
        let top = match self.brought {
            Some(call) => placed.calls().find(|it| it.0 == call)?.1.top,
            // The first, with what is over it.
            None => 0.0,
        };
        Some((top, top + (under - top).min(most)))
    }

    /// Takes in where they came to stand in the `view`, whose top of them all is at `top`: one is in view where at `least` so
    /// much of it shows.
    pub(super) fn note(
        &mut self,
        ui: &mut Ui<'_, Id>,
        placed: &Placed,
        (top, view): (f32, Rect),
        least: f32,
    ) {
        let (mut before, mut after) = (Vec::new(), Vec::new());
        let mut seen = Vec::new();
        let mut seen_in = std::mem::take(&mut self.cut);
        seen_in.extend(self.showing().map(|it| (it, self.size)));
        self.places.clear();
        let mut begins = None;
        for (call, place) in placed.calls() {
            let place = place.moved(0.0, top);
            // They are as wide as the view, and how far in they stand is known where they are painted.
            let across = Rect {
                left: view.left,
                right: view.right,
                ..place
            };
            self.places.push((call, across.cut(&view)));
            let shows = place.bottom.min(view.bottom) - place.top.max(view.top);
            if shows >= least.min(place.height()) {
                // Of one that shows no more than a line at the edge nobody has begun to read.
                if begins.is_none() && place.top >= view.top - 0.5 {
                    begins = Some(call);
                }
                seen.push(call);
            } else if !seen.is_empty() || place.top >= view.top {
                after.push(call);
            } else {
                before.push(call);
            }
        }
        self.note_cut(seen_in, (view.width(), view.height()));
        after.extend(before);
        (self.seen, self.begins) = (seen, begins);
        if after != self.away {
            self.away = after;
            // What leads to them is another control now.
            ui.backend.wake();
        }
    }
}

/// What of what is placed there waits for a person: each call.
pub(super) fn waiting(theme: &Theme, placed: &Placed) -> Vec<Waiting> {
    let calls = placed.calls();
    let calls = calls.map(|(call, place)| Waiting {
        key: node_id(&call),
        place: (place.top, place.bottom),
        least: theme.em(SEEN),
    });
    calls.collect()
}

/// Whether a control is of the calls that wait.
pub(super) fn is_decision(id: &Id) -> bool {
    matches!(
        id,
        Id::View(
            InView::Always(_)
                | InView::AddNote(_)
                | InView::Note(_)
                | InView::Approve(_)
                | InView::Deny(_)
                | InView::Undecided
        )
    )
}

fn is_of(id: &Id, call: CallNumber) -> bool {
    match id {
        Id::View(
            InView::Always(it)
            | InView::AddNote(it)
            | InView::Note(it)
            | InView::Approve(it)
            | InView::Deny(it),
        ) => *it == call,
        _ => false,
    }
}

/// Whether it is a button that decides a call, and which.
pub(super) fn decides(id: &Id) -> Option<CallNumber> {
    match id {
        Id::View(InView::Approve(call) | InView::Deny(call)) => Some(*call),
        _ => None,
    }
}

/// How many of these were approved, allowed always and denied, in words: none of what none were.
fn summed(all: &[Chosen]) -> Vec<String> {
    let count = |is: fn(&Chosen) -> bool| all.iter().filter(|it| is(it)).count();
    let each = [
        (
            count(|it| it.approves == Some(true) && !it.always),
            "approved",
        ),
        (
            count(|it| it.approves == Some(true) && it.always),
            "allowed always",
        ),
        (count(|it| it.approves == Some(false)), "denied"),
    ];
    let each = each.into_iter().filter(|(count, _)| *count > 0);
    each.map(|(count, what)| format!("{count} {what}"))
        .collect()
}

/// What is said of those of the decisions that go with one whose calls a person doesn't see.
fn unseen(count: usize) -> String {
    match count {
        0 => String::new(),
        1 => " 1 is out of view.".to_owned(),
        count => format!(" {count} are out of view."),
    }
}

fn kept(count: usize) -> String {
    format!("Nothing is sent until all {count} are decided.")
}

fn sends(count: usize, others: &[Chosen], away: usize) -> String {
    let others = summed(others).join(", ");
    format!(
        "This sends all {count}: {others}, and this one.{}",
        unseen(away)
    )
}

/// All that may stand above the buttons of a call, of which what does has the room of the longest.
fn lines() -> impl Iterator<Item = String> {
    let chosen = |approves, always| Chosen {
        approves: Some(approves),
        always,
        ..Chosen::default()
    };
    let others = [
        chosen(true, false),
        chosen(true, true),
        chosen(false, false),
    ];
    let agains = Again::ALL.map(|it| format!("{it}{}", unseen(1)));
    [ALONE.to_owned(), APPROVED.to_owned(), DENIED.to_owned()]
        .into_iter()
        .chain([kept(4), sends(4, &others, 1)])
        .chain(agains)
}

/// Which controls of the state's are a call's own, in its order.
fn own_controls(controls: &[Focus], call: CallNumber) -> impl Iterator<Item = &Focus> {
    let is_own =
        move |at: &&Focus| matches!(at, Focus::View(it) if is_of(&Id::View(it.clone()), call));
    controls.iter().filter(is_own)
}

/// What a call was given, as it shows. It is kept, since a frame may not cost by how long that is.
pub(super) struct Given {
    call: CallNumber,
    is_json: bool,
    /// All of it, set out, which the page has too.
    said: Text,
    laid: RefCell<Option<Pieces>>,
    /// The call's card as it was last laid out, from its own corner, and by what.
    card: RefCell<Option<(CardLook, Rc<Placed>)>>,
}

/// The calls that show, with all that is said of them, and how many are chosen on. While a person presses they stay
/// [as they are](super::whole), also where they are others by now, and after that one that has gone from under a person's eyes
/// [keeps its room](Screen::keeps_gone).
#[derive(Default)]
pub(super) struct Asks {
    calls: Vec<Shown>,
    count: Option<String>,
    /// What could be used there before the frame began, and last could on what is gone.
    controls: Vec<(Focus, Control<Command>)>,
}

/// One of them.
#[derive(Clone)]
struct Shown {
    call: CallNumber,
    ask: Rc<Pending>,
    stands: Stands,
    /// Its tool, and whose it is.
    title: (String, String),
    /// What there is to read of it, in order.
    said: Vec<(AskedPart, Text)>,
    /// What approving it for always would add, and what that is called.
    adds: String,
    always: String,
    /// What its buttons do, or what was chosen by them.
    line: String,
    /// Whether a decision that the person sent on it may have arrived, though it waited as before.
    is_unclear: bool,
    /// Whether what the person sent answers it, so that they know why it goes.
    is_answered: bool,
    /// Whether they have pressed something else since it says that it is gone, by which it goes where none waits.
    is_left: bool,
}

impl Shown {
    /// The same once it waits no more, with that said of it.
    fn say_gone(&self) -> Self {
        let mut own = self.clone();
        if own.stands != Stands::Gone {
            let is_reason =
                |it: &(AskedPart, Text)| matches!(it.0, AskedPart::Later | AskedPart::Twice);
            own.said.retain(|it| !is_reason(it));
            own.stands = Stands::Gone;
        }
        own
    }

    /// What is said of it once it waits no more.
    fn gone(&self) -> &'static str {
        if self.is_unclear { GONE_UNCLEAR } else { GONE }
    }
}

impl Asks {
    /// Whether there is any call, on whichever side.
    pub(super) fn is_any(&self) -> bool {
        !self.calls.is_empty() || self.count.is_some()
    }

    /// Takes in what a person does, which ends the stay of what says that it is gone. Not a press on that itself, nor a key
    /// while the `focus` is there: who tries a choice again that takes nothing any more would have another call's under the next
    /// press. The focus of what has gone is on them all. While another `waits`, on whichever side, nothing that they press ends it, then nor later.
    pub(super) fn see(
        &mut self,
        input: &Input,
        cards: &Cards,
        (focus, waits): (Option<&Id>, bool),
    ) {
        if waits {
            return;
        }
        let all = Id::Region(Region::Decisions);
        for own in &mut self.calls {
            let ask = Id::Region(Region::Ask(own.call));
            let has_focus = focus.is_some_and(|it| *it == ask || *it == all || is_of(it, own.call));
            let place = cards.places.iter().find(|it| it.0 == own.call);
            let is_elsewhere = |it: &Event| match it {
                Event::Down { at, .. } => place.is_none_or(|it| !it.1.contains(*at)),
                Event::Key(_) | Event::Text(_) => !has_focus,
                Event::Asked(Action::Click, node) => *node != node_id(&ask),
                _ => false,
            };
            own.is_left |= own.stands == Stands::Gone && input.events.iter().any(is_elsewhere);
        }
    }

    /// The first of them.
    pub(super) fn first(&self) -> Option<CallNumber> {
        self.calls.first().map(|it| it.call)
    }

    fn shown(&self, call: CallNumber) -> Option<&Shown> {
        self.calls.iter().find(|it| it.call == call)
    }
}

/// What has gone, as it shows until the press on it is over: it takes no press, and keeps the focus.
fn gone(own: &Control<Command>) -> Control<Command> {
    let why = Refusal::NotThere;
    let plain = own.plain();
    Control {
        refused: Some(GONE.to_owned()),
        stop: plain.stop,
        role: plain.role,
        about: plain.about,
        ..Control::new(plain.name, plain.kind.map(|()| offered(Err(why.clone()))))
    }
}

/// Whether a call can be decided as it shows.
#[derive(Clone, Copy, PartialEq)]
enum Stands {
    Open,
    /// Its agent hasn't ended yet.
    Later,
    /// Its name is another call's as well.
    Twice,
    /// It waits no more.
    Gone,
}

impl Stands {
    /// Why it can't be decided.
    fn why_not(self) -> Option<(AskedPart, &'static str)> {
        match self {
            Self::Open => None,
            Self::Later => Some((AskedPart::Later, LATER)),
            Self::Twice => Some((AskedPart::Twice, TWICE)),
            // It is said where its buttons were.
            Self::Gone => None,
        }
    }
}

/// All that a card is laid out by but what the call was given, which has a card of its own. While that is the same, the card
/// is: laying one out takes longer than all else that a call costs a frame, and any number of them may wait.
///
/// Which controls the page has isn't here, since the parts change with that.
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
    /// How wide what stands in it is at the most.
    inside: f32,
    /// What stands beside the box that allows always.
    always: &'m str,
    /// How large each of the buttons that decide it is.
    button: (f32, f32),
    given: &'m Given,
}

impl<F: Feed> Measure<Id> for Card<'_, '_, '_, F> {
    fn lay(&mut self, job: Job) -> Rc<Laid> {
        self.measures.ui.backend.lay(job)
    }

    /// Known are the page's own controls, and what a choice may open, whether it is open or not. The width of what is as wide
    /// as its room is nothing here, and no room is wider than the card: a text of any length is laid out for no other.
    fn size(&mut self, id: &Id, room: Room) -> Option<(f32, f32)> {
        let Measures { screen, ui, .. } = &mut *self.measures;
        let width = match room {
            Room::Px(room) => room.min(self.inside),
            Room::MinContent | Room::MaxContent => self.inside,
        };
        let theme = &screen.theme;
        Some(match id {
            Id::View(InView::Always(_)) => check_size(ui, theme, self.always, width),
            Id::View(InView::AddNote(_)) => label_size_within(ui, theme, ADD_NOTE, width),
            Id::View(InView::Note(_)) => (0.0, note_height(ui, theme, width)),
            Id::View(InView::Approve(_) | InView::Deny(_)) => self.button,
            Id::Region(Region::AskedPart(.., AskedPart::Given)) => {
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
    fn of(call: CallNumber, ask: &Pending) -> Self {
        let given = &ask.call.arguments;
        let json = legible::json(given);
        let is_empty = given.trim().is_empty();
        Self {
            call,
            is_json: json.is_some() || is_empty,
            said: match json {
                Some(json) => json.into(),
                None if is_empty => "No arguments.".into(),
                None => legible::plain(given).into_owned().into(),
            },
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
    /// What a call was given, made once for as long as the call shows. Another call by its id has another number.
    fn given(&self, (call, ask): (CallNumber, &Pending)) -> Rc<Given> {
        let mut kept = self.given.borrow_mut();
        if let Some(own) = kept.iter().find(|it| it.call == call) {
            return Rc::clone(own);
        }
        let shown = self.cards().0;
        let shows = |it: CallNumber| shown.iter().any(|(own, _)| *own == it);
        kept.retain(|it| shows(it.call) || self.here.turned.asks.shown(it.call).is_some());
        let made = Rc::new(Given::of(call, ask));
        kept.push(Rc::clone(&made));
        made
    }

    /// The calls of the agent that shows: those to decide, or while an answer goes on those it will wait with.
    fn cards(&self) -> (Vec<(CallNumber, &Pending)>, bool) {
        let state = self.feed.state();
        let (View::Session(view), Some(chat)) = (state.view(), state.shown_chat()) else {
            return (Vec::new(), true);
        };
        let asks = chat.asks(view.agent);
        let is_open = !asks.is_empty();
        let shown = match is_open {
            true => asks,
            false => chat.asks_later(view.agent),
        };
        let shown = shown.into_iter();
        let numbered = shown.filter_map(|ask| Some((chat.number(ask)?, ask)));
        (numbered.collect(), is_open)
    }

    /// The calls that are to show, in their order, each as it stands. Those that show keep theirs, and what comes stands beneath
    /// them, whichever the service names first. One that waits no more has no call of the state's.
    fn wanted_calls(&self) -> Vec<(CallNumber, Option<&Pending>, Stands)> {
        let (cards, is_open) = self.cards();
        let shown = &self.here.turned.asks.calls;
        let live = |call: CallNumber| cards.iter().find(|it| it.0 == call);
        let stand = |(call, ask): &(CallNumber, &'_ Pending)| (*call, self.stands(ask, is_open));
        let mut all = Vec::new();
        for own in shown {
            if let Some(it) = live(own.call) {
                let (call, stands) = stand(it);
                all.push((call, Some(it.1), stands));
            } else if self.keeps_gone(own) {
                all.push((own.call, None, Stands::Gone));
            }
        }
        let is_new = |it: &&(CallNumber, &Pending)| self.here.turned.asks.shown(it.0).is_none();
        for it in cards.iter().filter(is_new) {
            let (call, stands) = stand(it);
            all.push((call, Some(it.1), stands));
        }
        all
    }

    /// Whether a call that waits no more keeps its room, and says so where its buttons were: while any of it is in view, until
    /// the person has pressed something else where [no other waits](Asks::see), so that no other's come to stand where its own
    /// did. Out of view the list has all of its height to give back, and what shows stays where it is.
    ///
    /// Not where they [answered it](Self::note_answers) themselves.
    fn keeps_gone(&self, own: &Shown) -> bool {
        !own.is_answered && !own.is_left && self.here.cards.shows_any(own.call)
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

    /// The next call that a person has nothing chosen on, where it is out of view.
    pub(super) fn next_call(&self) -> Option<CallNumber> {
        let chat = self.feed.state().shown_chat()?;
        let shown = &self.here.turned.asks;
        let waits = |call: &CallNumber| {
            let own = shown.shown(*call);
            own.is_some_and(|it| it.stands != Stands::Gone) && chat.chosen(*call).approves.is_none()
        };
        self.here.cards.away.iter().copied().find(waits)
    }

    /// Whether the focus is on them all, as it is once the one that had it went: that is wherever they are, and brings nothing into
    /// view, nor back where the person scrolls on past them.
    pub(super) fn is_on_all_calls(id: &Id) -> bool {
        *id == Id::Region(Region::Decisions)
    }

    /// Notes which of those that show are answered by what the person sent: decisions say which, and a message denies them all.
    /// The calls go as the answer to that starts.
    pub(super) fn note_answers(&mut self) {
        let state = self.feed.state();
        let View::Session(view) = state.view() else {
            return;
        };
        let standing = state.standing(view.session);
        let goes_on = matches!(standing, Standing::Sending | Standing::Answering);
        let live: Vec<CallNumber> = self.cards().0.iter().map(|it| it.0).collect();
        let listens = match goes_on {
            true => state.listens(),
            false => Vec::new(),
        };
        let decided = listens.iter().find_map(|it| match &it.source {
            Source::Decisions(_, session, decided) if *session == view.session => Some(decided),
            _ => None,
        });
        for own in &mut self.here.turned.asks.calls {
            if goes_on || live.contains(&own.call) {
                let is_among = |it: &Vec<Decided>| it.iter().any(|it| it.ask == own.ask.id);
                own.is_answered = goes_on && decided.is_none_or(is_among);
            }
        }
    }

    /// The calls as they are to show now.
    pub(super) fn wanted_asks(&self) -> Asks {
        let shown = &self.here.turned.asks;
        let chat = self.feed.state().shown_chat();
        let calls = self.wanted_calls().into_iter();
        let calls = calls.filter_map(|(call, ask, stands)| {
            let before = shown.shown(call);
            let Some(ask) = ask else {
                return before.map(|it| it.say_gone());
            };
            let adds = self.feed.state().allows(call);
            Some(Shown {
                call,
                // A copy of one costs by how long it is.
                ask: before.map_or_else(|| Rc::new(ask.clone()), |it| Rc::clone(&it.ask)),
                stands,
                title: self.card_title(ask),
                said: self.card_said((call, ask), stands),
                adds: adds.map(|it| it.to_string()).unwrap_or_default(),
                always: self.feed.state().always_label(ask),
                line: self.line((call, ask), stands),
                is_unclear: chat.is_some_and(|it| it.may_be_decided(call)),
                is_answered: before.is_some_and(|it| it.is_answered),
                is_left: false,
            })
        });
        Asks {
            calls: calls.collect(),
            count: self.chosen_count(),
            controls: shown.controls.clone(),
        }
    }

    /// Whether those that show are those that there are.
    pub(super) fn shows_all(&self) -> bool {
        let shown = &self.here.turned.asks;
        let now = self.wanted_calls().into_iter();
        let now = now.map(|(call, _, stands)| (call, stands));
        let is_counted = self.chosen_count().is_some();
        now.eq(shown.calls.iter().map(|it| (it.call, it.stands)))
            && is_counted == shown.count.is_some()
    }

    /// Keeps what can be used on the calls that show, for it to stand there where they go. They are those that there are.
    pub(super) fn keep_controls(&mut self) {
        if !self.here.turned.asks.is_any() {
            return;
        }
        let order = self.feed.state().order().into_iter();
        let own = order.filter(|at| name(at).is_some_and(|id| is_decision(&id)));
        let own = own.filter_map(|at| self.control(&at).map(|it| (at, it)));
        let now: Vec<_> = own.collect();
        let asks = &mut self.here.turned.asks;
        let calls = &asks.calls;
        let gone = calls.iter().filter(|it| it.stands == Stands::Gone);
        asks.controls.retain(|(at, _)| {
            name(at).is_some_and(|id| gone.clone().any(|it| is_of(&id, it.call)))
        });
        asks.controls.extend(now);
    }

    /// Counts anew what is chosen on those that show, and says it of each.
    pub(super) fn count(&mut self) {
        let (cards, is_open) = self.cards();
        let line = |it: &(CallNumber, &Pending)| (it.0, self.line(*it, self.stands(it.1, is_open)));
        let lines: Vec<_> = cards.iter().map(line).collect();
        let count = self.chosen_count();
        let asks = &mut self.here.turned.asks;
        asks.count = count;
        for own in &mut asks.calls {
            if let Some((_, line)) = lines.iter().find(|it| it.0 == own.call) {
                own.line.clone_from(line);
            }
        }
    }

    /// What stands above the buttons of a call: what a press there does with the decisions on all of them, or what was chosen.
    fn line(&self, (call, ask): (CallNumber, &Pending), stands: Stands) -> String {
        let state = self.feed.state();
        let (View::Session(view), Some(chat)) = (state.view(), state.shown_chat()) else {
            return String::new();
        };
        let Some(thread) = chat.thread().shown().filter(|_| stands == Stands::Open) else {
            return String::new();
        };
        let others: Vec<_> = thread.asks().filter(|it| *it != ask).collect();
        let is_away = |it: &&&Pending| {
            let number = chat.number(it);
            number.is_none_or(|it| self.here.cards.away.contains(&it))
        };
        let own = chat.asks(view.agent);
        let beside = others.iter().filter(|it| !own.contains(it)).count();
        let away = beside
            + others
                .iter()
                .filter(|it| own.contains(it))
                .filter(is_away)
                .count();
        let chosen = chat.chosen(call);
        let all = chat.count_waiting();
        match (chosen.again, chosen.approves) {
            (Some(again), _) if chat.sends_all(ask) => format!("{again}{}", unseen(away)),
            (Some(again), _) => again.to_string(),
            _ if others.is_empty() => ALONE.to_owned(),
            _ if chat.sends_all(ask) => {
                let numbered = others.iter().filter_map(|it| chat.number(it));
                let others: Vec<_> = numbered.map(|it| chat.chosen(it)).collect();
                sends(all, &others, away)
            }
            (None, Some(true)) => APPROVED.to_owned(),
            (None, Some(false)) => DENIED.to_owned(),
            (None, None) => kept(all),
        }
    }

    /// The same of one that shows, where anything is said there.
    pub(super) fn line_of(&self, call: CallNumber) -> Option<&str> {
        let own = self.here.turned.asks.shown(call)?;
        Some(own.line.as_str()).filter(|it| !it.is_empty())
    }

    /// Whether any shows. One that has just come may still [wait](super::whole) for the end of a press.
    pub(super) fn has_decisions(&self) -> bool {
        self.here.turned.asks.is_any()
    }

    /// The first call that shows.
    pub(super) fn first_card(&self) -> Option<CallNumber> {
        self.here.turned.asks.first()
    }

    /// How many of those that show are chosen on.
    pub(super) fn count_said(&self) -> Option<&str> {
        self.here.turned.asks.count.as_deref()
    }

    /// What a call is of, and whose it is.
    fn card_title(&self, ask: &Pending) -> (String, String) {
        let whose = self.feed.state().whose(ask).unwrap_or_default();
        (marked_strictly(&ask.call.name), whose)
    }

    /// What is said of the target of a call that waits, where it names one.
    pub(super) fn target_of(&self, call: CallNumber) -> Option<String> {
        let state = self.feed.state();
        let reach = state.reach(state.shown_chat()?.numbered(call)?);
        reach.as_ref().map(target_said)
    }

    /// What there is to read of a call, in order.
    fn card_said(
        &self,
        (call, ask): (CallNumber, &Pending),
        stands: Stands,
    ) -> Vec<(AskedPart, Text)> {
        let state = self.feed.state();
        let given = self.given((call, ask));
        let mut said = Vec::new();
        if state.lists_tool(ask) == Some(false) {
            let tool = marked_strictly(&ask.call.name);
            let why = format!("The service lists no tool called {tool}: what it does isn't known.");
            said.push((AskedPart::Warning(said.len()), why.into()));
        }
        if let Some(reach) = state.reach(ask) {
            let at = said.len();
            let part = match reach {
                Reach::Within(_) => AskedPart::Note(at),
                Reach::Outside { .. } | Reach::Unknown { .. } => AskedPart::Warning(at),
            };
            said.push((part, target_said(&reach).into()));
        }
        if let Some(key) = ask.twice() {
            let why = format!(
                "\u{201c}{}\u{201d} stands twice in its arguments. Which of the two counts isn't known.",
                marked_strictly(key)
            );
            said.push((AskedPart::Warning(said.len()), why.into()));
        }
        if !given.is_json {
            let why = "Its arguments can't be read as JSON. They show as they were written.";
            said.push((AskedPart::Warning(said.len()), why.into()));
        }
        said.push((AskedPart::Given, given.said.clone()));
        said.extend(stands.why_not().map(|(part, why)| (part, why.into())));
        said
    }

    /// How many of the calls are chosen on, and while they are on their way what was chosen, each call counted once; or why that
    /// can't be said. Of one that waits alone its own card says all of it, where that is on this side.
    fn chosen_count(&self) -> Option<String> {
        let state = self.feed.state();
        let View::Session(view) = state.view() else {
            return None;
        };
        let chat = state.shown_chat()?;
        let thread = chat.thread().shown()?;
        if thread.asks().next().is_none() && thread.unreadable_asks().next().is_none() {
            return None;
        }
        let is_alone = chat.count_waiting() == 1 && thread.unreadable_asks().next().is_none();
        let is_here = chat.asks(view.agent).len() == 1;
        if is_alone && is_here && chat.takes_all_choices() {
            return None;
        }
        Some(match chat.decisions() {
            Ok(all) => {
                let numbered = thread.asks().filter_map(|it| chat.number(it));
                let chosen: Vec<_> = numbered.map(|it| chat.chosen(it)).collect();
                format!(
                    "{0} of {0} chosen: {1}",
                    all.len(),
                    summed(&chosen).join(", ")
                )
            }
            // The card that says more may be out of view, or on another agent's side.
            Err(why) if !chat.takes_all_choices() => {
                format!("{} {SHARED}", sentence(&why.to_string()))
            }
            Err(why) => why.to_string(),
        })
    }

    /// Declares the calls, each with what can be chosen on it.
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
        // Where the session scrolls as one, all around it is what scrolls.
        if !self.is_whole() {
            self.here.transcript.declare_around(page);
        }
        let asks = &self.here.turned.asks;
        // Where the calls are others by now, those that show keep what they had, and nothing comes to them.
        let kept: Vec<Focus>;
        let controls = if self.shows_all() {
            controls
        } else {
            kept = asks.controls.iter().map(|it| it.0.clone()).collect();
            &kept
        };
        let declare = |page: &mut Page<'_, Id, Command>, at: &Focus| {
            let own = asks.controls.iter().find(|it| it.0 == *at);
            match own.filter(|_| self.control(at).is_none()).zip(name(at)) {
                Some(((_, own), id)) => page.add(id, gone(own)),
                None => self.declare_control(page, at, leave),
            }
        };
        for shown in &asks.calls {
            let Shown {
                call,
                title,
                said,
                stands,
                line,
                ..
            } = shown;
            // The focus goes there from what leads to it.
            let own = Control {
                stop: Stop::Program,
                // First, and not after all that it was given.
                about: (*stands == Stands::Gone).then(|| shown.gone().to_owned()),
                ..Control::inert(format!("{}, {}", title.0, title.1), Role::Group)
            };
            page.open(Id::Region(Region::Ask(*call)), own, Vec::new());
            let part = |part| Id::Region(Region::AskedPart(*call, part));
            let said = said.iter().map(|(of, text)| (part(*of), text.clone()));
            page.text(Id::Region(Region::Asked(*call)), said);
            if *stands == Stands::Gone {
                page.add(
                    part(AskedPart::Gone),
                    Control::inert(shown.gone(), Role::Text),
                );
            } else {
                for at in own_controls(controls, *call) {
                    if !line.is_empty() && matches!(at, Focus::View(InView::Approve(_))) {
                        let line = Control::inert(line.as_str(), Role::Text);
                        page.add(part(AskedPart::Line), line);
                    }
                    declare(page, at);
                }
            }
            page.close();
        }
        self.declare_said(page, [(Region::Count, asks.count.is_some())]);
        for at in controls {
            if matches!(at, Focus::View(InView::Undecided)) {
                declare(page, at);
            }
        }
        page.close();
    }

    /// Whether the decisions wait for the calls to be read again.
    pub(super) fn is_checking(&self) -> bool {
        let chat = self.feed.state().shown_chat();
        chat.is_some_and(Chat::is_checking)
    }

    /// Whether they wait for that by a press on this button, which says so.
    pub(super) fn is_checking_by(&self, at: &Focus) -> bool {
        let own = self.feed.state().control(at);
        self.is_checking() && own.is_some_and(|it| refusal(&it.kind) == Some(&Refusal::Checking))
    }

    /// Whether this is what was chosen, of a button that decides one of several calls: it stays pressed. One that waits alone is
    /// decided by the press, and there is no such state.
    pub(super) fn is_chosen(&self, at: &Focus) -> Option<bool> {
        let (call, approves) = match at {
            Focus::View(InView::Approve(call)) => (call, true),
            Focus::View(InView::Deny(call)) => (call, false),
            _ => return None,
        };
        let chat = self.feed.state().shown_chat()?;
        (chat.count_waiting() > 1).then(|| chat.chosen(*call).approves == Some(approves))
    }

    /// Whether that takes so long that a person is to be told why nothing goes: until then a mark on the button is enough.
    pub(super) fn checks_long(&self) -> bool {
        let since = self.checks_since;
        since.is_some_and(|since| self.now.since(since) >= CHECKS)
    }

    /// Shows a button that decides a call. What was chosen shows as pressed, by a tick too, so that it isn't told apart by color
    /// alone.
    pub(super) fn show_deciding(
        &self,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        (id, control): (&Id, &Control<()>),
        rect: Rect,
    ) {
        let is_checking = match id {
            Id::View(it) => self.is_checking_by(&Focus::View(it.clone())),
            _ => false,
        };
        let is_chosen = control.is_pressed == Some(true);
        let kind = if is_chosen {
            Kind::Primary
        } else {
            Kind::Plain
        };
        let content = Content {
            icon: (is_chosen && !is_checking).then_some(octicons::CHECK),
            words: Some(&control.name),
            key: None,
        };
        button_filling(ui, theme, kind, (id, content), rect);
        if is_checking {
            self.show_checking(ui, theme, rect);
        }
    }

    /// Shows on the button whose press sends them that the calls are being read again: a mark within its edge, beside its name, so that
    /// nothing moves.
    pub(super) fn show_checking(&self, ui: &mut Ui<'_, Id>, theme: &Theme, button: Rect) {
        let left = button.left + theme.space.xs3 / 2.0;
        let (at, time) = (Point::new(left, button.center().y), ui.time());
        busy(ui.backend, theme, at, time);
        let so_far = self.checks_since.map(|since| self.now.since(since));
        if let Some(rest) = so_far.and_then(|it| CHECKS.checked_sub(it)) {
            // The words are due then, also where nothing moves.
            ui.backend.wake_after(rest);
        }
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
        let row = Rect::new(
            space.s,
            0.0,
            (width_inside(width) - space.s).max(space.s + 1.0),
            0.0,
        );
        let mut top = gap;
        for own in &self.here.turned.asks.calls {
            let card = self.arrange_card(ui, own, row.width());
            let bottom = card.bottom;
            placed.take_in(&card, (row.left, top));
            top += bottom + gap;
        }
        if let Some(count) = self.count_said() {
            top = self.arrange_count(ui, theme, &mut placed, count, (row, top)) + gap;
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
    fn arrange_card(&self, ui: &mut Ui<'_, Id>, own: &Shown, width: f32) -> Rc<Placed> {
        let (call, ask) = (own.call, &*own.ask);
        let whole = Id::Region(Region::Ask(call));
        let page = Contents::of(ui, &whole);
        let given = self.given((call, ask));
        let inside = width - 2.0 * self.theme.space.xs;
        let button = self.button(ui, inside);
        let look = CardLook {
            parts: self.card(ui, (whole, own), page.ids()),
            always: own.always.clone(),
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
            inside,
            always: &look.always,
            button,
            given: &given,
        };
        let places = self.laid(look.parts.clone(), &page, card, width);
        let mut placed = Placed::of(&places);
        // They are drawn with the pieces, of which only those in view are.
        placed.pieces = std::mem::take(&mut placed.said);
        placed
            .boxes
            .push(Rect::new(0.0, 0.0, width, places.height()));
        let part = Id::Region(Region::AskedPart(call, AskedPart::Given));
        if let Some(place) = places.get(&part) {
            let mut at = place.corner();
            for piece in given.lay(ui, &self.theme, place.width()).iter() {
                placed.pieces.push((at, Rc::clone(piece)));
                at = at.moved(0.0, piece.height.ceil());
            }
        }
        placed.outlines = self.outlines(&places).collect();
        let placed = Rc::new(placed);
        *given.card.borrow_mut() = Some((look, Rc::clone(&placed)));
        placed
    }

    /// How large each button that decides is, in a card as wide `inside`: as the longest that either may say. Where two of those have no
    /// room beside each other, each has a row of its own, all of it.
    fn button(&self, ui: &mut Ui<'_, Id>, inside: f32) -> (f32, f32) {
        let theme = &self.theme;
        let all = [APPROVE, DENY].map(|word| [KEPT, SENDS_ALL].map(|it| format!("{word} {it}")));
        let mut longest = |most: f32| {
            let mut large = (0.0_f32, 0.0_f32);
            for words in all.as_flattened() {
                let content = Content {
                    icon: Some(octicons::CHECK),
                    words: Some(words),
                    key: None,
                };
                let own = label_size_within(ui, theme, content, most);
                large = (large.0.max(own.0), large.1.max(own.1));
            }
            large
        };
        let own = longest(f32::INFINITY);
        if 2.0 * own.0 + theme.space.xs2 <= inside {
            return own;
        }
        (inside, longest(inside).1)
    }

    /// One call: what it is and what it was given, over what can be chosen on it, where `page` has that.
    fn card(&self, ui: &Ui<'_, Id>, (whole, own): (Id, &Shown), page: &[Id]) -> Part<Id> {
        let theme = &self.theme;
        let (space, gap) = (theme.space, theme.space.xs2);
        let gone = Id::Region(Region::AskedPart(own.call, AskedPart::Gone));
        let is_gone = page.contains(&gone);
        let kept = &self.here.turned.asks.controls;
        let kept = kept.iter().filter_map(|it| name(&it.0));
        let kept: Vec<Id> = kept.filter(|it| is_of(it, own.call)).collect();
        // What it could be decided by, or could last.
        let has = if is_gone { &kept[..] } else { page };
        let has_choice = has.contains(&Id::View(InView::Approve(own.call)));
        let (tool, whose) = &own.title;
        let title = [
            Part::words(Job::new(&**tool, theme.code(theme.success.ink))),
            Part::words(Job::new(&**whose, theme.small(theme.muted))),
        ];
        let words = page.iter().filter_map(|id| {
            let Id::Region(Region::AskedPart(.., part)) = id else {
                return None;
            };
            let ink = match part {
                AskedPart::Given => return Some(Part::named(id.clone())),
                AskedPart::Note(_) => theme.ink,
                AskedPart::Later => theme.muted,
                // It stands where the buttons were, if there were any.
                AskedPart::Gone if has_choice => return None,
                AskedPart::Line => return None,
                AskedPart::Gone => theme.ink,
                AskedPart::Warning(_) | AskedPart::Twice => theme.danger.ink,
            };
            Some(said(ui, id, theme.small(ink)))
        });
        let asked = Part::column().gap(space.xs3).with(title).with(words);
        let asked = page.first().map(|id| asked.key(id.clone()));
        let card = Part::column().key(whole).padding(space.xs, space.xs);
        let card = card.with(asked);
        if !has_choice {
            return card;
        }
        let words = is_gone.then(|| said(ui, &gone, theme.reading(theme.ink)));
        let choice = self.choice(ui, own, (has, words));
        card.with([choice.margin_top(space.xs3 + gap)])
    }

    /// What a call is decided by, of what it `has`: what belongs to a decision over the buttons, and right over these what they
    /// do. That has the room of the longest that may stand there.
    fn choice(
        &self,
        ui: &Ui<'_, Id>,
        own: &Shown,
        (has, gone): (&[Id], Option<Part<Id>>),
    ) -> Part<Id> {
        let theme = &self.theme;
        let gap = theme.space.xs2;
        let quiet = theme.small(theme.muted);
        let part = |of: fn(CallNumber) -> InView| {
            let id = Id::View(of(own.call));
            has.contains(&id).then(|| Part::named(id))
        };
        // What it adds stands before the box, so that whoever comes down to the box has passed it.
        let adds = [&*own.adds, RULE].map(|it| Part::words(Job::new(it, quiet.clone())));
        let [adds, room] = adds;
        let adds = Part::stack().with([adds, room.hidden(true)]);
        let options = Part::row().wrap().gap(theme.space.s);
        let options = options.row_gap(gap).align_items(Align::Center);
        let options = options.with(
            [part(InView::Always), part(InView::AddNote)]
                .into_iter()
                .flatten(),
        );
        let line = Id::Region(Region::AskedPart(own.call, AskedPart::Line));
        let line = if ui.control(&line).is_some() {
            said(ui, &line, theme.small(theme.ink))
        } else {
            Part::words(Job::new(&*own.line, quiet.clone()))
        };
        let room = lines().map(|it| Part::words(Job::new(&*it, quiet.clone())).hidden(true));
        let line = Part::stack().with([line.align_self(Align::End)]).with(room);
        let buttons = [part(InView::Approve), part(InView::Deny)];
        let buttons = Part::row()
            .wrap()
            .gap(gap)
            .with(buttons.into_iter().flatten());
        // Where the person looks who was about to press, or writes the reason.
        let is_gone = gone.is_some();
        let note = part(InView::Note);
        let (over_note, over_buttons) = if note.is_some() {
            (gone, None)
        } else {
            (None, gone)
        };
        let with = |part: Part<Id>, words: Option<Part<Id>>| {
            let part = part.hidden(is_gone);
            Part::stack().with([part].into_iter().chain(words))
        };
        Part::column()
            .with([adds, options].map(|it| it.hidden(is_gone)))
            .with(note.map(|it| with(it, over_note).margin_top(gap)))
            .with([line.hidden(is_gone).margin_top(gap)])
            .with([with(buttons, over_buttons).margin_top(theme.space.xs3)])
    }

    /// Finds the place of what stands under them all: how many are chosen on, and what leads to the agent whose calls are still
    /// open, on one row where there is room for one.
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
        let there: Vec<Id> = [Id::View(InView::Undecided)]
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
