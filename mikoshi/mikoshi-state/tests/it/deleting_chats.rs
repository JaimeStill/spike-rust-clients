//! No chat is deleted that a person wasn't asked about as it is, or that something of theirs is on its way to, and no word of
//! theirs is lost with one, whatever comes when.
//!
//! As in [`super::removing`], a made-up service that the client's own [`Service`](mikoshi_state::service::Service) asks holds
//! the chat, every order of what a person does, what becomes of a delete and of a message, and what another client does is
//! walked to a depth of three steps from each beginning, and walks of 40 steps go on from those at random. After each step the
//! button is pressed at once, in a copy: where what is asked has changed in that step, the press is refused.
//!
//! What it leaves out: what comes between the client's look at the chat and the delete after it. The service takes no
//! condition with a delete of a chat, and refuses it only while an answer is under way there.

use std::cell::RefCell;

use mikoshi_domain::chat::answer::Ending;
use mikoshi_domain::contexts::Context;
use mikoshi_domain::events::{Happening, Put};
use mikoshi_domain::id::{ContextId, SessionId};
use mikoshi_fixture::chat::{answered, asked, numbered, pending, turn};
use mikoshi_fixture::sessions::Kept;
use mikoshi_state::command::{Change, Command, Field, NoticeKey, Refusal, Task};
use mikoshi_state::focus::{Focus, InDialog, InView};
use mikoshi_state::location::Location;
use mikoshi_state::removal::Removal;
use mikoshi_state::request::{Answer, Expected, Heard, Listen, Request, Trouble, Wait};
use mikoshi_state::state::State;
use mikoshi_state::tree::TreeId;

use crate::support::chat::{
    chat_path, ended, happened, hear, here, message, plain, posts, quiet, say, the_events, waiting,
};
use crate::support::states::{at, run};
use crate::support::walk::walks;
use crate::support::{Frame, PSYOPS, SHARE, TOUR, World, context, refusal, silence};

const SHOW: Command = Command::Open(Location::Chats);
const WROTE: &str = "What was on the tape?";
const SAID: &str = "Go on.";

#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    /// The person asks to delete the chat, goes ahead, or closes the dialog.
    Begin,
    Press,
    Close,
    /// They go elsewhere, or to the chat.
    Go,
    Come,
    /// They write a message in it, and leave it at that.
    Write,
    /// They send one, which the service takes, answers to the end, refuses, or never got.
    Say,
    Take,
    End,
    Cut,
    /// Time goes by, so that they can have seen what changed.
    Passes,
    /// The service does what the delete says, or refuses it, as things are by then.
    Answer,
    /// The answer is lost, after the delete was done, or before.
    Lose {
        done: bool,
    },
    /// The service does it, and the news of that comes before the answer.
    Tells,
    /// The service refuses it for a reason of its own.
    Refuse,
    /// What is waited for is read, or none of it can be.
    Read,
    Miss,
    /// Another client does something, of which this one hears, or misses it.
    Other(Theirs, bool),
}

/// What another client does to the chat.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Theirs {
    Rename,
    Speak,
    /// It waits for an answer there, or no longer does.
    Answers,
    /// A call begins to wait for a decision there, and nothing else is seen to have happened.
    Asks,
    /// The call that waits is decided, and nothing else is seen to have happened yet.
    Decides,
    Delete,
}

/// A chat's name, when it was active, and whether a call in it waits.
type Chatted = (Option<String>, String, bool);

struct Life<'a> {
    world: &'a World,
    state: State,
    /// The chat as the last press was for it.
    pressed: Option<Chatted>,
    /// Whether the last answer was lost, and nothing has said yet what became of it.
    is_unknown: bool,
    is_ours: bool,
    /// The answer to a delete that was done, still on its way.
    held: Option<Answer>,
    /// Whether the service has the message that is on its way.
    is_taken: bool,
    is_written: bool,
    is_sent: bool,
    count: u32,
    trail: Vec<Step>,
}

fn is_change(wait: &Wait) -> bool {
    matches!(wait.request, Request::Change(..))
}

fn is_pause(wait: &Wait) -> bool {
    matches!(wait.request, Request::Pause(_))
}

fn on() -> ContextId {
    context(PSYOPS)
}

fn delete() -> Change {
    Change::DeleteSession(on(), quiet())
}

fn with<T>(world: &World, id: SessionId, change: impl FnOnce(&mut Kept) -> T) -> Option<T> {
    let mut sessions = world.store.sessions.lock().unwrap();
    let id = id.to_string();
    sessions.all.iter_mut().find(|it| it.id == id).map(change)
}

/// Has the chat be the latest of all, and the one that waits the next.
fn is_latest(world: &World) {
    let later = "2026-12-28T00:00:00Z".to_owned();
    with(world, quiet(), |it| it.active = later).unwrap();
    let before = "2026-12-27T00:00:00Z".to_owned();
    with(world, waiting(), |it| it.active = before).unwrap();
}

fn world() -> World {
    let world = World::new();
    is_latest(&world);
    world
}

/// The chat is called this.
fn call(world: &World, name: &str) {
    with(world, quiet(), |it| it.name = Some(name.to_owned())).unwrap();
}

fn listed(state: &State) -> Vec<SessionId> {
    let entries = state.conversations().unwrap().entries().iter();
    entries.flatten().map(|it| it.session.id).collect()
}

/// Whether a text says that nobody knows what became of a delete.
fn says_so(text: &str) -> bool {
    text.contains("may have been done")
}

impl<'a> Life<'a> {
    fn new(world: &'a mut World) -> Self {
        world.fill();
        let world: &'a World = world;
        is_latest(world);
        call(world, "Tapes");
        let mut state = world.open(&at(TOUR));
        // The list stands beside a chat too, and goes on being read there.
        world.run(&mut state, Command::SetAreas(true));
        world.run(&mut state, SHOW);
        Self {
            world,
            state,
            pressed: None,
            is_unknown: false,
            is_ours: false,
            held: None,
            is_taken: false,
            is_written: false,
            is_sent: false,
            count: 0,
            trail: Vec::new(),
        }
    }

    /// What the service has of the chat.
    fn truth(&self) -> Option<Chatted> {
        with(self.world, quiet(), |it| {
            let waits = !it.held.pending.is_empty();
            (it.name.clone(), it.active.clone(), waits)
        })
    }

    fn change(&self) -> Option<Wait> {
        self.state.waits_for().into_iter().find(is_change)
    }

    fn post(&self) -> Option<Listen> {
        posts(&self.state).into_iter().next()
    }

    fn press(state: &mut State) -> Result<(), Refusal> {
        let confirm = state.place(&Focus::Dialog(InDialog::Confirm));
        let press = confirm.kind.click().cloned();
        press
            .unwrap_or(Err(Refusal::NotThere))
            .and_then(|command| state.run(command))
    }

    fn is_here(&self) -> bool {
        self.state.location() == Location::read(&chat_path(quiet()))
    }

    /// What can happen now.
    fn steps(&self) -> Vec<Step> {
        use Step::*;
        let mut steps = Vec::new();
        let can = |command: Command| self.state.check(&command).is_ok();
        let begin = Command::Begin(Task::DeleteChat(on(), quiet()));
        if self.state.removal().is_some() {
            steps.push(Close);
            let mut copy = self.state.clone();
            steps.extend(Self::press(&mut copy).is_ok().then_some(Press));
        } else {
            steps.extend(can(begin).then_some(Begin));
            steps.push(if self.is_here() { Go } else { Come });
        }
        if self.is_here() {
            let write = Command::Write(Field::Message, WROTE.to_owned());
            // To write over what came back is to give that up.
            let is_blank = self.state.draft().is_empty();
            steps.extend((can(write) && !self.is_written && is_blank).then_some(Write));
            let is_new = !self.is_sent && is_blank;
            steps.extend((is_new && can(say(here(quiet()), SAID))).then_some(Say));
        }
        if self.post().is_some() {
            steps.push(if self.is_taken { End } else { Take });
            steps.push(Cut);
        }
        let waits = self.state.waits_for();
        steps.extend(waits.iter().any(is_pause).then_some(Passes));
        if waits.iter().any(is_change) {
            steps.extend([Answer, Lose { done: true }]);
            if self.held.is_none() {
                steps.extend([Refuse, Lose { done: false }]);
                steps.extend(self.truth().map(|_| Tells));
            }
        }
        if waits.iter().any(|it| !is_change(it) && !is_pause(it)) {
            steps.extend([Read, Miss]);
        }
        if self.truth().is_some() {
            use Theirs::*;
            let is_waiting = self.truth().is_some_and(|(.., waits)| waits);
            let asks = if is_waiting { Decides } else { Asks };
            let theirs = [Rename, Speak, Answers, asks, Delete].into_iter();
            steps.extend(theirs.flat_map(|it| [Other(it, true), Other(it, false)]));
        }
        steps
    }

    fn does(&mut self, step: Step) {
        self.trail.push(step);
        let before = self.state.removal().map(ToString::to_string);
        let was_there = self.truth().is_some();
        let was_sending = self.change().is_some();
        let was_post = self.post().is_some();
        match step {
            Step::Begin => {
                let begin = Task::DeleteChat(on(), quiet());
                self.state.run(Command::Begin(begin)).unwrap();
            }
            Step::Press => {
                self.pressed = self.asks_of();
                Self::press(&mut self.state).unwrap();
                self.is_unknown = false;
            }
            Step::Close => self.state.run(Command::Close).unwrap(),
            Step::Go => self.goes_to("/chats"),
            Step::Come => self.goes_to(&chat_path(quiet())),
            Step::Write => {
                let write = Command::Write(Field::Message, WROTE.to_owned());
                self.state.run(write).unwrap();
                self.is_written = true;
            }
            Step::Say => {
                self.state.run(say(here(quiet()), SAID)).unwrap();
                (self.is_sent, self.is_taken) = (true, false);
            }
            Step::Take => {
                let post = self.post().unwrap();
                let heard = if was_there {
                    self.is_taken = true;
                    let kept = turn(3, &[asked(SAID)]);
                    self.world.keeps(quiet(), |held| held.turns.push(kept));
                    self.is_active();
                    Heard::Started
                } else {
                    Heard::Refused(Trouble::Failed(refusal(404, "there is no such session")))
                };
                hear(&mut self.state, &post, [heard]);
            }
            Step::End => {
                let post = self.post().unwrap();
                if was_there {
                    let kept = turn(3, &[asked(SAID), answered("Done.")]);
                    self.world.keeps(quiet(), |held| {
                        held.turns.pop();
                        held.turns.push(kept);
                    });
                    self.is_active();
                }
                hear(&mut self.state, &post, [ended(Ending::Done)]);
            }
            Step::Cut => {
                let post = self.post().unwrap();
                let cut = if self.is_taken {
                    ended(Ending::Cut(None))
                } else {
                    Heard::Refused(Trouble::Failed(silence()))
                };
                hear(&mut self.state, &post, [cut]);
            }
            Step::Passes => self.give(is_pause),
            Step::Answer => {
                let wait = self.change().unwrap();
                let answer = self.held.take().unwrap_or_else(|| self.done(&wait));
                let refused = match &answer {
                    Answer::Change(Err(Trouble::ChatChanged { .. })) => self.truth(),
                    _ => None,
                };
                self.state.answer(&wait, answer);
                if let (Some(there), Some(removal)) = (refused, self.state.removal()) {
                    self.says(removal, there);
                }
            }
            Step::Tells => {
                let wait = self.change().unwrap();
                let answer = self.done(&wait);
                if self.truth().is_none() {
                    self.held = Some(answer);
                    self.hears(Happening::SessionDeleted {
                        context: on(),
                        session: quiet(),
                    });
                }
            }
            Step::Refuse => {
                let wait = self.change().unwrap();
                let no = wait.request.failed(refusal(403, "no"));
                self.state.answer(&wait, no);
            }
            Step::Lose { done } => {
                let wait = self.change().unwrap();
                if done && self.held.take().is_none() {
                    self.done(&wait);
                }
                let lost = wait.request.failed(silence());
                self.state.answer(&wait, lost);
                self.is_unknown = true;
            }
            Step::Read => self.give(|it| !is_change(it) && !is_pause(it)),
            Step::Miss => {
                let waits = self.state.waits_for().into_iter();
                for wait in waits.filter(|it| !is_change(it) && !is_pause(it)) {
                    let missed = wait.request.failed(silence());
                    self.state.answer(&wait, missed);
                }
            }
            Step::Other(what, is_heard) => {
                let what = self.other(what);
                if is_heard {
                    self.hears(what);
                }
            }
        }
        let trail = &self.trail;
        let is_sending = self.change().is_some();
        let is_begun = is_sending && !was_sending;
        assert!(!is_begun || step == Step::Press, "sent unasked: {trail:?}");
        let both = is_sending && self.post().is_some();
        assert!(!both, "a message and a delete are both out: {trail:?}");
        assert!(!is_begun || !was_post, "{trail:?}");
        self.check(step, was_there, before);
    }

    /// The look that refused the press has read the chat whole, so the dialog says it as the service has it.
    fn says(&self, removal: &Removal, (name, _, waits): Chatted) {
        let (said, trail) = (removal.to_string(), &self.trail);
        let name = name.unwrap();
        assert!(
            said.starts_with(&format!("Delete {name}? ")),
            "{said} {trail:?}"
        );
        let says_so = said.contains("A call in it waits");
        assert_eq!(says_so, waits, "{said} {trail:?}");
        let entries = self.state.conversations().unwrap().entries().iter();
        let listed = entries.flatten().find(|it| it.session.id == quiet());
        assert!(
            listed.is_none_or(|it| it.needs_decision == waits),
            "{trail:?}"
        );
        // Another one may be open by now, which no press of its own was refused in.
        let pressed = trail.iter().rposition(|it| *it == Step::Press);
        if trail[pressed.unwrap()..].contains(&Step::Close) {
            return;
        }
        // The reason is the call only where the person wasn't told of that yet.
        let was_told = self.pressed.as_ref().is_some_and(|(.., told)| *told);
        let why = self.state.trouble().unwrap();
        let is_the_call = why.starts_with("A call in it waits");
        assert_eq!(is_the_call, waits && !was_told, "{why} {trail:?}");
    }

    fn goes_to(&mut self, path: &str) {
        let to = Command::Open(Location::read(path));
        self.state.run(to).unwrap();
    }

    fn give(&mut self, is_one: impl Fn(&Wait) -> bool) {
        for wait in self.state.waits_for().iter().filter(|it| is_one(it)) {
            self.world.give(&mut self.state, wait);
        }
    }

    fn hears(&mut self, what: Happening) {
        let events = the_events(&self.state);
        hear(&mut self.state, &events, [happened(what)]);
    }

    /// Something happened in the chat just now.
    fn is_active(&mut self) {
        self.count += 1;
        let (hour, minute) = (self.count / 60, self.count % 60);
        let now = format!("2026-12-28T{hour:02}:{minute:02}:00Z");
        with(self.world, quiet(), |it| it.active = now);
    }

    /// The chat as the open dialog has it: what its button asks for.
    fn asks_of(&self) -> Option<Chatted> {
        let mut copy = self.state.clone();
        Self::press(&mut copy).ok()?;
        let wait = copy.waits_for().into_iter().find(is_change)?;
        match wait.request {
            Request::Change(
                _,
                Some(Expected::Chat {
                    name,
                    active,
                    waits,
                }),
            ) => {
                let said = self.state.removal().unwrap().to_string();
                assert_eq!(said.contains("A call in it waits"), waits, "{said}");
                Some((name, active.to_string(), waits))
            }
            other => panic!("{other:?}"),
        }
    }

    /// Has the service do what is sent, and holds what that took against what was asked when it was pressed for.
    fn done(&mut self, wait: &Wait) -> Answer {
        let there = self.truth();
        let is_held = with(self.world, quiet(), |it| it.is_answering);
        let answer = self.world.answer(&wait.request).unwrap();
        if let (Some((name, active, waits)), None) = (there, self.truth()) {
            let (shown, was_active, told) = self.pressed.clone().unwrap();
            assert_eq!((name, active), (shown, was_active), "{:?}", self.trail);
            assert!(
                told || !waits,
                "nobody said that it waits: {:?}",
                self.trail
            );
            assert_eq!(is_held, Some(false), "{:?}", self.trail);
            self.is_ours = true;
        }
        answer
    }

    fn other(&mut self, what: Theirs) -> Happening {
        let (context, session) = (on(), quiet());
        match what {
            Theirs::Rename => {
                self.count += 1;
                call(self.world, &format!("Tapes {}", self.count));
                Happening::SessionPut { context, session }
            }
            Theirs::Speak => {
                self.is_active();
                let kept = turn(3, &[asked("Hello."), answered("Hello.")]);
                if !self.is_taken {
                    self.world.keeps(session, |held| held.turns.push(kept));
                }
                Happening::Turn { context, session }
            }
            Theirs::Answers => {
                with(self.world, session, |it| it.is_answering ^= true);
                Happening::Turn { context, session }
            }
            Theirs::Asks => {
                let call = pending(&numbered(70), "call-9", "search", "{}");
                self.world.keeps(session, |held| held.pending = vec![call]);
                Happening::Asks(session)
            }
            Theirs::Decides => {
                self.world.keeps(session, |held| held.pending = Vec::new());
                Happening::Turn { context, session }
            }
            Theirs::Delete => {
                let id = session.to_string();
                let mut sessions = self.world.store.sessions.lock().unwrap();
                sessions.all.retain(|it| it.id != id);
                Happening::SessionDeleted { context, session }
            }
        }
    }

    /// Whether the person can find `words` in the chat, or beside where it was.
    fn finds(&self, words: &str) -> bool {
        let mut copy = self.state.clone();
        let is_on_its_way =
            copy.sent_to(here(quiet())) == Some(&message(words)) || self.post().is_some();
        if copy.check(&Command::Close).is_ok() {
            copy.run(Command::Close).unwrap();
        }
        let open = Command::Open(Location::read(&chat_path(quiet())));
        copy.run(open).unwrap();
        let mut kept = copy.unsent();
        is_on_its_way || copy.draft() == words || kept.any(|it| it.text() == words)
    }

    /// Whether the person went to the chat once the news that it is gone was there. What they find is that.
    fn came_since(&self) -> bool {
        let is_news = |it: &Step| {
            matches!(
                it,
                Step::Tells | Step::Other(Theirs::Delete, true) | Step::Read
            )
        };
        let news = self.trail.iter().position(is_news);
        news.is_some_and(|at| self.trail[at..].contains(&Step::Come))
    }

    fn check(&mut self, step: Step, was_there: bool, before: Option<String>) {
        let trail = &self.trail;
        let now = self.state.removal().map(ToString::to_string);
        if before.is_some() && now.is_some() && before != now {
            let mut copy = self.state.clone();
            let press = Self::press(&mut copy);
            assert!(press.is_err(), "{before:?} became {now:?}: {trail:?}");
        }
        if self.is_written {
            assert!(self.finds(WROTE), "what was written is lost: {trail:?}");
        }
        // The service had it, and an answer that ended says that it was heard.
        let has_arrived = self.is_taken;
        if self.is_sent && !has_arrived {
            assert!(self.finds(SAID), "what was sent is lost: {trail:?}");
        }
        let told = self.state.take().told;
        let says_gone = told.iter().any(|it| it.ends_with(" was gone already."));
        if says_gone {
            assert_eq!(self.truth(), None, "{trail:?}");
            let is_answered = matches!(step, Step::Answer | Step::Refuse);
            assert!(!self.is_ours && is_answered, "{trail:?}");
        }
        let was_lost = trail.iter().any(|it| matches!(it, Step::Lose { .. }));
        if step == Step::Answer && !was_there && !was_lost && !self.is_ours {
            assert!(says_gone, "{told:?}: {trail:?}");
        }
        let says_deleted = told.iter().any(|it| it.starts_with("Deleted "));
        if says_deleted {
            assert_eq!(self.truth(), None, "{told:?}: {trail:?}");
            assert!(now.is_none(), "{trail:?}");
            assert!(told.iter().any(|it| it.contains("Tapes")), "{told:?}");
            self.is_unknown = false;
        }
        // What this client has deleted shows nowhere, unless a message of its own is on its way there.
        if says_deleted || says_gone {
            assert!(!listed(&self.state).contains(&quiet()), "{trail:?}");
            let is_busy = self.post().is_some();
            assert!(!self.is_here() || is_busy || self.came_since(), "{trail:?}");
        }
        let trouble = self.state.trouble().is_some_and(|it| says_so(&it));
        let noticed = self.state.notices().iter().any(|(key, notice)| {
            matches!(key, NoticeKey::Failed(it) if *it == delete()) && says_so(&notice.text)
        });
        if self.is_unknown {
            assert!(trouble || noticed, "nobody says so: {trail:?}");
        }
        if matches!(step, Step::Lose { .. }) && !says_deleted {
            assert!(told.iter().any(|it| says_so(it)), "{told:?}: {trail:?}");
        }
    }

    /// Lets everything end, with the listening back after an outage, and looks at what is left.
    fn end(mut self) {
        if self.change().is_some() {
            self.does(Step::Answer);
        }
        while self.post().is_some() {
            self.does(if self.is_taken { Step::End } else { Step::Take });
        }
        let connected = mikoshi_domain::events::Heard::Connected { missed: true };
        let events = the_events(&self.state);
        hear(&mut self.state, &events, [Heard::Events(connected)]);
        self.world.settle(&mut self.state);
        let (trail, truth) = (&self.trail, self.truth());
        let is_listed = listed(&self.state).contains(&quiet());
        assert_eq!(is_listed, truth.is_some(), "{trail:?}");
        if self.state.removal().is_some() && truth.is_some() {
            assert_eq!(self.asks_of(), truth, "{trail:?}");
        }
        if self.is_written {
            assert!(self.finds(WROTE), "what was written is lost: {trail:?}");
        }
        assert!(listed(&self.state).contains(&waiting()), "{trail:?}");
    }
}

/// What was done before each walk.
fn beginnings() -> Vec<Vec<Step>> {
    use Step::*;
    let lost = Lose { done: true };
    let not_done = Lose { done: false };
    vec![
        vec![Begin],
        vec![Other(Theirs::Asks, true), Read, Begin, Press],
        vec![Begin, Press],
        vec![Begin, Press, lost],
        vec![Begin, Press, lost, Close],
        vec![Begin, Press, not_done, Close],
        vec![Begin, Press, Close],
        vec![Come, Read],
        vec![Come, Read, Write, Begin, Press],
        vec![Come, Read, Write, Begin, Press, lost, Close],
        vec![Come, Read, Say, Take],
        vec![Come, Read, Say, Cut, Begin, Press],
        vec![Come, Read, Begin, Press, not_done, Close, Say],
    ]
}

/// Goes on from `steps` by every order of `depth` more, and says how many orders those were.
fn walk(world: &mut World, steps: &[Step], depth: usize) -> usize {
    let mut life = Life::new(world);
    for step in steps {
        life.does(*step);
    }
    let next = life.steps();
    life.end();
    if depth == 0 {
        return 1;
    }
    let mut count = 0;
    for step in next {
        let steps = [steps, &[step]].concat();
        count += walk(world, &steps, depth - 1);
    }
    count
}

/// Walks every order from each `of` the beginnings.
fn walk_all(of: std::ops::Range<usize>) {
    let mut world = World::new();
    let mut count = 0;
    for steps in &beginnings()[of] {
        count += walk(&mut world, steps, 3);
    }
    assert!(count > 500, "only {count} were walked");
}

#[test]
fn no_chat_in_the_list_is_deleted_unseen_or_unasked() {
    walk_all(0..4);
}

#[test]
fn a_delete_whose_dialog_is_closed_is_told_of_until_it_is_known() {
    walk_all(4..7);
}

#[test]
fn no_word_is_lost_with_a_chat_that_shows() {
    walk_all(7..10);
}

#[test]
fn no_message_and_delete_are_out_at_once() {
    walk_all(10..13);
}

#[test]
fn no_chat_is_deleted_unseen_and_no_word_lost_in_a_long_walk() {
    let world = RefCell::new(World::new());
    let beginnings = beginnings();
    walks(300, beginnings.len(), 80, |beginning, draws| {
        let mut world = world.borrow_mut();
        let mut life = Life::new(&mut world);
        for step in &beginnings[beginning] {
            life.does(*step);
        }
        for draw in draws {
            let mut steps = life.steps();
            // A walk is of little use once what it is about is gone.
            if !draw.is_one_in(6, "gone") {
                steps.retain(|step| !matches!(step, Step::Other(Theirs::Delete, _)));
            }
            life.does(draw.pick(&steps));
        }
        life.end();
    });
}

/// A state that shows the list of all chats, with the dialog open about the quiet one.
fn asking(world: &World) -> State {
    let mut state = world.open(&at(TOUR));
    world.run(&mut state, SHOW);
    let begin = Command::Begin(Task::DeleteChat(on(), quiet()));
    world.run(&mut state, begin);
    state
}

#[test]
fn the_dialog_names_the_chat_and_says_what_goes() {
    let world = world();
    call(&world, "Tapes");
    let state = asking(&world);
    let dialog = state.dialog().unwrap();
    assert_eq!(
        (dialog.title(), dialog.action().as_deref()),
        ("Delete chat", Some("Delete"))
    );
    let asks = "Delete Tapes? It is in share/psyops, and something last happened in it on Dec 28, 2026, 12:00\u{a0}AM. Everything said in it goes, and what its sub-agents did. The analyses that were saved from it stay.";
    assert_eq!(state.removal().unwrap().to_string(), asks);
    with(&world, quiet(), |it| it.name = None);
    let mut state = asking(&world);
    let asked = state.removal().unwrap().to_string();
    assert!(
        asked.starts_with("Delete Chat of Dec 19, 2026, 4:03\u{a0}PM? "),
        "{asked}"
    );
    Life::press(&mut state).unwrap();
    world.settle(&mut state);
    assert_eq!(
        state.told(),
        ["Deleted Chat of Dec 19, 2026, 4:03\u{a0}PM."]
    );
    assert!(!listed(&state).contains(&quiet()));
}

/// A chat is called the same in the list of all, in that of its context, and where a person is asked about it.
#[test]
fn a_chat_is_called_the_same_wherever_it_shows() {
    let world = world();
    for name in [None, Some("Tapes")] {
        with(&world, quiet(), |it| it.name = name.map(str::to_owned)).unwrap();
        let all = world.open("/chats");
        let mut own = world.open(&format!("{}/chat", at(PSYOPS)));
        world.run(&mut own, Command::ReadOlder);
        let row = Focus::View(InView::Session(quiet()));
        let called = all.chat_listed(quiet()).unwrap().name;
        for said in [
            all.control(&row).unwrap().label,
            own.control(&row).unwrap().label,
            asking(&world).removal().unwrap().name(),
        ] {
            assert_eq!(said, called);
        }
        match name {
            Some(name) => assert_eq!(called, name),
            None => assert!(called.starts_with("Chat of "), "{called}"),
        }
    }
}

#[test]
fn the_list_of_its_context_shows_once_the_chat_that_showed_is_gone() {
    let world = world();
    call(&world, "Tapes");
    let mut state = world.open(&chat_path(quiet()));
    let begin = Command::Begin(Task::DeleteChat(on(), quiet()));
    world.run(&mut state, begin);
    Life::press(&mut state).unwrap();
    world.settle(&mut state);
    assert_eq!(state.location(), Location::Sessions(on()));
    assert_eq!(state.told(), ["Deleted Tapes."]);
    assert!(state.chat(quiet()).is_none());
    assert!(state.dialog().is_none());
}

/// The notice leads to where the words are kept, though nothing else of the chat is.
#[test]
fn words_that_were_written_in_a_deleted_chat_are_kept_with_a_notice_that_leads_there() {
    let world = world();
    let mut state = world.open(&chat_path(quiet()));
    let write = Command::Write(Field::Message, WROTE.to_owned());
    // It is deleted from the list, where the chat itself isn't held any more.
    for command in [write, Command::Open(Location::read(&at(TOUR))), SHOW] {
        world.run(&mut state, command);
    }
    for number in 0..12 {
        let place = if number % 2 == 0 { SHARE } else { TOUR };
        let open = Command::Open(Location::read(&at(place)));
        world.run(&mut state, open);
    }
    assert!(state.chat(quiet()).is_none(), "it is held still");
    let begin = Command::Begin(Task::DeleteChat(on(), quiet()));
    world.run(&mut state, begin);
    Life::press(&mut state).unwrap();
    world.settle(&mut state);
    let key = NoticeKey::Unsent(quiet(), None);
    let to = state.notices().get(&key).unwrap().to.clone();
    assert_eq!(to, Location::read(&chat_path(quiet())));
    world.run(&mut state, Command::Open(to));
    let kept: Vec<_> = state.unsent().map(|it| it.text().to_owned()).collect();
    assert_eq!(kept, [WROTE]);
    assert!(state.unsent().all(|it| it.is_homeless()));
}

/// The service holds a chat for whoever waits for its answer. That is said in the dialog, which can be tried again.
#[test]
fn a_chat_that_another_client_has_an_answer_in_stays_and_the_dialog_says_why() {
    let world = world();
    call(&world, "Tapes");
    with(&world, quiet(), |it| it.is_answering = true);
    let mut state = asking(&world);
    Life::press(&mut state).unwrap();
    world.settle(&mut state);
    let trouble = state.trouble().unwrap();
    assert!(
        trouble.contains("another answer holds the session"),
        "{trouble}"
    );
    assert!(listed(&state).contains(&quiet()));
    with(&world, quiet(), |it| it.is_answering = false);
    Life::press(&mut state).unwrap();
    world.settle(&mut state);
    assert!(!listed(&state).contains(&quiet()));
}

/// One that is sent again after a lost answer, and is refused since the chat is held, wasn't done before.
#[test]
fn a_chat_that_is_held_after_a_lost_answer_is_known_to_be_there() {
    let world = world();
    let mut state = asking(&world);
    Life::press(&mut state).unwrap();
    let lose = |state: &mut State| {
        let wait = state.waits_for().into_iter().find(is_change).unwrap();
        state.answer(&wait, wait.request.failed(silence()));
    };
    lose(&mut state);
    world.settle(&mut state);
    assert!(says_so(&state.trouble().unwrap()));
    with(&world, quiet(), |it| it.is_answering = true);
    Life::press(&mut state).unwrap();
    world.settle(&mut state);
    let trouble = state.trouble().unwrap();
    assert!(!says_so(&trouble), "{trouble}");
}

#[test]
fn a_chat_with_something_under_way_here_can_t_be_deleted_until_it_is_over() {
    let world = world();
    let mut state = world.open(&chat_path(quiet()));
    let begin = Command::Begin(Task::DeleteChat(on(), quiet()));
    run(&mut state, [say(here(quiet()), SAID)]);
    let under_way = Refusal::Unfinished(
        "An answer is under way in this chat. Stop it, or wait for its end.".to_owned(),
    );
    for command in [&begin, &Command::Change(delete())] {
        assert_eq!(state.check(command), Err(under_way.clone()));
    }
    let post = posts(&state).remove(0);
    hear(&mut state, &post, [Heard::Started]);
    assert_eq!(state.check(&begin), Err(under_way));
    hear(&mut state, &post, [ended(Ending::Done)]);
    assert_eq!(state.check(&begin), Ok(()));
}

#[test]
fn nothing_is_said_or_decided_in_a_chat_that_is_being_deleted() {
    let world = world();
    let mut state = world.open(&chat_path(waiting()));
    let decide = {
        use mikoshi_state::command::Choice;
        let mut copy = state.clone();
        for call in crate::support::chat::calls() {
            let ask = copy.shown_chat().unwrap().waits_with(call).unwrap().clone();
            copy.run(Command::Choose(waiting(), ask, Choice::Deny))
                .unwrap();
        }
        let decided = copy.shown_chat().unwrap().decisions().unwrap();
        state = copy;
        Command::Decide(waiting(), decided)
    };
    assert_eq!(state.check(&decide), Ok(()));
    world.run(
        &mut state,
        Command::Begin(Task::DeleteChat(on(), waiting())),
    );
    Life::press(&mut state).unwrap();
    // It goes on without its dialog.
    run(&mut state, [Command::Close]);
    let told = say(here(waiting()), SAID);
    assert_eq!(state.check(&told), Err(Refusal::Busy));
    assert_eq!(state.check(&decide), Err(Refusal::Busy));
}

/// A chat goes only by the question that a person was asked about that very chat. A command alone, or one while another is
/// asked about, would send it with nothing of how they were shown it, so that nobody looks before it goes.
#[test]
fn nothing_deletes_a_chat_but_the_question_about_that_one() {
    let world = world();
    let delete = |id| Command::Change(Change::DeleteSession(on(), id));
    let mut state = world.open(&chat_path(quiet()));
    world.run(&mut state, SHOW);
    let refused = |state: &mut State, id, why: Refusal| {
        assert_eq!(state.check(&delete(id)), Err(why.clone()));
        assert_eq!(state.run(delete(id)), Err(why));
        assert!(!state.waits_for().iter().any(is_change), "{id:?}");
    };
    refused(&mut state, quiet(), Refusal::NotThere);
    let begin = Command::Begin(Task::DeleteChat(on(), waiting()));
    world.run(&mut state, begin);
    refused(&mut state, quiet(), Refusal::Covered);
    assert_eq!(state.check(&delete(waiting())), Ok(()));
    world.run(&mut state, Command::Close);
    refused(&mut state, waiting(), Refusal::NotThere);
}

/// While the calls are read once more before the decisions go, these are as good as sent.
#[test]
fn a_chat_whose_decisions_are_about_to_go_can_t_be_deleted() {
    use mikoshi_state::command::Choice;
    let world = world();
    let mut state = world.open(&chat_path(waiting()));
    for call in crate::support::chat::calls() {
        let ask = state
            .shown_chat()
            .unwrap()
            .waits_with(call)
            .unwrap()
            .clone();
        state
            .run(Command::Choose(waiting(), ask, Choice::Deny))
            .unwrap();
    }
    let decided = state.shown_chat().unwrap().decisions().unwrap();
    run(&mut state, [Command::Decide(waiting(), decided)]);
    assert_eq!(posts(&state), [], "they are still held");
    let delete = Command::Change(Change::DeleteSession(on(), waiting()));
    assert!(matches!(state.check(&delete), Err(Refusal::Unfinished(_))));
}

#[test]
fn a_chat_that_nobody_has_listed_or_opened_can_t_be_asked_about() {
    let world = world();
    let state = world.open(&at(TOUR));
    let begin = Command::Begin(Task::DeleteChat(on(), plain()));
    assert_eq!(state.check(&begin), Err(Refusal::NotThere));
}

/// An older service has the chat, and no way to delete it. The dialog says that, and nothing is lost.
#[test]
fn an_older_service_can_t_delete_a_chat_and_the_dialog_says_so() {
    let world = world();
    world.store.sessions.lock().unwrap().is_older = true;
    let mut state = world.open(&chat_path(quiet()));
    let begin = Command::Begin(Task::DeleteChat(on(), quiet()));
    world.run(&mut state, begin);
    Life::press(&mut state).unwrap();
    world.settle(&mut state);
    let said = "This server can't delete a chat. It is older than this client.";
    assert_eq!(state.trouble().as_deref(), Some(said));
    world.run(&mut state, Command::Close);
    assert!(state.shown_chat().unwrap().thread().shown().is_some());
}

/// A chat goes with its context, so a question about one of its chats is over too.
#[test]
fn a_dialog_about_a_chat_says_that_it_went_with_its_context() {
    let world = world();
    call(&world, "Tapes");
    let mut state = asking(&world);
    let events = the_events(&state);
    hear(
        &mut state,
        &events,
        [happened(Happening::ContextDeleted(on()))],
    );
    assert_eq!(
        state.trouble().as_deref(),
        Some("Tapes is gone: it was deleted.")
    );
    assert!(state.dialog_is_over());
}

/// Nothing leads to a chat that is gone but to read what was written there.
#[test]
fn the_notices_of_a_deleted_chat_go_with_it() {
    let world = world();
    let mut state = world.open(&chat_path(waiting()));
    for command in [Command::Open(Location::read(&at(TOUR))), SHOW] {
        world.run(&mut state, command);
    }
    let waits = NoticeKey::Waits(waiting());
    assert!(state.notices().get(&waits).is_some());
    let begin = Command::Begin(Task::DeleteChat(on(), waiting()));
    world.run(&mut state, begin);
    Life::press(&mut state).unwrap();
    world.settle(&mut state);
    assert!(state.notices().is_empty());
    assert!(state.chat(waiting()).is_none());
}

/// A read of a chat that is there after a lost answer shows it as it is, with what has happened in it since.
#[test]
fn a_chat_that_something_happened_in_is_asked_about_anew() {
    let world = world();
    call(&world, "Tapes");
    let mut state = asking(&world);
    call(&world, "Reels");
    Life::press(&mut state).unwrap();
    world.settle(&mut state);
    assert_eq!(
        state.trouble().as_deref(),
        Some(
            "It has another name since, or something has happened in it, so it was left as it is."
        )
    );
    assert!(
        state
            .removal()
            .unwrap()
            .to_string()
            .starts_with("Delete Reels? ")
    );
    let list = state.conversations().unwrap().entries().iter().flatten();
    let names: Vec<_> = list.map(|it| it.session.name.as_deref()).collect();
    assert_eq!(names[0], Some("Reels"));
    // What an event tells of it is said in the dialog too.
    call(&world, "Spools");
    let events = the_events(&state);
    let (context, session) = (on(), quiet());
    let put = Happening::SessionPut { context, session };
    hear(&mut state, &events, [happened(put)]);
    world.settle(&mut state);
    let trouble = state.trouble().unwrap();
    assert!(
        trouble.contains("It was called Reels until just now."),
        "{trouble}"
    );
}

/// A message can be on its way to a chat whose delete got no answer. The news that the chat is gone leaves the message
/// waited for, and its own end says that it didn't arrive.
#[test]
fn a_message_on_its_way_to_a_chat_that_turns_out_deleted_is_waited_for_and_given_back() {
    let world = world();
    let mut state = world.open(&chat_path(quiet()));
    let begin = Command::Begin(Task::DeleteChat(on(), quiet()));
    world.run(&mut state, begin);
    Life::press(&mut state).unwrap();
    let wait = state.waits_for().into_iter().find(is_change).unwrap();
    state.answer(&wait, wait.request.failed(silence()));
    run(&mut state, [Command::Close, say(here(quiet()), SAID)]);
    let post = posts(&state).remove(0);
    world.answer(&wait.request).unwrap();
    let events = the_events(&state);
    let (context, session) = (on(), quiet());
    let gone = Happening::SessionDeleted { context, session };
    hear(&mut state, &events, [happened(gone)]);
    assert_eq!(state.sent_to(here(quiet())), Some(&message(SAID)));
    assert_eq!(posts(&state), std::slice::from_ref(&post));
    let none = Trouble::Failed(refusal(404, "there is no such session"));
    hear(&mut state, &post, [Heard::Refused(none)]);
    world.settle(&mut state);
    let is_kept = state.draft() == SAID || state.unsent().any(|it| it.text() == SAID);
    assert!(is_kept, "{:?}", state.location());
}

/// Two chats can begin with the same words, and one may have none. Where each is and when it was used last tells them apart.
#[test]
fn two_chats_of_one_name_are_told_apart_in_the_dialog() {
    let world = world();
    for id in [quiet(), waiting()] {
        for name in [Some("Tapes"), None] {
            with(&world, id, |it| it.name = name.map(str::to_owned)).unwrap();
        }
    }
    let mut state = world.open(&at(TOUR));
    world.run(&mut state, SHOW);
    let mut asked = |id| {
        let begin = Command::Begin(Task::DeleteChat(on(), id));
        world.run(&mut state, begin);
        let asked = state.removal().unwrap().to_string();
        world.run(&mut state, Command::Close);
        asked
    };
    let (one, other) = (asked(quiet()), asked(waiting()));
    assert_ne!(one, other);
    assert!(one.contains("on Dec 28, 2026, 12:00\u{a0}AM."), "{one}");
    assert!(other.contains("on Dec 27, 2026, 12:00\u{a0}AM."), "{other}");
    let waits = "A call in it waits for a decision, and will never run.";
    assert!(!one.contains(waits) && other.contains(waits), "{other}");
}

/// The place is known by the list where the tree and the path don't have it, and the dialog follows as it is moved.
#[test]
fn the_dialog_says_where_the_chat_is_as_its_context_is_moved() {
    let world = world();
    let mut state = asking(&world);
    let said = |state: &State| state.removal().unwrap().to_string();
    assert!(said(&state).contains("It is in share/psyops,"));
    let (psyops, tour) = (on().to_string(), context(TOUR).to_string());
    let contexts = &world.store.contexts;
    contexts.relocate(&psyops, &tour, None).unwrap();
    let moved = Happening::ContextPut {
        context: on(),
        parent: Some(context(TOUR)),
        how: Put::Moved,
    };
    let events = the_events(&state);
    hear(&mut state, &events, [happened(moved)]);
    state.settle_with(|request| match request {
        Request::Pause(_) => None,
        request => world.answer(request),
    });
    assert!(
        said(&state).contains("It is in tour/psyops,"),
        "{}",
        said(&state)
    );
    assert!(
        Life::press(&mut state).is_err(),
        "it was pressed for before"
    );
    let news = state.removal().unwrap().news();
    assert_eq!(news, Some("It was in share/psyops until just now."));
}

/// The list can be older than the tree: it is still being read again. Once the tree lets go of the row, as where it
/// isn't on the pages that are read again, what the dialog has already said is newer than what the list says.
#[test]
fn the_dialog_never_goes_back_to_an_older_name_of_the_chat_s_context() {
    let world = world();
    let mut state = world.open(&at(PSYOPS));
    for command in [
        Command::Open(Location::read(&at(TOUR))),
        SHOW,
        Command::Begin(Task::DeleteChat(on(), quiet())),
    ] {
        world.run(&mut state, command);
    }
    let events = the_events(&state);
    let renamed = Happening::ContextPut {
        context: on(),
        parent: Some(context(SHARE)),
        how: Put::Renamed,
    };
    let contexts = &world.store.contexts;
    contexts.rename(&on().to_string(), "tapes").unwrap();
    for lets_go in [false, true] {
        hear(&mut state, &events, [happened(renamed.clone())]);
        state.settle_with(|request| match request {
            Request::Conversations(_) | Request::Pause(_) => None,
            Request::Children(..) => {
                let mut answer = world.answer(request);
                if let (true, Some(Answer::Children(Ok(page)))) = (lets_go, &mut answer) {
                    let is_it = |it: &Context| it.id() == on();
                    page.items.retain(|it| !it.as_ref().is_ok_and(is_it));
                }
                answer
            }
            request => world.answer(request),
        });
        let is_known = state.tree(TreeId::Side).unwrap().names(on()).is_some();
        assert_eq!(is_known, !lets_go);
        let said = state.removal().unwrap().to_string();
        assert!(said.contains("It is in share/tapes,"), "{lets_go}: {said}");
    }
}

/// What hides or turns the text after it is marked in the dialog, as it is in the lists.
#[test]
fn the_dialog_marks_what_hides_in_the_name_of_the_chat_s_context() {
    let world = world();
    let contexts = &world.store.contexts;
    contexts.rename(&on().to_string(), "a\u{202e}b").unwrap();
    // By the list alone, and by the tree.
    for path in [at(TOUR), at(PSYOPS)] {
        let mut state = world.open(&path);
        world.run(&mut state, SHOW);
        let listed = state.chat_listed(quiet()).unwrap().place;
        let begin = Command::Begin(Task::DeleteChat(on(), quiet()));
        world.run(&mut state, begin);
        let said = state.removal().unwrap().to_string();
        assert!(!said.contains('\u{202e}'), "{path}: {said:?}");
        assert!(
            said.contains(&format!("It is in {listed},")),
            "{path}: {said:?}"
        );
    }
}

/// What is written in it is kept, which is said before and not only after.
#[test]
fn the_dialog_says_that_what_was_written_there_is_kept() {
    let world = world();
    let kept = "What you wrote in it and haven't sent is kept.";
    let mut state = world.open(&chat_path(quiet()));
    let begin = Command::Begin(Task::DeleteChat(on(), quiet()));
    // Blanks alone can't be sent, so they aren't kept.
    for (text, is_said) in [("", false), (WROTE, true), (" \n ", false)] {
        let write = Command::Write(Field::Message, text.to_owned());
        for command in [write, begin.clone()] {
            world.run(&mut state, command);
        }
        let removal = state.removal().unwrap();
        assert_eq!(removal.unsent(), is_said.then_some(kept));
        assert_eq!(removal.to_string().contains(kept), is_said);
        assert_eq!(removal.news(), None, "nothing has changed");
        world.run(&mut state, Command::Close);
    }
}

/// The list of one context's chats doesn't say which of them wait. So the look before the delete does.
#[test]
fn a_call_that_waits_is_told_of_before_the_chat_goes_though_no_list_said_it() {
    let world = world();
    let mut state = world.open(&format!("{}/chat", at(PSYOPS)));
    let begin = Command::Begin(Task::DeleteChat(on(), waiting()));
    world.run(&mut state, begin);
    let waits = "A call in it waits for a decision";
    let said = |state: &State| state.removal().unwrap().to_string();
    assert!(!said(&state).contains(waits), "nothing knows of it yet");
    Life::press(&mut state).unwrap();
    world.settle(&mut state);
    assert!(state.trouble().unwrap().starts_with(waits));
    assert!(said(&state).contains(waits));
    assert!(with(&world, waiting(), |_| ()).is_some(), "it is there");
    Life::press(&mut state).unwrap();
    world.settle(&mut state);
    assert!(
        with(&world, waiting(), |_| ()).is_none(),
        "it was asked for"
    );
}

/// Nothing has changed as a dialog opens, whatever goes with what it is about.
#[test]
fn the_dialog_of_a_context_with_an_unsent_message_opens_with_no_news() {
    let world = world();
    let mut state = world.open(&chat_path(quiet()));
    let write = Command::Write(Field::Message, WROTE.to_owned());
    for command in [write, Command::Open(Location::read(&at(PSYOPS)))] {
        world.run(&mut state, command);
    }
    world.run(&mut state, Command::Begin(Task::DeleteContext));
    let removal = state.removal().unwrap();
    let goes = "A message you wrote in its chat and haven't sent goes with it.";
    assert_eq!((removal.unsent(), removal.news()), (Some(goes), None));
}
