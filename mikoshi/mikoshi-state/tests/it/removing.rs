//! Nothing is deleted that a person wasn't shown, nothing is sent that they didn't press for, and a delete whose answer
//! is lost says so until it is known, whatever comes when.
//!
//! A made-up service, which the client's own [`Service`](mikoshi_state::service::Service) asks, holds a context with
//! another below it and an item that two contexts hold. Every order of what a person does, what becomes of a delete, and
//! what another client does meanwhile is walked to a depth of three steps from each of eleven beginnings, and 400 walks
//! of 40 steps go on from those at random.
//!
//! After each step the button is pressed at once, in a copy: where what the dialog asks has changed in that step, the
//! press is refused, since nobody can have read it yet. Whatever a delete took is held against what was asked when it
//! was pressed for: the names down to it, how many go with it, and the contexts that lose it.
//!
//! What it leaves out:
//!
//! - that a context whose name can't be read is shown by its id;
//! - a change that comes between the client's look and the delete after it, which the service alone could guard;
//! - which contexts go with one, of which the service, and so the dialog, tells the number alone;
//! - a context above the one to delete that is renamed or moved, and a delete sent with no dialog;
//! - another service: a client is opened with the address of one and keeps it to its end, so a delete and what isn't known
//!   of it never meet a second.

use std::cell::RefCell;

use mikoshi_domain::contexts::Move;
use mikoshi_domain::events::{Happening, Put};
use mikoshi_domain::id::ContextId;
use mikoshi_domain::time::Zone;
use mikoshi_state::command::{Change, Command, Field, NoticeKey, Refusal, Task};
use mikoshi_state::focus::{Focus, InDialog};
use mikoshi_state::location::Location;
use mikoshi_state::removal::Target;
use mikoshi_state::request::{Answer, Request, Wait};
use mikoshi_state::state::{Start, State};

use crate::support::chat::{happened, hear, the_events};
use crate::support::states::at;
use crate::support::walk::walks;
use crate::support::{
    Frame, PLAIN, PSYOPS, SHARE, TAPES, TOUR, World, ZULU, context, held, item, name, refusal,
    silence,
};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    /// The person writes a message in a chat of the context below, and comes back without sending it.
    Write,
    /// The person asks to delete what shows, goes ahead, or closes the dialog.
    Begin,
    Press,
    Close,
    /// They go to a context below what is to be deleted.
    Below,
    /// They go elsewhere, or back.
    Go,
    Back,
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
    /// Another client changes something, of which this one hears, or misses it.
    Other(Theirs, bool),
}

/// What another client does.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Theirs {
    /// It gives what is to be deleted another name, or a context that the item is in.
    Rename,
    /// It moves that, or places the item in one more context.
    Move,
    /// It makes a context below it, or takes the item out of one.
    Grow,
    /// It deletes the context below it that was there from the start, and leaves it.
    Prune,
    /// It deletes it.
    Delete,
}

/// What shows as a walk begins, and is deleted in it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Of {
    Branch,
    Leaf,
    Item,
}

struct Life<'a> {
    world: &'a World,
    of: Of,
    state: State,
    /// What the dialog asked when the last press was taken.
    pressed: Option<String>,
    /// Whether the last answer was lost, and nothing has said yet what became of it.
    is_unknown: bool,
    /// Whether what is to be deleted was deleted by this client.
    is_ours: bool,
    /// The answer to a delete that was done, still on its way.
    held: Option<Answer>,
    /// The context that what was deleted was in, and what it was called.
    was: Option<(ContextId, String)>,
    /// Whether the news that it is gone came while the open dialog asked about it.
    is_known_gone: bool,
    /// How many names were given and contexts made.
    count: u32,
    trail: Vec<Step>,
}

fn is_change(wait: &Wait) -> bool {
    matches!(wait.request, Request::Change(..))
}

fn is_pause(wait: &Wait) -> bool {
    matches!(wait.request, Request::Pause(_))
}

impl<'a> Life<'a> {
    fn new(world: &'a mut World, of: Of) -> Self {
        world.fill();
        let world: &'a World = world;
        place(world, &[SHARE, ZULU]);
        let path = match of {
            Of::Branch => at(PSYOPS),
            Of::Leaf => at(TAPES),
            Of::Item => format!("{}/items/{}", at(SHARE), item(PLAIN)),
        };
        Self {
            world,
            of,
            state: world.open(&path),
            pressed: None,
            is_unknown: false,
            is_ours: false,
            held: None,
            was: None,
            is_known_gone: false,
            count: 0,
            trail: Vec::new(),
        }
    }

    fn id(&self) -> ContextId {
        match self.of {
            Of::Branch => context(PSYOPS),
            Of::Leaf | Of::Item => context(TAPES),
        }
    }

    fn target(&self) -> Target {
        match self.of {
            Of::Item => Target::Item(item(PLAIN)),
            _ => Target::Context(self.id()),
        }
    }

    /// What the dialog has to ask for what the service holds now, or nothing once that is gone.
    fn truth(&self) -> Option<String> {
        let store = &self.world.store;
        let names = |id: &str| {
            let path = store.contexts.path(id).unwrap();
            let names: Vec<String> = path.iter().skip(1).map(|it| it.name.clone()).collect();
            names.join("/")
        };
        if matches!(self.of, Of::Item) {
            let items = store.items();
            let held = items.iter().find(|it| it.id == item(PLAIN).to_string())?;
            let mut places = held.contexts.clone();
            places.sort();
            let shown: Vec<String> = places.iter().map(|it| names(it)).collect();
            let costs = match shown.len() {
                1 => "It is placed in 1 context, which loses it".to_owned(),
                count => format!("It is placed in {count} contexts, which lose it"),
            };
            return Some(format!(
                "Delete {}? {costs}: {}.",
                held.name,
                shown.join(", ")
            ));
        }
        let id = self.id().to_string();
        store.contexts.find(&id).ok()?;
        Some(match store.contexts.subtree(&id).len() - 1 {
            0 => format!("Delete {}?", names(&id)),
            1 => format!(
                "Delete {}? It has 1 descendant, which the delete removes too.",
                names(&id)
            ),
            count => format!(
                "Delete {}? It has {count} descendants, which the delete removes too.",
                names(&id)
            ),
        })
    }

    /// What the dialog asks, but for what it says of a message that wasn't sent.
    fn asked(&self) -> Option<String> {
        let removal = self.state.removal()?;
        let asked = removal.to_string();
        let unsent = removal.unsent().map(|it| format!(" {it}"));
        Some(unsent.map_or(asked.clone(), |it| asked.replace(&it, "")))
    }

    /// What was asked, with a context whose name couldn't be read, and so was shown by its id, by its name.
    fn named(&self, asked: &str) -> String {
        [SHARE, TOUR, ZULU]
            .into_iter()
            .fold(asked.to_owned(), |asked, id| {
                let id = context(id).to_string();
                let name = self.world.store.contexts.find(&id).unwrap().name;
                asked.replace(&id, &name)
            })
    }

    fn change(&self) -> Option<Wait> {
        self.state.waits_for().into_iter().find(is_change)
    }

    fn press(state: &mut State) -> Result<(), Refusal> {
        let confirm = state.place(&Focus::Dialog(InDialog::Confirm));
        // There is none in a dialog about something that is gone.
        let press = confirm.kind.click().cloned();
        press
            .unwrap_or(Err(Refusal::NotThere))
            .and_then(|command| state.run(command))
    }

    /// What can happen now.
    fn steps(&self) -> Vec<Step> {
        use Step::*;
        let mut steps = Vec::new();
        let begin = match self.of {
            Of::Item => Task::DeleteItem,
            _ => Task::DeleteContext,
        };
        let can_begin = self.state.check(&Command::Begin(begin)).is_ok();
        let is_here = match self.of {
            Of::Item => true,
            _ => self.state.selected() == self.id(),
        };
        steps.extend((can_begin && is_here).then_some(Begin));
        if self.state.removal().is_some() {
            steps.push(Close);
            let mut copy = self.state.clone();
            steps.extend(Self::press(&mut copy).is_ok().then_some(Press));
        } else {
            steps.push(Go);
            let is_there = self.of == Of::Branch && self.state.selected() != context(TAPES);
            steps.extend(is_there.then_some(Below));
            steps.extend(self.state.check(&Command::Back).is_ok().then_some(Back));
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
            let theirs = match self.of {
                Of::Item => &[Theirs::Rename, Theirs::Move, Theirs::Grow, Theirs::Delete][..],
                _ => &[
                    Theirs::Rename,
                    Theirs::Move,
                    Theirs::Grow,
                    Theirs::Prune,
                    Theirs::Delete,
                ],
            };
            let tapes = context(TAPES).to_string();
            let can_prune = self.of == Of::Branch && self.world.store.contexts.find(&tapes).is_ok();
            let theirs = theirs
                .iter()
                .filter(|it| **it != Theirs::Prune || can_prune);
            steps.extend(theirs.flat_map(|it| [Other(*it, true), Other(*it, false)]));
        }
        steps
    }

    fn does(&mut self, step: Step) {
        self.trail.push(step);
        let before = self.shown();
        let was_there = self.truth().is_some();
        let was_sending = self.state.sending().is_some();
        match step {
            Step::Write => {
                let here = self.state.location();
                let chat = format!("{}/chat", at(TAPES));
                let write = Command::Write(Field::Message, "What is in them?".to_owned());
                for command in [
                    Command::Open(Location::read(&chat)),
                    write,
                    Command::Open(here),
                ] {
                    self.world.run(&mut self.state, command);
                }
            }
            Step::Begin => {
                let task = match self.of {
                    Of::Item => Task::DeleteItem,
                    _ => Task::DeleteContext,
                };
                self.state.run(Command::Begin(task)).unwrap();
            }
            Step::Press => {
                self.pressed = self.asked();
                Self::press(&mut self.state).unwrap();
                self.is_unknown = false;
            }
            Step::Close => {
                self.is_known_gone = false;
                self.state.run(Command::Close).unwrap();
            }
            Step::Below => self
                .state
                .run(Command::Open(Location::Context(context(TAPES))))
                .unwrap(),
            Step::Go => self
                .state
                .run(Command::Open(Location::Context(context(TOUR))))
                .unwrap(),
            Step::Back => self.state.run(Command::Back).unwrap(),
            Step::Passes => self.give(is_pause),
            Step::Answer => {
                let wait = self.change().unwrap();
                let answer = self.held.take().unwrap_or_else(|| self.done(&wait));
                self.state.answer(&wait, answer);
            }
            Step::Tells => {
                let wait = self.change().unwrap();
                let answer = self.done(&wait);
                if self.truth().is_none() {
                    self.held = Some(answer);
                    let news = match self.target() {
                        Target::Item(id) => Happening::ItemDeleted(id),
                        Target::Context(id) => Happening::ContextDeleted(id),
                        Target::Chat(..) => unreachable!("no chat is deleted here"),
                    };
                    self.is_known_gone = self.asked().is_some();
                    let events = the_events(&self.state);
                    hear(&mut self.state, &events, [happened(news)]);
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
            Step::Other(what, hears) => {
                let is_delete = what == Theirs::Delete;
                let what = self.other(what);
                if hears {
                    self.is_known_gone |= is_delete && self.asked().is_some();
                    let events = the_events(&self.state);
                    hear(&mut self.state, &events, [happened(what)]);
                }
            }
        }
        let is_sending = self.state.sending().is_some();
        assert!(
            was_sending || !is_sending || step == Step::Press,
            "sent with no press: {:?}",
            self.trail
        );
        self.check(step, was_there, before);
    }

    fn give(&mut self, is_one: impl Fn(&Wait) -> bool) {
        for wait in self.state.waits_for().iter().filter(|it| is_one(it)) {
            self.world.give(&mut self.state, wait);
        }
    }

    /// Has the service do what is sent, and holds what that took against what was asked when it was pressed for.
    fn done(&mut self, wait: &Wait) -> Answer {
        let there = self.truth();
        let was = self.is_in();
        let answer = self.world.answer(&wait.request).unwrap();
        if there.is_some() && self.truth().is_none() {
            let pressed = self.pressed.as_ref().map(|it| self.named(it));
            assert_eq!(there, pressed, "{:?}", self.trail);
            self.is_ours = true;
            self.was = was;
        }
        answer
    }

    /// The context that what is to be deleted is in, or shows in, and what it is called.
    fn is_in(&self) -> Option<(ContextId, String)> {
        let truth = self.truth()?;
        let name = name_in(&truth)?;
        let parent = match self.of {
            Of::Item => context(SHARE),
            _ => {
                let held = self.world.store.contexts.find(&self.id().to_string());
                held.unwrap().parent?.parse().unwrap()
            }
        };
        Some((parent, name.to_owned()))
    }

    /// Whether the person has stayed where they were.
    fn has_stayed(&self) -> bool {
        let gone = [Step::Go, Step::Below, Step::Back];
        !self.trail.iter().any(|it| gone.contains(it))
    }

    fn other(&mut self, what: Theirs) -> Happening {
        self.count += 1;
        let (contexts, id) = (&self.world.store.contexts, self.id());
        let text = id.to_string();
        let put = |how| Happening::ContextPut {
            context: id,
            parent: contexts
                .find(&text)
                .unwrap()
                .parent
                .map(|it| it.parse().unwrap()),
            how,
        };
        if let Of::Item = self.of {
            let id = item(PLAIN);
            let placed = |place| Happening::Placed {
                item: id,
                context: context(place),
            };
            return match what {
                Theirs::Rename => {
                    let name = format!("named-{}", self.count);
                    let zulu = context(ZULU);
                    contexts.rename(&zulu.to_string(), &name).unwrap();
                    Happening::ContextPut {
                        context: zulu,
                        parent: Some(ContextId::ROOT),
                        how: Put::Renamed,
                    }
                }
                Theirs::Move => {
                    place(self.world, &[SHARE, ZULU, TOUR]);
                    placed(TOUR)
                }
                Theirs::Grow => {
                    place(self.world, &[SHARE]);
                    placed(ZULU)
                }
                _ => {
                    self.world.store.remove(&id.to_string());
                    Happening::ItemDeleted(id)
                }
            };
        }
        match what {
            Theirs::Rename => {
                let name = format!("named-{}", self.count);
                contexts.rename(&text, &name).unwrap();
                put(Put::Renamed)
            }
            Theirs::Move => {
                let to = if self.count.is_multiple_of(2) {
                    SHARE
                } else {
                    ZULU
                };
                let to = context(to).to_string();
                contexts.relocate(&text, &to, None).unwrap();
                put(Put::Moved)
            }
            Theirs::Grow => {
                let made = context(500 + self.count);
                contexts.put(held(made, id, &format!("made-{}", self.count)));
                Happening::ContextPut {
                    context: made,
                    parent: Some(id),
                    how: Put::Made,
                }
            }
            Theirs::Prune => {
                contexts.delete(&context(TAPES).to_string(), 0).unwrap();
                Happening::ContextDeleted(context(TAPES))
            }
            Theirs::Delete => {
                let below = contexts.subtree(&text).len() - 1;
                contexts.delete(&text, below as u64).unwrap();
                Happening::ContextDeleted(id)
            }
        }
    }

    /// All that the dialog shows of the delete: what it asks, and that the last one may have been done.
    fn shown(&self) -> Option<(String, Option<String>)> {
        let doubt = self.state.trouble().filter(|it| says_so(it));
        let asked = self.state.removal().map(ToString::to_string);
        asked.map(|asked| (asked, doubt))
    }

    fn check(&mut self, step: Step, was_there: bool, before: Option<(String, Option<String>)>) {
        let trail = &self.trail;
        let now = self.shown();
        // A press at once, by somebody who read what was shown before this step.
        if before.is_some() && now.is_some() && before != now {
            let mut copy = self.state.clone();
            let press = Self::press(&mut copy);
            assert!(press.is_err(), "{before:?} became {now:?}: {trail:?}");
        }
        // Who sees it is told what others changed of it.
        let asked = |it: &Option<(String, Option<String>)>| it.as_ref().map(|it| it.0.clone());
        let is_news = matches!(step, Step::Other(..)) && before.is_some() && now.is_some();
        if is_news && asked(&before) != asked(&now) {
            assert!(
                self.state.trouble().is_some(),
                "{before:?} became {now:?}: {trail:?}"
            );
        }
        // A message below it that wasn't sent is never passed over, whether or not its place is known just now.
        if let Some(removal) = self.state.removal()
            && trail.contains(&Step::Write)
        {
            let all = &self.world.store.contexts;
            let mut below = all.subtree(&self.id().to_string()).into_iter();
            let goes = below.any(|it| it.id == context(TAPES).to_string());
            assert!(!goes || removal.unsent().is_some(), "{trail:?}");
        }
        let told = self.state.take().told;
        // One that was gone before is said to be, and nothing that nobody knows is.
        let says_gone = told.iter().any(|it| it.ends_with(" was gone already."));
        if says_gone {
            assert_eq!((self.truth(), self.asked()), (None, None), "{trail:?}");
            let is_answered = matches!(step, Step::Answer | Step::Refuse);
            assert!(!self.is_ours && is_answered, "{trail:?}");
        }
        // After an answer that was lost nobody can say whose delete it was.
        let was_lost = trail.iter().any(|it| matches!(it, Step::Lose { .. }));
        if step == Step::Answer && !was_there && !was_lost && !self.is_ours {
            assert!(says_gone, "{told:?}: {trail:?}");
        }
        let says_deleted = told.iter().any(|it| it.starts_with("Deleted "));
        if says_deleted {
            assert_eq!(self.truth(), None, "{told:?}: {trail:?}");
            assert_eq!(self.asked(), None, "{trail:?}");
            self.is_unknown = false;
            // Whichever news came first, it is said by its name, and what it was in shows. Where it was moved again and that
            // wasn't read before it went, its name is the one that the dialog showed to the end.
            if let Some((parent, name)) = self.was.as_ref().filter(|_| self.has_stayed()) {
                let says = |name: &str| {
                    let deleted = format!("Deleted {name}");
                    told.iter().any(|it| it.starts_with(&deleted))
                };
                let shown = before.as_ref().and_then(|(asked, _)| name_in(asked));
                let mut since_read = trail
                    .iter()
                    .rev()
                    .skip(1)
                    .take_while(|it| **it != Step::Read);
                let was_moved = since_read.any(|it| matches!(it, Step::Other(Theirs::Move, _)));
                let shown = shown.filter(|it| was_moved && !says(name) && says(it));
                assert!(says(name) || shown.is_some(), "{told:?}: {trail:?}");
                let Location::Context(here) = self.state.location() else {
                    panic!("{:?}: {trail:?}", self.state.location());
                };
                if let Some((above, _)) = shown.and_then(|it| it.rsplit_once('/')) {
                    let path = self.world.store.contexts.path(&here.to_string()).unwrap();
                    let names: Vec<_> = path.iter().skip(1).map(|it| it.name.as_str()).collect();
                    assert_eq!(names.join("/"), above, "{trail:?}");
                } else {
                    assert_eq!(here, *parent, "{trail:?}");
                }
            }
        }
        // A dialog about something that is known to be gone says that, and offers only to close.
        if self.is_known_gone && self.asked().is_some() {
            let trouble = self.state.trouble().unwrap_or_default();
            assert!(trouble.contains(" is gone: "), "{trouble}: {trail:?}");
            let dialog = [InDialog::Close, InDialog::Confirm]
                .map(|it| self.state.control(&Focus::Dialog(it)).is_some());
            assert_eq!(dialog, [true, false], "{trail:?}");
        }
        // What is asked last is a new question, which says nothing of the one before.
        let trouble = self.state.trouble().is_some_and(|it| says_so(&it));
        let noticed = self.state.notices().iter().any(|(key, notice)| {
            let is_its =
                matches!(key, NoticeKey::Failed(it) if Target::of(it) == Some(self.target()));
            is_its && says_so(&notice.text)
        });
        if self.is_unknown {
            assert!(
                trouble || noticed,
                "nobody says that it isn't known: {trail:?}"
            );
        }
        // Where the news came first that it is gone, that it was done is said in place of that nobody knows.
        if matches!(step, Step::Lose { .. }) && !says_deleted {
            assert!(told.iter().any(|it| says_so(it)), "{told:?}: {trail:?}");
        }
    }

    /// Lets everything end, with the listening back after an outage, and looks at what is left.
    fn end(mut self) {
        if self.change().is_some() {
            self.does(Step::Answer);
        }
        let connected = mikoshi_domain::events::Heard::Connected { missed: true };
        let connected = mikoshi_state::request::Heard::Events(connected);
        let events = the_events(&self.state);
        hear(&mut self.state, &events, [connected]);
        self.world.settle(&mut self.state);
        let told = self.state.take().told;
        let is_told = told.iter().any(|it| it.starts_with("Deleted "));
        self.is_unknown &= !is_told;
        let (trail, truth) = (&self.trail, self.truth());
        if let Some(asked) = self.asked()
            && truth.is_some()
        {
            // The count is asked for by a delete alone.
            let names = |text: &str| text.split(" It has ").next().unwrap().to_owned();
            assert_eq!(
                names(&self.named(&asked)),
                names(&truth.clone().unwrap()),
                "{trail:?}"
            );
        }
        if is_told {
            assert_eq!(truth, None, "{trail:?}");
        }
        let is_there = match self.state.location() {
            Location::Context(id) => self.world.store.contexts.find(&id.to_string()).is_ok(),
            Location::Item { item, .. } => {
                let items = self.world.store.items();
                items.iter().any(|it| it.id == item.to_string())
            }
            _ => true,
        };
        if self.is_ours && !trail.contains(&Step::Back) {
            assert!(is_there, "{:?}: {trail:?}", self.state.location());
            assert!(!self.is_unknown || !self.was_here(), "{trail:?}");
        }
    }

    /// Whether what was to be deleted was what showed to the end, so that a read of it can say that it is gone.
    fn was_here(&self) -> bool {
        !self.trail.contains(&Step::Go)
    }
}

/// What a dialog that asks this would delete, by name.
fn name_in(asked: &str) -> Option<&str> {
    let (name, _) = asked.strip_prefix("Delete ")?.split_once('?')?;
    Some(name)
}

/// Whether a text says that nobody knows what became of a delete.
fn says_so(text: &str) -> bool {
    text.contains("may have been done")
}

/// Has the item in these contexts.
fn place(world: &World, places: &[u32]) {
    let id = item(PLAIN).to_string();
    let items = world.store.items();
    let mut held = items.into_iter().find(|it| it.id == id).unwrap();
    held.contexts = places.iter().map(|it| context(*it).to_string()).collect();
    world.store.put(held);
}

/// What was done before each walk.
fn beginnings() -> Vec<(Of, Vec<Step>)> {
    use Step::*;
    let lost = Lose { done: true };
    vec![
        (Of::Branch, vec![Begin]),
        (Of::Branch, vec![Begin, Press, Answer, Passes]),
        (Of::Branch, vec![Begin, Press, Answer, Passes, Press]),
        (Of::Branch, vec![Begin, Press, Answer, Passes, Press, lost]),
        (
            Of::Branch,
            vec![
                Begin,
                Press,
                Answer,
                Passes,
                Press,
                Lose { done: false },
                Close,
            ],
        ),
        (Of::Branch, vec![Write, Begin]),
        (
            Of::Branch,
            vec![Write, Begin, Press, Answer, Passes, Press, lost],
        ),
        (Of::Leaf, vec![Begin, Press]),
        (Of::Leaf, vec![Begin, Press, Lose { done: false }]),
        (Of::Item, vec![Begin, Read, Passes, Press]),
        (Of::Item, vec![Begin, Read, Passes, Press, lost]),
    ]
}

/// Goes on from `steps` by every order of `depth` more, and says how many orders those were.
fn walk(world: &mut World, of: Of, steps: &[Step], depth: usize) -> usize {
    let mut life = Life::new(world, of);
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
        count += walk(world, of, &steps, depth - 1);
    }
    count
}

/// Walks every order from the beginnings of one kind.
fn walk_all(of: Of) {
    let mut world = World::new();
    let mut count = 0;
    for (_, steps) in beginnings().iter().filter(|(its, _)| *its == of) {
        count += walk(&mut world, of, steps, 3);
    }
    assert!(count > 500, "only {count} were walked");
}

#[test]
fn no_context_with_others_below_is_deleted_unseen_or_unasked() {
    walk_all(Of::Branch);
}

#[test]
fn no_context_alone_is_deleted_unseen_or_unasked() {
    walk_all(Of::Leaf);
}

#[test]
fn no_item_is_deleted_unseen_or_unasked() {
    walk_all(Of::Item);
}

#[test]
fn nothing_is_deleted_unseen_or_unasked_in_a_long_walk() {
    let world = RefCell::new(World::new());
    let beginnings = beginnings();
    walks(400, beginnings.len(), 80, |beginning, draws| {
        let mut world = world.borrow_mut();
        let (of, steps) = &beginnings[beginning];
        let mut life = Life::new(&mut world, *of);
        for step in steps {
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

/// Others move it away and back while its delete is on its way, whose answer is lost. It went as it was pressed for. The person
/// is told of it by the name that the dialog showed last, for the last move wasn't read. A long walk found it.
#[test]
fn what_was_moved_twice_as_it_went_is_told_by_the_name_that_showed() {
    use Step::*;
    let mut world = World::new();
    let mut life = Life::new(&mut world, Of::Branch);
    for step in [Begin, Press, Answer, Passes, Press] {
        life.does(step);
    }
    let steps = [
        Other(Theirs::Move, false),
        Lose { done: false },
        Other(Theirs::Prune, false),
        Passes,
        Other(Theirs::Grow, false),
        Press,
        Read,
        Other(Theirs::Move, true),
        Lose { done: true },
        Read,
    ];
    for step in steps {
        life.does(step);
    }
    life.end();
}

/// Where the way down to a chat was let go of, nobody here can say whether what was written in it and not sent goes with
/// a context, and the dialog says that, rather than nothing.
#[test]
fn a_message_in_a_context_whose_place_is_not_known_may_go_too() {
    let world = World::new();
    let mut state = State::new(Start {
        location: Location::read(&format!("{}/chat", at(TAPES))),
        ..Start::in_zone(Zone::UTC)
    });
    // The tree's rows can't be read, so the way down is known only while the chat shows.
    let no_rows = |request: &Request| match request {
        Request::Children(..) => Some(request.failed(silence())),
        _ => world.answer(request),
    };
    state.settle_with(no_rows);
    let write = Command::Write(Field::Message, "What is in them?".to_owned());
    for (deleted, says) in [(TAPES, "goes with it"), (PSYOPS, "It goes too if")] {
        for command in [
            write.clone(),
            Command::Open(Location::Context(context(deleted))),
            Command::Begin(Task::DeleteContext),
        ] {
            if !matches!(command, Command::Write(..)) || deleted == TAPES {
                assert_eq!(state.run(command), Ok(()));
                state.settle_with(no_rows);
            }
        }
        let asked = state.removal().unwrap().to_string();
        assert!(asked.contains(says), "{asked}");
        assert_eq!(state.run(Command::Close), Ok(()));
    }
}

/// The open dialog calls a context that loses the item what another client has just called it, and says that it changed.
#[test]
fn a_dialog_calls_what_loses_the_item_by_its_name_of_now() {
    let mut world = World::new();
    let mut life = Life::new(&mut world, Of::Item);
    for step in [Step::Begin, Step::Read, Step::Passes] {
        life.does(step);
    }
    let before = life.asked().unwrap();
    assert!(!before.contains("named-1"), "{before}");
    life.does(Step::Other(Theirs::Rename, true));
    life.does(Step::Read);
    let now = life.asked().unwrap();
    assert!(now.contains("named-1"), "{now}");
    assert!(life.state.trouble().is_some());
}

/// One that is moved away and back while its delete is on its way, of which only the first is read by then, leaves the
/// person at what the delete had it in, whichever comes first.
#[test]
fn a_context_moved_and_back_as_it_is_deleted_leaves_the_one_the_delete_was_for() {
    for last in [Step::Answer, Step::Tells] {
        let mut world = World::new();
        let mut life = Life::new(&mut world, Of::Branch);
        for step in [
            Step::Begin,
            Step::Press,
            // How many go with it has to be confirmed first.
            Step::Answer,
            Step::Passes,
            Step::Press,
            Step::Other(Theirs::Move, true),
            Step::Read,
            Step::Other(Theirs::Move, true),
            last,
        ] {
            life.does(step);
        }
        let (parent, _) = life.was.clone().unwrap();
        assert_eq!(life.state.location(), Location::Context(parent), "{last:?}");
    }
}

/// A context that another client moved unheard, and that is deleted from where the dialog then has it, leaves the person at
/// what it was in last, whichever comes first, the answer or the news. The walks hold where they are, by name.
#[test]
fn a_context_that_was_moved_before_its_delete_leaves_the_one_it_was_in_last() {
    for last in [Step::Answer, Step::Tells] {
        let mut world = World::new();
        let mut life = Life::new(&mut world, Of::Leaf);
        for step in [
            Step::Begin,
            Step::Press,
            Step::Other(Theirs::Move, false),
            Step::Answer,
            Step::Passes,
            // Where it is now isn't read yet, so nothing can be deleted.
            Step::Press,
            Step::Answer,
            Step::Read,
            Step::Passes,
            Step::Press,
            last,
        ] {
            life.does(step);
        }
        let (parent, _) = life.was.clone().unwrap();
        assert_eq!(life.state.location(), Location::Context(parent), "{last:?}");
    }
}

/// The dialog that asks about a delete again, once the one that sent it is closed, says at once that it may have been done.
#[test]
fn a_dialog_opened_again_says_that_the_delete_may_have_been_done() {
    let mut world = World::new();
    let mut life = Life::new(&mut world, Of::Leaf);
    for step in [Step::Begin, Step::Press, Step::Lose { done: false }] {
        life.does(step);
    }
    let said = life.state.trouble().unwrap();
    assert!(says_so(&said), "{said}");
    life.does(Step::Close);
    life.does(Step::Begin);
    assert_eq!(life.state.trouble(), Some(said));
}

/// Of a rename and a move that change nothing, as one that is sent again after its answer was lost and it was done, a person
/// hears that it is so already, and not that it was moved.
#[test]
fn a_change_that_changes_nothing_says_that_it_is_so_already() {
    let world = World::new();
    let mut state = world.open(&at(TOUR));
    let there = Move {
        parent: ContextId::ROOT,
        name: None,
    };
    for (change, told) in [
        (
            Change::RenameContext(context(TOUR), name("tour")),
            "It is called tour already.",
        ),
        (
            Change::MoveContext(context(TOUR), there),
            "tour is there already.",
        ),
    ] {
        world.run(&mut state, Command::Change(change));
        assert_eq!(state.told(), [told]);
    }
}

/// After a rename or a move whose answer was lost the context is read, and a person is told what became of it: in the
/// dialog, which closes where it was done, or by the notice once that is closed, and also where it is done only later.
#[test]
fn a_rename_or_a_move_whose_answer_was_lost_is_read_and_told() {
    for is_move in [false, true] {
        for (done, closes) in [(true, false), (true, true), (false, false), (false, true)] {
            let case = format!("moves: {is_move}, done: {done}, closed: {closes}");
            let world = World::new();
            let mut state = world.open(&at(TOUR));
            let (task, fill, did, not) = if is_move {
                (
                    Task::MoveContext,
                    Command::ChooseParent(context(SHARE)),
                    "Moved tour.",
                    "wasn't moved. You can try again.",
                )
            } else {
                (
                    Task::RenameContext,
                    Command::Write(Field::Name, "tours".to_owned()),
                    "Renamed tour to tours.",
                    "it is called tour, so it wasn't renamed. You can try again.",
                )
            };
            world.run(&mut state, Command::Begin(task));
            world.run(&mut state, fill);
            Life::press(&mut state).unwrap();
            if closes {
                assert_eq!(state.run(Command::Close), Ok(()));
            }
            let wait = state.waits_for().into_iter().find(is_change).unwrap();
            if done {
                world.answer(&wait.request).unwrap();
            }
            state.answer(&wait, wait.request.failed(silence()));
            assert!(state.told().iter().any(|it| says_so(it)), "{case}");
            world.settle(&mut state);
            let told = state.told();
            let mut notices = state.notices().iter().map(|(_, it)| it.text.clone());
            if done {
                assert_eq!(told, [did], "{case}");
                assert_eq!((state.dialog(), notices.next()), (None, None), "{case}");
                assert_eq!(state.check(&Command::Undo), Ok(()), "{case}");
                continue;
            }
            assert!(told.iter().any(|it| it.ends_with(not)), "{told:?}: {case}");
            assert!(notices.any(|it| it.ends_with(not)), "{case}");
            let trouble = state.trouble();
            assert_eq!(
                trouble.is_some_and(|it| it.ends_with(not)),
                !closes,
                "{case}"
            );
            // The service does it after all, late.
            drop(notices);
            world.answer(&wait.request).unwrap();
            let events = the_events(&state);
            let put = Happening::ContextPut {
                context: context(TOUR),
                parent: Some(ContextId::ROOT),
                how: if is_move { Put::Moved } else { Put::Renamed },
            };
            hear(&mut state, &events, [happened(put)]);
            world.settle(&mut state);
            assert_eq!(state.told(), [did], "{case}");
            assert!(
                state.dialog().is_none() && state.notices().is_empty(),
                "{case}"
            );
        }
    }
}

/// After a create whose answer was lost, a context by that name where it was to be is said to be maybe the one just made:
/// as the tree is read, and where a second try is refused for the name.
#[test]
fn a_create_whose_answer_was_lost_says_what_may_be_the_one_it_made() {
    for (done, reads) in [(true, true), (true, false), (false, true)] {
        let world = World::new();
        let mut state = world.open(&at(TOUR));
        world.run(&mut state, Command::Begin(Task::CreateContext));
        world.run(&mut state, Command::Write(Field::Name, "newly".to_owned()));
        Life::press(&mut state).unwrap();
        let wait = state.waits_for().into_iter().find(is_change).unwrap();
        if done {
            world.answer(&wait.request).unwrap();
        }
        state.answer(&wait, wait.request.failed(silence()));
        if reads {
            world.settle(&mut state);
        } else {
            Life::press(&mut state).unwrap();
            let again = state.waits_for().into_iter().find(is_change).unwrap();
            world.give(&mut state, &again);
        }
        let trouble = state.trouble().unwrap();
        let made = "there is a context called newly there now. It may be the one just made.";
        assert_eq!(trouble.ends_with(made), done, "{trouble}");
        assert_eq!(says_so(&trouble), !done, "{trouble}");
        if !done {
            Life::press(&mut state).unwrap();
            world.settle(&mut state);
            assert_eq!(state.told().last().unwrap(), "Created newly.");
            assert!(state.notices().is_empty());
        }
    }
}

/// A dialog about a context that another client has deleted says so, whatever it was to do, and offers only to close.
#[test]
fn a_dialog_about_a_context_that_is_gone_offers_only_to_close() {
    let tasks = [
        Task::CreateContext,
        Task::RenameContext,
        Task::MoveContext,
        Task::DeleteContext,
    ];
    for task in tasks {
        let world = World::new();
        let mut state = world.open(&at(TOUR));
        world.run(&mut state, Command::Begin(task));
        world
            .store
            .contexts
            .delete(&context(TOUR).to_string(), 0)
            .unwrap();
        let events = the_events(&state);
        hear(
            &mut state,
            &events,
            [happened(Happening::ContextDeleted(context(TOUR)))],
        );
        world.settle(&mut state);
        let gone = "tour is gone: it was deleted.";
        assert_eq!(state.trouble().as_deref(), Some(gone), "{task:?}");
        assert_eq!(state.told(), [gone], "{task:?}");
        let controls = state.controls();
        let mut offered = controls.iter().filter(|it| matches!(it, Focus::Dialog(_)));
        assert_eq!(
            offered.next(),
            Some(&Focus::Dialog(InDialog::Top)),
            "{task:?}"
        );
        assert_eq!(
            offered.next(),
            Some(&Focus::Dialog(InDialog::Close)),
            "{task:?}"
        );
        assert_eq!(offered.next(), None, "{task:?}");
        assert_eq!(state.run(Command::Close), Ok(()));
    }
}
