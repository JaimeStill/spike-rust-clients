//! No decision reaches the service that the person didn't make on that very call, none is sent twice without a word, and
//! what became of one is never said without being known, whatever comes when.
//!
//! A made-up service holds a session with two calls that wait, one of them a sub-agent's. Every order of three steps from
//! each of ten beginnings is walked, and 1,500 walks of 60 steps go on from those at random, each of which ends with the
//! person deciding once more. The stress tests go a step deeper, and walk 20,000 of 90. A walk that fails is walked
//! again with fewer steps, and the shortest one names its steps.
//!
//! The steps are what a person does (tick always, write a note, approve or deny, which the last time sends them all, say something, stop, dismiss, read again, go elsewhere and
//! back, start the client anew), what becomes of what they sent (it arrives, is refused, or gets no answer, whether it
//! arrived or not), what the answer does until it ends, fails or breaks off, what is read (as it is, as it was, or not at
//! all), what the client hears or misses of it, and what another window does to the calls.
//!
//! After each step it holds that
//!
//! - nothing goes without a press that said it would send all of this: the last of the calls to be decided says so, and what
//!   goes then is what it named. A press that only keeps a choice says that, and sends nothing, whatever goes or comes since;
//! - what is sent is what the person chose, on each call that shows, and the service takes each for the very call that it was
//!   chosen on, for always only with the rule that was said before;
//! - there is always a press left that sends them: where all are chosen and none is on its way, as after a refusal or where
//!   the one still open went, the choice made last is asked again, and the others stay;
//! - nothing goes again while nobody knows whether it arrived, which only a read, or the person, ends;
//! - a choice stays until the service has it, or there is a word that says how many went and which may have arrived;
//! - the press that sends them reads the calls first, whatever the client hears, and the decisions go only as that read shows them, or
//!   stay with a word, as they do where that read takes longer than ten seconds. The next press then goes by that same
//!   read, so a person who goes on pressing gets there, however long each read takes;
//! - none goes under another agent than its call showed as the person pressed;
//! - a call is said to be of the agent that made it, or of nobody known, but while the session is being read, which isn't
//!   looked at;
//! - a press that was meant for what showed before does nothing.
//!
//! The service decides as Mikoshi's `matchDecisions` and `Resume` do (domain/chat/interactions.go at ce3a365): by the name
//! that the model gave a call, one decision for all that wait by it, and none at all unless every one is decided. It is
//! simpler where that shows nothing else, and goes further where the client must hold all the same: a lease is held or not, and has no time; an answer keeps all it decided in one
//! turn, where Mikoshi keeps a sub-agent's as that goes on; a sub-agent that ended may ask again; a call can
//! change; and what another window decides is kept at once.
//!
//! What the client can't prevent, the walk lets go and counts: a call that came by the name of one that was decided, or
//! took its place, between that read and the decisions' arrival (S12 in context/mikoshi.md). Either its event was still to
//! come, or none comes, as where a sub-agent asks again (S18). One of a new name can't be approved so: the service refuses decisions that
//! leave a call out. Of what changed before that read nothing is let go, whether the client heard anything or not.
//!
//! What it leaves out:
//!
//! - **a call of the main agent that has the name of a sub-agent's, waiting or decided.** The service names a sub-agent's call by the
//!   call that started it, a `/`, and its own name (`childCall` in domain/chat/database.go), so a model would have to copy that. The
//!   app doesn't stand it: until the next reads it can say that the main agent asks where a sub-agent does, or the reverse, and
//!   an approval chosen under the wrong name stays (issue 170). So this walk is no proof of whose call it is there;
//! - one call that goes while the others wait: the service decides them all or none (`matchDecisions`);
//! - whether a call that was approved ran before its answer was cut off, which no read tells, so the words for a decision
//!   that seems not to have arrived say that it may have;
//! - how often a session is looked at before it is said that the decisions seem not to have arrived (`decisions` has that);
//! - that a restart forgets what was chosen and what isn't known;
//! - calls that can't be read, contexts and rules that change or can't be read, sub-agents that start others, and a
//!   sub-agent that works beside calls that wait;
//! - two things that the service tells of a sub-agent and this one doesn't: the `tool_call` of a new call, before it asks for it, and
//!   that the sub-agent has ended (`subagent_finished`);
//! - that a chat which doesn't show and still owes a read isn't read until the person comes back. The walk takes that read for one
//!   that came, and fails by that on some seeds, 20270102 among them. The app is right there (issue 434);
//! - an event of an answer that is lost by itself: an answer is heard to a point, and not after it;
//! - the words of a message, which `kept` follows.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use mikoshi_domain::chat::answer::{Ending, Reason, Update};
use mikoshi_domain::chat::{Decided, Decision, Pending};
use mikoshi_domain::events::{self, Happening, Put};
use mikoshi_domain::id::{ContextId, SubagentId};
use mikoshi_domain::time::Zone;
use mikoshi_fixture::answers::SHARE as IN;
use mikoshi_fixture::chat::{
    Held, answered, asked, called, child, child_transcript, launched, numbered, pending, queued,
    returned, transcript, turn,
};
use mikoshi_state::command::{Choice, Command, Field, NoticeKey, Refusal};
use mikoshi_state::decisions::{Again, Chosen};
use mikoshi_state::focus::{Focus, InView, KEPT, SENDS_ALL};
use mikoshi_state::kit::controls::Kind;
use mikoshi_state::location::Location;
use mikoshi_state::request::{Answer, Heard, Listen, Request, Source, Trouble, Wait};
use mikoshi_state::state::{Start, State};
use mikoshi_state::view::View;

use crate::support::chat::{
    agent, chat_path, ended, happened, hear, here, message, parse, paused, plain, posts,
    the_events, took, waiting, waits,
};
use crate::support::walk::{Draw, walks};
use crate::support::{Frame, PSYOPS, ROOT, SHARE, TOUR, World, context, gave_up, refusal, silence};

/// Whether it is for the end of the time that decisions are held for.
fn is_hold(wait: &Wait) -> bool {
    wait.request == Request::Pause(Duration::from_secs(10))
}

/// Whether it says that what the person has just sent didn't go.
fn says_it_did_not_go(trouble: &Trouble) -> bool {
    let is_beside_another =
        |before: &Trouble| matches!(before, Trouble::DecidedUnclear { .. } | Trouble::NotDecided);
    match trouble {
        Trouble::AlwaysOtherwise { before, .. } => {
            !before.as_deref().is_some_and(is_beside_another)
        }
        other => !is_beside_another(other),
    }
}

/// The main agent, or the sub-agent.
type Agent = Option<SubagentId>;

/// Something that happens next.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    /// The person presses this on one of the calls that show, by its place.
    Press(usize, Press),
    /// They say something beside the calls, which waits its turn or denies them all.
    Say {
        interrupts: bool,
    },
    /// They stop what is under way. What had no answer yet had arrived, or not.
    Stop {
        arrived: bool,
    },
    /// They want to know no more of what isn't known.
    Dismiss,
    /// They read the session again.
    Reload,
    Go(Place),
    /// The client ends, and another begins where it was. What had no answer yet had arrived, or not.
    Restart {
        arrived: bool,
    },
    /// What is on its way arrives, and the service answers it as it does.
    Arrive,
    /// The service refuses it for a reason of its own, and does nothing.
    Refuse,
    /// Its answer is lost, whether it arrived or not.
    Lose {
        arrived: bool,
    },
    /// The answer runs what was approved, which says nothing of what is kept.
    Run,
    /// The service keeps the decisions, with what came of them.
    Keep,
    /// The answer comes to its end, or stops at another call.
    End,
    Ask(Next),
    Fail,
    /// Its connection breaks.
    Break,
    /// The service notices that nobody listens, and had kept the decisions by then, or not.
    Notice {
        keeps: bool,
    },
    /// Something of the session is read, as it is now, or as it was when that was asked for, or can't be.
    Read,
    ReadOld,
    Miss,
    /// The client hears what happened since it last heard.
    Tell,
    /// It misses that, and is told that it missed something.
    Gap,
    /// The connection that events come by is lost, which the client is told of; what listens to it breaks down; and it
    /// connects again.
    Cut,
    Deafen,
    Connect,
    /// The time is over in which the decisions that were sent may still go.
    Late,
    /// Another window, or whatever else changes what waits.
    Theirs(Theirs),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Press {
    Approve,
    Deny,
    Always,
    Note,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Place {
    Main,
    Side,
    Elsewhere,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Theirs {
    /// It decides them all.
    Decide,
    /// It does, and the next call waits at once.
    Next(Next),
    /// The first call is another by the same id and name.
    Swap,
    /// Another call of the main agent comes, by the name of its first.
    Twin,
    /// The sub-agent works over another context.
    Move,
    /// The context that both are beneath, or may be, is called something else, or what it was called before.
    Rename,
    /// It asks once more, of which the service tells nobody. The call has the name of one that may wait already, or its own.
    Ask { same: bool },
}

/// The call that is made next.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Next {
    /// Whether it has the name of the first that its agent made, and not its own.
    same: bool,
    /// Whether the sub-agent makes it.
    side: bool,
}

/// Every one there is.
const NEXT: [Next; 4] = [
    Next {
        same: false,
        side: false,
    },
    Next {
        same: true,
        side: false,
    },
    Next {
        same: false,
        side: true,
    },
    Next {
        same: true,
        side: true,
    },
];

/// What was answered where that context was called so.
type Known = (&'static str, Request, Answer);

thread_local! {
    /// What the rest of the world answers, which changes by nothing but what a context is called.
    static WORLD: RefCell<(World, Vec<Known>)> = RefCell::new((World::new(), Vec::new()));
    /// How often the service took a decision for a call that the person hadn't chosen on, since nobody had told the client.
    static BLIND: Cell<usize> = const { Cell::new(0) };
    /// How often decisions went with nothing that the client hadn't heard of, and how often while it heard nothing.
    static SURE: Cell<usize> = const { Cell::new(0) };
    static DEAF: Cell<usize> = const { Cell::new(0) };
    /// An excuse and no good sign: of those, the ones where the client heard everything, and the service told nobody (S18).
    static QUIET: Cell<usize> = const { Cell::new(0) };
    /// An excuse and no good sign: how often a walk's end was refused once, as the calls had changed after the read that counted, and
    /// the client heard nothing.
    static LATE: Cell<usize> = const { Cell::new(0) };
    /// How often decisions were sent.
    static SENT: Cell<usize> = const { Cell::new(0) };
}

/// A call at the service.
#[derive(Clone, Debug, PartialEq)]
struct Call {
    json: String,
    ask: Pending,
    by: Agent,
}

/// The session at the service.
#[derive(Clone, Debug)]
struct Home {
    /// Each agent's turns, by the items of each.
    main: Vec<Vec<String>>,
    side: Vec<Vec<String>>,
    /// What the sub-agent works over.
    target: ContextId,
    /// What the context is called that the main agent's is in.
    share: &'static str,
    calls: Vec<Call>,
    queued: Vec<(u32, String)>,
}

/// An answer under way.
#[derive(Clone, Debug)]
struct Run {
    /// Who hears it. Nobody does once it was cut off, which the service has still to notice.
    listen: Option<Listen>,
    /// What it decides, until that is kept.
    does: Vec<(Call, Decision)>,
    says: Option<(u32, String)>,
    /// Whether the person's decisions started it, and not a message.
    is_theirs: bool,
    /// Whether it told what came of the main agent's calls, which it does once.
    has_run: bool,
}

/// A choice as the person made it.
#[derive(Clone, Debug, PartialEq)]
struct Made {
    ask: Pending,
    chosen: Chosen,
    /// What they were told that always adds, as they ticked it.
    adds: Option<[String; 2]>,
    /// How old the reading was that they ticked it on, the session's or its sub-agents', which are read after it.
    ticked: u32,
    /// Whether it was sent, and nobody has said since that the service refused it.
    may_have_arrived: bool,
    /// The same of an earlier time that it was sent.
    may_have_before: bool,
    /// Whether they were told since that it may be sent again.
    is_cleared: bool,
    /// When they approved or denied it last, and whether that press sent them all.
    at: u32,
    sent_all: bool,
}

impl Made {
    /// It is to be decided once more.
    fn ask_again(&mut self, why: Again) {
        self.chosen.approves = None;
        self.chosen.again = Some(why);
        self.sent_all = false;
    }
}

/// Whether the client hears what happens.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Ears {
    /// Not yet.
    Waiting,
    Open,
    Lost,
    Ended,
}

/// The client, and the service it can't see into.
#[derive(Clone)]
struct Life {
    state: State,
    home: Rc<Home>,
    run: Option<Run>,
    made: Vec<Made>,
    /// The reads of the session that are under way, each with when it was asked for and what there was then.
    asked: Vec<(Wait, u32, Rc<Home>)>,
    /// What happened that the client hasn't heard of.
    news: Vec<Happening>,
    ears: Ears,
    /// When they pressed what sends them all, until that went, or was kept back.
    pressed: Option<u32>,
    /// What that press said that it sends.
    said: Option<Vec<Decided>>,
    /// When the first of the presses came that a read goes on for, or came just now, which took longer than they are held.
    slow: Option<u32>,
    /// Whose each call showed to be as they did.
    under: Vec<(Pending, Option<Agent>)>,
    /// When something last changed that no event tells of.
    quiet: u32,
    /// When it was last told that what waits may have changed, until a read that was asked for since says what does.
    told: Option<u32>,
    now: u32,
    /// When what shows of the calls was so at the service.
    read: u32,
    /// The same of the turns of its sub-agents.
    read_beside: u32,
    /// When what waits last changed, and when the last decisions were sent.
    changed: u32,
    sent: u32,
    /// Whether something had changed as they went that the client couldn't know of.
    was_untold: bool,
    /// When what a context is called last changed, whether the client has still to be told of that, and whether it had as they
    /// went. The calls are read again before they go, and what contexts are called is read only as an event tells of it.
    renamed: u32,
    /// When the client last read a name, once one had changed.
    named: u32,
    is_unnamed: bool,
    was_unnamed: bool,
    /// What `share` was called in the last answer to what each context is called, as it is now and as it was when they went. The
    /// client reads each by itself, so one can be older than another.
    heard: Vec<(ContextId, &'static str)>,
    had_heard: Vec<(ContextId, &'static str)>,
    next: u32,
    /// Which of the [`ENDINGS`] it comes to: with an even one the client hears, and from the third on the way is slow.
    ending: usize,
    trail: Vec<Step>,
}

/// Fails the walk, with the way there.
macro_rules! hold {
    ($life:expr, $holds:expr, $($said:tt)+) => {
        assert!($holds, "{}: ending {}, {:?}", format!($($said)+), $life.ending, $life.trail)
    };
}

fn call(id: u32, name: &str, tool: &str, arguments: &str, by: Agent) -> Call {
    let json = pending(&numbered(id), name, tool, arguments);
    let ask = parse(&json);
    Call { json, ask, by }
}

/// The call that starts a sub-agent over `target`, as the main agent made it.
fn starts(target: u32) -> Call {
    let given = format!(
        r#"{{"target":"{}","instruction":"survey"}}"#,
        context(target)
    );
    call(31, MAIN, "start_subagent", &given, None)
}

/// The names that the models gave their calls.
const MAIN: &str = "call-6";
const SIDE: &str = "call-5/c1";

/// What a sub-agent called a call of its own, which the service puts the call before that started it.
fn own_name(name: &str) -> &str {
    name.strip_prefix("call-5/").unwrap()
}

/// The path of a context, where that one is called `share`.
fn path_of(of: ContextId, share: &str) -> String {
    match of {
        _ if of == context(SHARE) => share.to_owned(),
        _ if of == context(TOUR) => "tour".to_owned(),
        _ if of == context(PSYOPS) => format!("{share}/psyops"),
        _ => panic!("{of:?}"),
    }
}

impl Home {
    /// What it was called before, or is next.
    fn other_share(&self) -> &'static str {
        match self.share {
            "share" => "shared",
            _ => "share",
        }
    }

    fn new() -> Self {
        let tour = context(TOUR);
        let main = vec![
            asked("Hello?"),
            called("call-5", "start_subagent", "{}"),
            called(MAIN, "start_subagent", "{}"),
            returned(
                "call-5",
                &launched(&paused().to_string(), &tour.to_string()),
            ),
        ];
        let side = vec![asked("survey"), called("c1", "list", "{}")];
        Self {
            main: vec![main],
            side: vec![side],
            target: tour,
            share: "share",
            calls: vec![starts(SHARE), call(32, SIDE, "list", "{}", Some(paused()))],
            queued: Vec::new(),
        }
    }

    fn child(&self) -> String {
        let waits = self.calls.iter().any(|it| it.by.is_some());
        let status = if waits { "paused" } else { "finished" };
        let target = self.target.to_string();
        child(&paused().to_string(), "call-5", &target, status)
    }

    fn turns(items: &[Vec<String>]) -> Vec<String> {
        let numbered = (1..).zip(items);
        numbered.map(|(seq, items)| turn(seq, items)).collect()
    }

    fn answer(&self, request: &Request) -> Answer {
        match request {
            Request::Session(_, id) => {
                let queued_as = |(id, text): &(u32, String)| queued(&numbered(*id), text);
                let held = Held {
                    turns: Self::turns(&self.main),
                    queued: self.queued.iter().map(queued_as).collect(),
                    pending: self.calls.iter().map(|it| it.json.clone()).collect(),
                    children: vec![self.child()],
                };
                let read = transcript(&id.to_string(), &held);
                let read = read.replace(IN, &context(PSYOPS).to_string());
                Answer::Session(Box::new(Ok(parse(&read))))
            }
            Request::Subagent(..) => {
                let read = child_transcript(&self.child(), &Self::turns(&self.side));
                Answer::Subagent(Box::new(Ok(parse(&read))))
            }
            other => panic!("{other:?}"),
        }
    }

    /// What the service makes of decisions, as `matchDecisions` and `Resume` in its domain/chat/interactions.go do.
    fn matched(&self, decided: &[Decided]) -> Result<Vec<(Call, Decision)>, &'static str> {
        if self.calls.is_empty() {
            return Err("the session holds no call awaiting a decision");
        }
        let names = |it: &Decided, call: &Call| it.call == call.ask.call.id;
        let is_twice = (1..)
            .zip(decided)
            .any(|(next, it)| decided[next..].iter().any(|other| other.call == it.call));
        let waits = |it: &Decided| self.calls.iter().any(|call| names(it, call));
        if is_twice || !decided.iter().all(waits) {
            return Err("a call is decided twice, or is not pending");
        }
        let calls = self.calls.iter().map(|call| {
            let own = decided.iter().find(|it| names(it, call));
            let own = own.ok_or("a call is undecided")?;
            Ok((call.clone(), own.decision.clone()))
        });
        calls.collect()
    }

    /// The calls get their results, and wait no more.
    fn decide(&mut self) {
        let calls = std::mem::take(&mut self.calls);
        let mut mine = Vec::new();
        for call in calls {
            let name = call.ask.call.id.as_str();
            match call.by {
                None => mine.push(returned(name, "{}")),
                Some(_) => self
                    .side
                    .push(vec![returned(own_name(name), "[]"), answered("Done.")]),
            }
        }
        if !mine.is_empty() {
            self.main.push(mine);
        }
    }

    fn ask(&mut self, call: Call) {
        let own = &call.ask.call;
        match call.by {
            None => {
                let made = called(own.id.as_str(), &own.name, &own.arguments);
                self.main.push(vec![made]);
            }
            Some(_) => self.side.push(vec![called(
                own_name(own.id.as_str()),
                &own.name,
                &own.arguments,
            )]),
        }
        self.calls.push(call);
        self.calls.sort_by_key(|it| it.by.is_some());
    }
}

impl Life {
    fn new() -> Self {
        Self::with(Home::new())
    }

    fn with(home: Home) -> Self {
        let mut life = Self {
            state: started(),
            home: Rc::new(home),
            run: None,
            made: Vec::new(),
            asked: Vec::new(),
            news: Vec::new(),
            ears: Ears::Waiting,
            pressed: None,
            said: None,
            slow: None,
            under: Vec::new(),
            quiet: 0,
            told: None,
            now: 1,
            read: 0,
            read_beside: 0,
            changed: 0,
            sent: 0,
            was_untold: false,
            renamed: 0,
            named: 0,
            is_unnamed: false,
            was_unnamed: false,
            heard: Vec::new(),
            had_heard: Vec::new(),
            next: 100,
            ending: 0,
            trail: Vec::new(),
        };
        life.settle();
        life.happens(Step::Connect);
        life.settle();
        life.trail.clear();
        life.state.events();
        life
    }

    fn after(mut self, steps: &[Step]) -> Self {
        for step in steps {
            self.does(*step);
            if matches!(step, Step::Press(..)) && self.pressed.is_some() {
                self.settle();
            }
        }
        self
    }

    fn number(&mut self) -> u32 {
        self.next += 1;
        self.next
    }

    /// What waits as the client has it.
    fn shown(&self) -> Vec<Pending> {
        let chat = self.state.chat(waiting());
        let thread = chat.and_then(|chat| chat.thread().shown());
        thread.map_or(Vec::new(), |it| it.asks().cloned().collect())
    }

    /// The same with what is chosen on each.
    fn chosen(&self) -> Vec<(Pending, Chosen)> {
        let Some(chat) = self.state.chat(waiting()) else {
            return Vec::new();
        };
        let asks = self.shown().into_iter();
        let each = asks.map(|ask| {
            let chosen = chat.chosen(chat.number(&ask).unwrap());
            (ask, chosen)
        });
        each.collect()
    }

    fn place(&self) -> Place {
        match self.state.view() {
            View::Session(view) if view.session == waiting() => match view.agent {
                None => Place::Main,
                Some(_) => Place::Side,
            },
            _ => Place::Elsewhere,
        }
    }

    /// The calls that can be chosen on where the person is.
    fn offered(&self) -> Vec<Pending> {
        let Some(chat) = self.state.shown_chat().filter(|it| it.id() == waiting()) else {
            return Vec::new();
        };
        let is_there = |ask: &Pending| {
            let verdict = InView::Approve(chat.number(ask).unwrap());
            self.state.control(&Focus::View(verdict)).is_some()
        };
        self.shown().into_iter().filter(is_there).collect()
    }

    /// What a press on a call does now, where there is something to press.
    fn press(&self, ask: &Pending, press: Press) -> Option<Result<Command, Refusal>> {
        let call = self.state.chat(waiting())?.number(ask)?;
        let control = |of| self.state.control(&Focus::View(of));
        match press {
            Press::Approve | Press::Deny => {
                let button = match press {
                    Press::Approve => InView::Approve(call),
                    _ => InView::Deny(call),
                };
                control(button)?.kind.click().cloned()
            }
            Press::Always => match control(InView::Always(call))?.kind {
                Kind::Check { toggle, .. } => Some(toggle),
                other => panic!("{other:?}"),
            },
            Press::Note => {
                // Once there is room for it.
                control(InView::Note(call)).or_else(|| control(InView::AddNote(call)))?;
                let write = Command::Write(Field::Note(call), "no".to_owned());
                Some(self.state.check(&write).map(|()| write))
            }
        }
    }

    /// Whether this is a press that sends them all.
    fn sends(&self, step: &Step) -> bool {
        let Step::Press(place, press) = step else {
            return false;
        };
        let ask = &self.offered()[*place];
        matches!(self.press(ask, *press), Some(Ok(Command::Decide(..))))
    }

    /// What the person has chosen on the calls that show, with this one `too`, or nothing while one is still open or can't be
    /// chosen on.
    fn all_with(&self, too: Option<(&Pending, bool)>) -> Option<Vec<Decided>> {
        if !self.state.chat(waiting())?.takes_all_choices() {
            return None;
        }
        let shown = self.shown().into_iter();
        let each = shown.map(|ask| {
            let own = self.made.iter().find(|it| it.ask == ask);
            let mut chosen = own.map(|it| it.chosen.clone()).unwrap_or_default();
            if let Some((_, approves)) = too.filter(|it| *it.0 == ask) {
                chosen.approves = Some(approves);
            }
            chosen.approves?;
            Some(Decided {
                ask: ask.id,
                call: ask.call.id.clone(),
                decision: decision(&chosen),
            })
        });
        each.collect::<Option<Vec<_>>>().filter(|it| !it.is_empty())
    }

    /// Whether deciding on this one is to send them all: it alone is open, or its press did.
    fn is_last(&self, ask: &Pending) -> bool {
        let own = self.made.iter().find(|it| it.ask == *ask);
        let is_its = own.is_none_or(|it| it.chosen.approves.is_none() || it.sent_all);
        is_its && self.all_with(Some((ask, true))).is_some()
    }

    /// What is on its way and has no answer yet.
    fn on_its_way(&self) -> Option<Listen> {
        let answer = self.run.as_ref().and_then(|it| it.listen.as_ref());
        let mut posts = posts(&self.state).into_iter();
        posts.find(|it| Some(it) != answer)
    }

    fn hears(&self) -> bool {
        self.ears == Ears::Open
    }

    fn is_heard(&self) -> bool {
        self.run.as_ref().is_some_and(|it| it.listen.is_some())
    }

    fn is_busy(&self) -> bool {
        !posts(&self.state).is_empty()
    }

    fn trouble(&self) -> Option<&Trouble> {
        self.state.trouble_of_decisions(waiting())
    }

    /// The same without that decisions were kept back, which is said beside what came then.
    fn trouble_of_choices(&self) -> Option<&Trouble> {
        match self.trouble() {
            Some(Trouble::WithheldToo(other)) => Some(other),
            other => other,
        }
    }

    fn is_in_doubt(&self) -> bool {
        self.trouble().is_some_and(Trouble::may_be_done)
    }

    /// Answers whatever isn't of the session, and notes what each read of it would find that is sent now.
    fn answers_others(&mut self) {
        let is_its = |wait: &Wait| match &wait.request {
            Request::Session(_, id) | Request::Subagent(_, id, _) => *id == waiting(),
            _ => is_hold(wait),
        };
        loop {
            let waits = self.state.waits_for().into_iter();
            let Some(wait) = waits.into_iter().find(|it| !is_its(it)) else {
                break;
            };
            if let Request::Path(of) = wait.request {
                if self.renamed > 0 {
                    self.named = self.now;
                }
                self.heard.retain(|it| it.0 != of);
                self.heard.push((of, self.home.share));
            }
            let answer = elsewhere(self.home.share, &wait.request);
            self.state.answer(&wait, answer);
        }
        let before = std::mem::take(&mut self.asked);
        let reads = self.state.waits_for().into_iter();
        let reads = reads.filter(|wait| !is_hold(wait)).map(|wait| {
            let known = before.iter().find(|(known, ..)| *known == wait);
            let (at, home) = known.map_or((self.now, &self.home), |(_, at, home)| (*at, home));
            (wait, at, Rc::clone(home))
        });
        self.asked = reads.collect();
    }

    /// Takes these steps, each of which can be taken.
    fn does_each(&mut self, steps: &[Step]) {
        for step in steps {
            assert!(self.steps().contains(step), "{step:?}");
            self.does(*step);
        }
    }

    /// Reads until decisions go out, or nothing is left to read, and says which went.
    fn reads_and_sends(&mut self) -> Option<Vec<Decision>> {
        while !self.asked.is_empty() && self.decisions_out().is_none() {
            self.does(Step::Read);
        }
        let (_, decided) = self.decisions_out()?;
        Some(decided.into_iter().map(|it| it.decision).collect())
    }

    fn settle(&mut self) {
        self.answers_others();
        while !self.asked.is_empty() {
            self.does(Step::Read);
        }
    }

    /// All that can happen now.
    fn steps(&self) -> Vec<Step> {
        use Step::*;
        let mut steps = Vec::new();
        for (place, ask) in self.offered().iter().enumerate() {
            let chat = self.state.shown_chat().unwrap();
            let chosen = chat.chosen(chat.number(ask).unwrap());
            for (press, is_new) in [
                (self::Press::Approve, chosen.approves != Some(true)),
                (self::Press::Deny, chosen.approves != Some(false)),
                (self::Press::Always, true),
                (self::Press::Note, chosen.note.is_empty()),
            ] {
                if is_new && matches!(self.press(ask, press), Some(Ok(_))) {
                    steps.push(Press(place, press));
                }
            }
        }
        if self.home.queued.is_empty() {
            for interrupts in [false, true] {
                if self.state.check(&say(interrupts)).is_ok() && self.place() == self::Place::Main {
                    steps.push(Say { interrupts });
                }
            }
        }
        if self.is_busy() && self.state.check(&Command::Stop(waiting())).is_ok() {
            steps.push(Stop { arrived: false });
        }
        if self.is_in_doubt() {
            steps.push(Dismiss);
        }
        if self.place() != self::Place::Elsewhere && self.asked.is_empty() {
            steps.push(Reload);
        }
        for place in [self::Place::Main, self::Place::Side, self::Place::Elsewhere] {
            if place != self.place() {
                steps.push(Go(place));
            }
        }
        if self.state.waits_for().iter().any(is_hold) {
            steps.push(Late);
        }
        steps.push(Restart { arrived: false });
        if self.on_its_way().is_some_and(|post| self.is_taken(&post)) {
            steps.extend([Stop { arrived: true }, Restart { arrived: true }]);
        }
        if matches!(self.ears, Ears::Lost | Ears::Waiting) {
            steps.push(Connect);
        }
        if self.hears() {
            steps.extend([Cut, Deafen]);
            if !self.news.is_empty() {
                steps.extend([Tell, Gap]);
            }
        }
        if self.run.is_none() {
            use self::Theirs::{self as Other, Decide, Move, Next, Rename, Swap, Twin};
            if self.home.calls.is_empty() {
                steps.extend(NEXT.map(|next| Theirs(Next(next))));
            } else {
                steps.extend(NEXT.map(|next| Theirs(Next(next))));
                steps.extend([Decide, Swap, Rename].map(Theirs));
                if self.home.calls.len() < 3 {
                    steps.extend([true, false].map(|same| Theirs(Other::Ask { same })));
                    // The main agent's come first. It never gives a call the name of a sub-agent's (issue 170).
                    if self.home.calls[0].by.is_none() {
                        steps.push(Theirs(Twin));
                    }
                }
            }
            if self.home.calls.iter().any(|it| it.by.is_some()) {
                steps.push(Theirs(Move));
            }
        }
        if let Some(post) = self.on_its_way() {
            steps.extend([Arrive, Refuse, Lose { arrived: false }]);
            // Where it would be refused, it did nothing.
            if self.is_taken(&post) {
                steps.push(Lose { arrived: true });
            }
        }
        if let Some(run) = &self.run {
            if run.listen.is_none() {
                steps.push(Notice { keeps: false });
                if !run.does.is_empty() {
                    steps.push(Notice { keeps: true });
                }
            } else {
                steps.extend([Fail, Break]);
                if run.does.is_empty() {
                    steps.push(End);
                    steps.extend(NEXT.map(Ask));
                } else {
                    steps.push(Keep);
                    if !run.has_run {
                        steps.push(Run);
                    }
                }
            }
        }
        if let Some((_, _, then)) = self.asked.first() {
            steps.extend([Read, Miss]);
            if !Rc::ptr_eq(then, &self.home) {
                steps.push(ReadOld);
            }
        }
        steps
    }

    /// Whether the service would take what is on its way.
    fn is_taken(&self, post: &Listen) -> bool {
        match &post.source {
            Source::Decisions(_, _, decided) => {
                self.run.is_none() && self.home.matched(decided).is_ok()
            }
            _ => true,
        }
    }

    fn does(&mut self, step: Step) {
        let offers: Vec<Command> = self
            .offered()
            .iter()
            .flat_map(|ask| {
                [Press::Approve, Press::Deny, Press::Always].map(|press| self.press(ask, press))
            })
            .flatten()
            .flatten()
            .collect();
        let was_in_doubt = self.is_in_doubt();
        // A sub-agent's turns say nothing of what waits.
        let is_read = matches!(step, Step::Read | Step::ReadOld)
            && matches!(self.asked[0].0.request, Request::Session(..));
        let sent = self.decisions_out();
        self.now += 1;
        self.trail.push(step);
        self.happens(step);
        // The last call is asked again at once where what was held back didn't go, where a doubt has ended, and at any read of the
        // session, which can show the calls again once the person has put their doubt away. What always would add is read only
        // after that, so this looks in between. What became of calls that went is judged once, below, by all that is said by then.
        let is_withheld = self.pressed.is_some() && self.trouble().is_some_and(says_it_did_not_go);
        if is_withheld {
            self.check_kept_back();
        }
        if is_withheld || is_read || was_in_doubt && !self.is_in_doubt() {
            self.takes_back();
            self.asks_again();
        }
        self.answers_others();
        if let Some((post, decided)) = self.decisions_out()
            && sent.is_none_or(|(before, _)| before != post)
        {
            self.goes(&decided);
        }
        self.check_told(step, is_read, was_in_doubt);
        self.check_kept_back();
        self.asks_again();
        self.check(&offers);
    }

    /// Whatever happened, the person comes to know where they are, and can go on: by deciding, or where two calls share a
    /// name, by a message that denies them. In every other ending the client hears nothing meanwhile.
    fn ends_well(&mut self) {
        let is_deaf = self.ending % 2 == 1;
        if is_deaf && self.hears() {
            self.does(Step::Cut);
        }
        for _ in 0..60 {
            let next = if self.on_its_way().is_some() {
                Step::Arrive
            } else if self.is_heard() {
                let is_deciding = self.run.as_ref().is_some_and(|it| !it.does.is_empty());
                if is_deciding { Step::Keep } else { Step::End }
            } else if self.run.is_some() {
                Step::Notice { keeps: false }
            } else if self.hears() && !self.news.is_empty() {
                Step::Tell
            } else if !self.asked.is_empty() {
                Step::Read
            } else if self.place() != Place::Main {
                Step::Go(Place::Main)
            } else if !is_deaf && matches!(self.ears, Ears::Waiting | Ears::Lost) {
                Step::Connect
            } else if self.state.control(&Focus::View(InView::Reload)).is_some()
                || !is_deaf && (self.ears == Ears::Ended || self.quiet > self.read)
            {
                // Where a read has failed there is a button to read it again. No event tells of some calls either.
                Step::Reload
            } else {
                break;
            };
            self.does(next);
        }
        hold!(
            self,
            self.run.is_none() && self.asked.is_empty() && !self.is_busy(),
            "it never ends"
        );
        hold!(self, !self.is_in_doubt(), "nobody ever knows");
        hold!(
            self,
            is_deaf || self.is_all_shown(),
            "{:?} shows",
            self.shown()
        );
        // The first time can find that they have changed. The service can refuse them once beside that, and then the next goes.
        let (mut was_empty, mut was_refused) = (false, false);
        loop {
            if self.shown().is_empty() {
                return;
            }
            if !self.state.chat(waiting()).unwrap().takes_all_choices() {
                self.does(Step::Say { interrupts: true });
                self.does(Step::Arrive);
                hold!(self, self.run.is_some(), "it denies nothing");
                return;
            }
            let (begun, read) = (self.now, self.read);
            self.decides();
            if self.on_its_way().is_none() {
                hold!(self, !was_empty && !was_refused, "it never goes");
                hold!(
                    self,
                    self.trouble().is_some_and(says_it_did_not_go)
                        || self.changed > begun
                        || !self.hears() && self.changed > read,
                    "nothing goes, and nobody is told: {:?}",
                    self.trouble()
                );
                was_empty = true;
                continue;
            }
            let is_unheard = !self.hears() && self.changed > self.read;
            self.does(Step::Arrive);
            if self.run.as_ref().is_some_and(|it| it.is_theirs) {
                return;
            }
            // They changed after the read that these went by, which a client that hears nothing learns by that alone.
            hold!(
                self,
                is_unheard && self.run.is_none() && !was_refused,
                "it was refused"
            );
            was_refused = true;
            LATE.set(LATE.get() + 1);
            hold!(
                self,
                self.trouble().is_some_and(says_it_did_not_go),
                "it was refused, and nobody is told: {:?}",
                self.trouble()
            );
            while !self.asked.is_empty() {
                self.does(Step::Read);
            }
        }
    }

    fn is_all_shown(&self) -> bool {
        let calls = self.home.calls.iter().map(|it| &it.ask);
        self.shown().iter().eq(calls)
    }

    /// They approve the first that is still open where they are. Says whether there was one.
    fn approves_next(&mut self) -> bool {
        let chosen = self.chosen();
        let is_open = |ask: &Pending| {
            let mut own = chosen.iter().filter(|it| it.0 == *ask);
            own.any(|(_, chosen)| chosen.approves.is_none())
        };
        let next = self.offered().iter().position(is_open);
        if let Some(at) = next {
            self.does(Step::Press(at, Press::Approve));
        }
        next.is_some()
    }

    /// The person approves whatever is still to be decided, the last of which sends it all.
    fn decides(&mut self) {
        // As they come to the second side, the first can have another.
        for place in [Place::Main, Place::Side, Place::Main] {
            if self.pressed.is_some() || self.on_its_way().is_some() {
                break;
            }
            if self.place() != place {
                self.does(Step::Go(place));
                self.settle();
            }
            while self.pressed.is_none() && self.on_its_way().is_none() && self.approves_next() {}
        }
        if !self.state.chat(waiting()).unwrap().takes_all_choices() || self.shown().is_empty() {
            return;
        }
        // Where the way is slow, every read takes longer than the decisions wait for it.
        if self.ending > 1 && self.on_its_way().is_none() {
            for _ in 0..2 {
                self.does(Step::Late);
                hold!(self, self.approves_next(), "nothing is asked again");
            }
            self.does(Step::Late);
            while !self.asked.is_empty() {
                self.does(Step::Read);
            }
            // The calls can have turned out to be others.
            if self.all_with(None).is_some()
                || !self.approves_next()
                || self.pressed.is_none() && self.on_its_way().is_none()
            {
                return;
            }
            hold!(self, self.on_its_way().is_some(), "it goes on being held");
        }
        while !self.asked.is_empty() && self.on_its_way().is_none() {
            self.does(Step::Read);
        }
    }

    fn happens(&mut self, step: Step) {
        match step {
            Step::Press(place, press) => self.presses(place, press),
            Step::Late => {
                let wait = self.state.waits_for().into_iter().find(is_hold).unwrap();
                self.state.answer(&wait, Answer::Paused);
                if let Some(at) = self.pressed {
                    self.slow = self.slow.or(Some(at));
                    let said = Trouble::Withheld(Refusal::SlowRead);
                    hold!(self, self.trouble() == Some(&said), "nobody is told");
                } else {
                    hold!(self, self.slow.take().is_some(), "it waits for nothing");
                }
            }
            Step::Arrive => self.arrives(),
            Step::Refuse => {
                let post = self.on_its_way().unwrap();
                let refused = Heard::Refused(Trouble::Failed(refusal(422, "no")));
                hear(&mut self.state, &post, [refused]);
                self.is_refused(&post);
            }
            Step::Lose { arrived } => {
                let post = self.on_its_way().unwrap();
                if arrived {
                    let was_heard = self.is_heard();
                    self.takes(&post);
                    if let Some(run) = self.run.as_mut().filter(|_| !was_heard) {
                        run.listen = None;
                    }
                }
                let trouble = if self.now.is_multiple_of(2) {
                    gave_up()
                } else {
                    silence()
                };
                hear(
                    &mut self.state,
                    &post,
                    [Heard::Refused(Trouble::Failed(trouble))],
                );
            }
            Step::Run => self.runs(),
            Step::Keep => {
                // No turn is kept before each call that was decided in it has told its result, a denied one too.
                if !self.run.as_ref().unwrap().has_run {
                    self.runs();
                }
                let listen = self.run.as_ref().and_then(|it| it.listen.clone()).unwrap();
                let does = self.keeps();
                let mut told = Vec::new();
                if does.iter().any(|(call, _)| call.by.is_none()) {
                    told.push(committed());
                }
                if does.iter().any(|(call, _)| call.by.is_some()) {
                    told.push(Heard::Update(Update::Started {
                        agent: paused(),
                        call: parse("\"call-5\""),
                        target: self.home.target,
                        name: None,
                    }));
                    let own = does.iter().filter(|(call, _)| call.by.is_some());
                    told.extend(own.map(|(call, _)| {
                        let name = own_name(call.ask.call.id.as_str());
                        Heard::Update(Update::Returned {
                            agent: Some(paused()),
                            call: parse(&format!("{name:?}")),
                            output: "[]".to_owned(),
                        })
                    }));
                    told.push(Heard::Update(Update::Committed {
                        agent: Some(paused()),
                        citations: Vec::new(),
                    }));
                }
                hear(&mut self.state, &listen, told);
                if self.run.as_ref().is_some_and(|it| it.is_theirs) {
                    self.made.clear();
                }
            }
            Step::End => self.ends(None),
            Step::Ask(next) => {
                let next = self.another(next);
                self.ends(Some(next));
            }
            Step::Fail | Step::Break => {
                let run = self.run.as_mut().unwrap();
                let listen = run.listen.take().unwrap();
                let heard = if step == Step::Break {
                    Heard::Lost
                } else {
                    self.run = None;
                    ended(Ending::Failed {
                        reason: Reason::Model,
                        message: "away".to_owned(),
                    })
                };
                hear(&mut self.state, &listen, [heard]);
            }
            Step::Notice { keeps } => {
                if keeps {
                    self.keeps();
                }
                self.run = None;
            }
            Step::Read | Step::ReadOld | Step::Miss => self.reads(step),
            Step::Say { interrupts } => {
                assert_eq!(self.state.run(say(interrupts)), Ok(()));
            }
            Step::Stop { arrived } => {
                if let Some(post) = self.on_its_way().filter(|_| arrived) {
                    self.takes(&post);
                }
                if let Some(run) = &mut self.run {
                    run.listen = None;
                }
                assert_eq!(self.state.run(Command::Stop(waiting())), Ok(()));
            }
            Step::Dismiss => {
                let dismiss = Command::Dismiss(NoticeKey::Decided(waiting()));
                assert_eq!(self.state.run(dismiss), Ok(()));
            }
            Step::Reload => {
                assert_eq!(self.state.run(Command::Reload), Ok(()));
                if self.ears == Ears::Ended {
                    self.ears = Ears::Waiting;
                }
            }
            Step::Go(place) => {
                let to = match place {
                    Place::Main => chat_path(waiting()),
                    Place::Side => format!("{}?agent={}", chat_path(waiting()), paused()),
                    Place::Elsewhere => chat_path(plain()),
                };
                assert_eq!(self.state.run(Command::Open(Location::read(&to))), Ok(()));
            }
            Step::Restart { arrived } => {
                if let Some(post) = self.on_its_way().filter(|_| arrived) {
                    self.takes(&post);
                }
                if let Some(run) = &mut self.run {
                    run.listen = None;
                }
                self.state = started();
                self.asked.clear();
                self.news.clear();
                self.made.clear();
                (self.ears, self.told, self.pressed) = (Ears::Waiting, None, None);
                self.said = None;
                self.slow = None;
                self.is_unnamed = false;
            }
            Step::Tell => {
                let events = the_events(&self.state);
                let told = std::mem::take(&mut self.news).into_iter().map(happened);
                hear(&mut self.state, &events, told);
                self.told = Some(self.now);
                self.is_unnamed = false;
            }
            Step::Gap | Step::Connect => {
                let missed = step == Step::Gap || self.ears == Ears::Waiting;
                let events = the_events(&self.state);
                let connected = events::Heard::Connected { missed };
                hear(&mut self.state, &events, [Heard::Events(connected)]);
                self.news.clear();
                self.ears = Ears::Open;
                self.told = Some(self.now);
                self.is_unnamed = false;
            }
            Step::Cut => {
                let events = the_events(&self.state);
                let lost = events::Heard::Lost(silence());
                hear(&mut self.state, &events, [Heard::Events(lost)]);
                self.ears = Ears::Lost;
            }
            Step::Deafen => {
                let events = the_events(&self.state);
                hear(&mut self.state, &events, [Heard::Lost]);
                self.ears = Ears::Ended;
            }
            Step::Theirs(theirs) => self.others(theirs),
        }
    }

    fn others(&mut self, theirs: Theirs) {
        match theirs {
            Theirs::Decide => Rc::make_mut(&mut self.home).decide(),
            Theirs::Next(next) => {
                let call = self.another(next);
                let home = Rc::make_mut(&mut self.home);
                home.decide();
                home.ask(call);
            }
            Theirs::Ask { same } => {
                let call = self.another(Next { same, side: true });
                Rc::make_mut(&mut self.home).ask(call);
                (self.changed, self.quiet) = (self.now, self.now);
                return;
            }
            Theirs::Swap => {
                let own = &mut Rc::make_mut(&mut self.home).calls[0];
                let made = &own.ask.call;
                let (json, by) = (
                    pending(&own.ask.id.to_string(), made.id.as_str(), "extract", "{}"),
                    own.by,
                );
                *own = Call {
                    ask: parse(&json),
                    json,
                    by,
                };
            }
            Theirs::Twin => {
                let id = self.number();
                let name = self.home.calls[0].ask.call.id.as_str().to_owned();
                let twin = call(id, &name, "extract", "{}", None);
                Rc::make_mut(&mut self.home).ask(twin);
            }
            Theirs::Move => {
                let home = Rc::make_mut(&mut self.home);
                let to = if home.target == context(TOUR) {
                    PSYOPS
                } else {
                    TOUR
                };
                home.target = context(to);
            }
            Theirs::Rename => {
                let home = Rc::make_mut(&mut self.home);
                home.share = home.other_share();
                self.renamed = self.now;
                self.is_unnamed = true;
                self.news.push(Happening::ContextPut {
                    context: context(SHARE),
                    parent: Some(ROOT),
                    how: Put::Renamed,
                });
                return;
            }
        }
        self.changes();
    }

    fn presses(&mut self, place: usize, press: Press) {
        let ask = self.offered().swap_remove(place);
        let command = self.press(&ask, press).unwrap().unwrap();
        let call = self.state.shown_chat().unwrap().number(&ask).unwrap();
        let said = || {
            [
                self.state.always_label(&ask),
                self.state.allows(call).unwrap().to_string(),
            ]
        };
        let said = said();
        // What they change of decisions that are about to go takes these back, but for another word on the last of them.
        let is_denied = |it: &Made| it.ask == ask && it.chosen.approves == Some(false);
        let changes = match press {
            Press::Always => true,
            Press::Note => self.made.iter().any(is_denied),
            Press::Approve | Press::Deny => !matches!(command, Command::Decide(..)),
        };
        if changes && self.pressed.take().is_some() {
            self.said = None;
            let last = self.made.iter_mut().find(|it| it.sent_all).unwrap();
            last.ask_again(Again::Changed);
        }
        if press == Press::Note && self.state.check(&Command::AddNote(call)).is_ok() {
            assert_eq!(self.state.run(Command::AddNote(call)), Ok(()));
        }
        if let Command::Decide(.., all) = &command {
            self.sends_all(command.clone(), all.clone());
        } else {
            let count = posts(&self.state).len();
            assert_eq!(self.state.run(command), Ok(()));
            hold!(
                self,
                posts(&self.state).len() == count,
                "a press that keeps a choice sends"
            );
        }
        let place = self.made.iter().position(|it| it.ask == ask);
        let place = place.unwrap_or_else(|| {
            self.made.push(Made {
                ask,
                chosen: Chosen::default(),
                adds: None,
                ticked: 0,
                may_have_arrived: false,
                may_have_before: false,
                is_cleared: false,
                at: 0,
                sent_all: false,
            });
            self.made.len() - 1
        });
        if self.pressed == Some(self.now) {
            for own in &mut self.made {
                own.sent_all = false;
            }
            self.made[place].sent_all = true;
        }
        let made = &mut self.made[place];
        if matches!(press, Press::Approve | Press::Deny) {
            made.at = self.now;
            made.chosen.again = None;
        }
        match press {
            Press::Approve => made.chosen.approves = Some(true),
            Press::Deny => {
                made.chosen.approves = Some(false);
                made.adds = None;
            }
            Press::Always => {
                made.ticked = self.read.min(self.read_beside);
                made.adds = if made.adds.is_some() {
                    None
                } else {
                    Some(said)
                }
            }
            Press::Note => {
                made.chosen.note = "no".to_owned();
                made.chosen.has_note = true;
            }
        }
        made.chosen.always = made.adds.is_some();
    }

    /// Where all of them are chosen and none is on its way, nor unknown, the last is asked again.
    fn asks_again(&mut self) {
        if self.is_busy()
            || self.is_in_doubt()
            || self.pressed.is_some()
            || self.all_with(None).is_none()
        {
            return;
        }
        let shown = self.shown();
        let made = self.made.iter_mut().filter(|it| shown.contains(&it.ask));
        let last = made.max_by_key(|it| (it.sent_all, it.at)).unwrap();
        let may_have = last.may_have_arrived || last.may_have_before;
        let why = match last.sent_all {
            true if may_have => Again::NoAnswer,
            true => Again::NotSent,
            false => Again::OtherWent,
        };
        last.ask_again(why);
    }

    /// Whose each call is as it shows.
    fn makers(&self) -> Vec<(Pending, Option<Agent>)> {
        let chat = self.state.chat(waiting()).unwrap();
        let thread = chat.thread().shown().unwrap();
        let shown = self.shown().into_iter();
        let shown = shown.map(|ask| {
            let by = thread.asker(&ask).map(|it| it.agent);
            (ask, by)
        });
        shown.collect()
    }

    /// They press what sends them all.
    fn sends_all(&mut self, send: Command, all: Vec<Decided>) {
        let count = posts(&self.state).len();
        let under = self.makers();
        assert_eq!(self.state.run(send.clone()), Ok(()));
        hold!(self, self.state.run(send).is_err(), "it is pressed twice");
        let went = posts(&self.state).len() > count;
        let is_session = |it: &(Wait, u32, Rc<Home>)| matches!(it.0.request, Request::Session(..));
        let is_reading = self.asked.iter().any(is_session);
        hold!(
            self,
            !went || self.slow.is_some() && !is_reading,
            "the calls are read first, but for a read that came just now"
        );
        let has_come = self.slow.is_some() && self.asked.is_empty();
        hold!(self, went || !has_come, "a read that came doesn't count");
        self.pressed = Some(self.now);
        self.said = Some(all);
        self.under = under;
    }

    /// The decisions that are out, with no answer to them yet or with one.
    fn decisions_out(&self) -> Option<(Listen, Vec<Decided>)> {
        let mut posts = posts(&self.state).into_iter();
        posts.find_map(|post| match post.source.clone() {
            Source::Decisions(_, _, decided) => Some((post, decided)),
            _ => None,
        })
    }

    /// Decisions go out.
    fn goes(&mut self, decided: &[Decided]) {
        let is_read = self.slow.or(self.pressed).is_some_and(|at| self.read >= at);
        hold!(self, is_read, "the calls weren't read since the press");
        for (ask, by) in self.makers() {
            let under = self.under.iter().find(|it| it.0 == ask).map(|it| it.1);
            hold!(
                self,
                under == Some(by),
                "{ask:?} is of {by:?}, and was approved as one of {under:?}"
            );
        }
        let said = self.said.take();
        hold!(
            self,
            said.as_deref() == Some(decided),
            "{decided:?} goes, and the press said that it sends {said:?}"
        );
        let shown = self.shown();
        hold!(self, decided.len() == shown.len(), "it isn't on every call");
        for ask in &shown {
            let own = self.made.iter().find(|it| it.ask == *ask);
            let Some(own) = own else {
                panic!("nobody chose on it: {:?}", self.trail)
            };
            let sent = decided.iter().find(|it| it.ask == ask.id).unwrap();
            hold!(
                self,
                sent.call == ask.call.id && sent.decision == decision(&own.chosen),
                "it isn't what was chosen"
            );
            hold!(
                self,
                !own.may_have_arrived || own.is_cleared,
                "it goes twice, and nobody said so"
            );
        }
        self.pressed = None;
        for own in self
            .made
            .iter_mut()
            .filter(|it| it.chosen.approves.is_some())
        {
            own.is_cleared = false;
            own.may_have_before = own.may_have_arrived;
            own.may_have_arrived = true;
        }
        self.sent = self.now;
        // It is the client's to know what it read, and what it was told of. Of what came after that read it can know where
        // an event told of it, and only then.
        let is_untold = !self.hears() || !self.news.is_empty() || self.quiet > self.read;
        self.was_untold = self.changed > self.read && is_untold;
        self.was_unnamed = self.is_unnamed;
        self.had_heard.clone_from(&self.heard);
        SENT.set(SENT.get() + 1);
        SURE.set(SURE.get() + usize::from(!self.was_untold));
        DEAF.set(DEAF.get() + usize::from(!self.hears()));
    }

    /// What was held back until the calls were read goes then, or the person is told that it didn't.
    fn check_kept_back(&mut self) {
        // The press took away what was said before, so this came since.
        if let Some(trouble) = self.trouble() {
            let is_told = self.pressed.is_none() || says_it_did_not_go(trouble);
            hold!(self, is_told, "it didn't go, and that isn't said");
            self.pressed = None;
            self.said = None;
        }
        if self.is_busy() {
            self.slow = None;
        }
        let goes_on = Trouble::Withheld(Refusal::SlowRead);
        hold!(
            self,
            self.trouble() != Some(&goes_on) || !self.asked.is_empty(),
            "nobody is told that the read is over"
        );
        // What is read last is the sub-agents, which the time doesn't wait for.
        let has_end = self.state.waits_for().iter().any(is_hold);
        let has_come = self.slow.is_some() && self.asked.is_empty();
        hold!(
            self,
            has_end || self.pressed.is_none() && !has_come,
            "they are held, or a read counts, without an end"
        );
        hold!(
            self,
            !has_end || self.pressed.is_some() || self.slow.is_some(),
            "an end waits for nothing"
        );
        // What it was told of meanwhile is read once more, after what is being read.
        let is_kept_back = self.asked.is_empty();
        hold!(
            self,
            self.pressed.is_none() || !is_kept_back,
            "it is kept back without a word"
        );
    }

    /// The service has refused it, and that is known.
    fn is_refused(&mut self, post: &Listen) {
        if matches!(post.source, Source::Decisions(..)) {
            for own in &mut self.made {
                own.may_have_arrived = own.may_have_before;
                own.is_cleared = own.may_have_before;
            }
        }
    }

    /// The service takes in what was on its way. Says the id of a message that waits its turn.
    fn takes(&mut self, post: &Listen) -> Option<u32> {
        match &post.source {
            Source::Decisions(_, _, decided) => {
                let does = self.home.matched(decided).unwrap();
                self.run = Some(Run {
                    listen: Some(post.clone()),
                    does,
                    says: None,
                    is_theirs: true,
                    has_run: false,
                });
                self.check_taken();
            }
            Source::Message(_, message) => {
                let id = self.number();
                let said = (id, message.text().to_owned());
                let waits = !self.home.calls.is_empty() && !message.interrupts();
                if self.run.is_some() || waits {
                    Rc::make_mut(&mut self.home).queued.push(said);
                    return Some(id);
                }
                let denied = Decision::Deny {
                    note: said.1.clone(),
                };
                let does = self
                    .home
                    .calls
                    .iter()
                    .map(|it| (it.clone(), denied.clone()))
                    .collect();
                self.run = Some(Run {
                    listen: Some(post.clone()),
                    does,
                    says: Some(said),
                    is_theirs: false,
                    has_run: false,
                });
            }
            other => panic!("{other:?}"),
        }
        None
    }

    /// Each decision that the service takes is the one that the person made on that very call.
    fn check_taken(&self) {
        for (call, taken) in &self.run.as_ref().unwrap().does {
            let own = self.made.iter().find(|it| it.ask == call.ask);
            let is_so = own.is_some_and(|own| {
                // A rule comes of an approval for always alone. A denial adds none, though its box is ticked still.
                let adds_rule = *taken == Decision::Approve { always: true };
                let is_told = own.adds.as_ref().is_some_and(|said| {
                    let now = rule_of(call, &self.home, |_| self.home.share);
                    // The rule goes by the contexts' ids. So where the client couldn't know of another name, each of the two may
                    // be called as that same context was when the client last read it. No other is ever called so.
                    let is_new = self.was_unnamed || self.renamed > self.sent;
                    let heard = rule_of(call, &self.home, |of| {
                        let own = self.had_heard.iter().find(|it| it.0 == of);
                        own.map_or(self.home.share, |it| it.1)
                    });
                    // The box's label is known whole, and of the line under it the beginning.
                    let is_label = said[0] == now[0] || is_new && said[0] == heard[0];
                    let is_place =
                        said[1].starts_with(&now[1]) || is_new && said[1].starts_with(&heard[1]);
                    is_label && is_place
                });
                *taken == decision(&own.chosen) && (is_told || !adds_rule)
            });
            if is_so {
                continue;
            }
            // Nobody had told the client, or it came as they were on their way.
            let is_blind = self.was_untold || self.changed > self.sent;
            hold!(
                self,
                is_blind,
                "it was taken for {call:?}, which nobody decided so"
            );
            BLIND.set(BLIND.get() + 1);
            let is_quiet = self.hears() && self.news.is_empty() && self.changed == self.quiet;
            QUIET.set(QUIET.get() + usize::from(is_quiet));
        }
    }

    fn arrives(&mut self) {
        let post = self.on_its_way().unwrap();
        if let Source::Decisions(_, _, decided) = &post.source {
            let refused = match self.home.matched(decided) {
                Err(why) => Some(why),
                Ok(_) => self.run.is_some().then_some("the session is answering"),
            };
            if let Some(why) = refused {
                let refused = Heard::Refused(Trouble::Failed(refusal(409, why)));
                hear(&mut self.state, &post, [refused]);
                self.is_refused(&post);
                return;
            }
        }
        let heard = match self.takes(&post) {
            Some(id) => Heard::Queued(waits(id, "go")),
            None => Heard::Started,
        };
        hear(&mut self.state, &post, [heard]);
    }

    /// The answer tells what came of each of the main agent's calls, by the order of `Loop.Resume` (sdk/agent/agent.go): one that
    /// starts a sub-agent tells of that first.
    fn runs(&mut self) {
        let run = self.run.as_mut().unwrap();
        run.has_run = true;
        let mut told = Vec::new();
        for (call, decision) in run.does.iter().filter(|(call, _)| call.by.is_none()) {
            let starts = call.ask.call.name == "start_subagent"
                && matches!(decision, Decision::Approve { .. });
            if starts {
                told.push(Heard::Update(Update::Started {
                    agent: agent(),
                    call: call.ask.call.id.clone(),
                    target: call.ask.target().unwrap(),
                    name: None,
                }));
            }
            told.push(Heard::Update(Update::Returned {
                agent: None,
                call: call.ask.call.id.clone(),
                output: "{}".to_owned(),
            }));
            if starts {
                told.push(crate::support::chat::text(Some(agent()), "So"));
            }
        }
        let listen = run.listen.clone().unwrap();
        hear(&mut self.state, &listen, told);
    }

    /// The service keeps what the answer decided.
    fn keeps(&mut self) -> Vec<(Call, Decision)> {
        let does = std::mem::take(&mut self.run.as_mut().unwrap().does);
        Rc::make_mut(&mut self.home).decide();
        self.changes();
        does
    }

    /// What waits has changed, of which the client may hear.
    fn changes(&mut self) {
        self.changed = self.now;
        let turned = Happening::Turn {
            context: context(PSYOPS),
            session: waiting(),
        };
        self.news.push(turned);
    }

    fn another(&mut self, next: Next) -> Call {
        let id = self.number();
        let name = match (next.side, next.same) {
            (false, true) => MAIN.to_owned(),
            (false, false) => format!("call-{id}"),
            (true, true) => SIDE.to_owned(),
            (true, false) => format!("call-5/c{id}"),
        };
        call(id, &name, "extract", "{}", next.side.then(paused))
    }

    fn ends(&mut self, next: Option<Call>) {
        let run = self.run.take().unwrap();
        let (listen, is_theirs) = (run.listen.unwrap(), run.is_theirs);
        let home = Rc::make_mut(&mut self.home);
        let mut told = Vec::new();
        let queued = std::mem::take(&mut home.queued);
        for (id, said) in run.says.into_iter().chain(queued) {
            told.push(took(id, &said));
            home.main.push(vec![asked(&said)]);
        }
        told.push(crate::support::chat::text(None, "So"));
        let ending = match next {
            None => {
                home.main.push(vec![answered("So")]);
                Ending::Done
            }
            Some(call) => {
                let ask = call.ask.clone();
                if let Some(agent) = call.by {
                    let (target, start) = (home.target, parse("\"call-5\""));
                    let calls = vec![Ok(ask.clone())];
                    told.extend(
                        [
                            Update::Started {
                                agent,
                                call: start,
                                target,
                                name: None,
                            },
                            Update::Paused { agent, calls },
                        ]
                        .map(Heard::Update),
                    );
                } else {
                    let call = call.ask.call.clone();
                    told.push(Heard::Update(Update::Called { agent: None, call }));
                }
                home.ask(call);
                Ending::Asks(vec![Ok(ask)])
            }
        };
        told.extend([committed(), ended(ending)]);
        hear(&mut self.state, &listen, told);
        self.changes();
        if is_theirs {
            self.made.clear();
        }
    }

    fn reads(&mut self, step: Step) {
        let (wait, at, then) = self.asked[0].clone();
        let answer = match step {
            Step::Read => self.home.answer(&wait.request),
            Step::ReadOld => then.answer(&wait.request),
            _ => wait.request.failed(silence()),
        };
        self.state.answer(&wait, answer);
        if matches!(wait.request, Request::Session(..)) && step == Step::Miss {
            self.slow = None;
        }
        if matches!(wait.request, Request::Session(..)) && step != Step::Miss {
            self.read = if step == Step::Read { self.now } else { at };
        } else if step != Step::Miss {
            self.read_beside = if step == Step::Read { self.now } else { at };
        }
        let is_session = matches!(wait.request, Request::Session(..));
        if is_session && step != Step::Miss && self.told.is_none_or(|told| told <= at) {
            self.told = None;
        }
    }

    /// What the person is told of what they chose is so, and nothing of it goes without a word.
    fn check_told(&mut self, step: Step, is_read: bool, was_in_doubt: bool) {
        let _ = self.state.take().told;
        let was_in_doubt = was_in_doubt && !matches!(step, Step::Restart { .. });
        if was_in_doubt && !is_read && step != Step::Dismiss {
            hold!(
                self,
                self.is_in_doubt(),
                "the doubt is gone, and nobody knows"
            );
        }
        if step == Step::Dismiss {
            for own in &mut self.made {
                own.is_cleared = true;
            }
        }
        if self.is_busy() || self.is_in_doubt() {
            return;
        }
        self.takes_back();
        let trouble = self.trouble_of_choices().cloned();
        if was_in_doubt
            || self
                .made
                .iter()
                .any(|it| it.may_have_arrived && !it.is_cleared)
        {
            hold!(
                self,
                is_read || step == Step::Dismiss || step == Step::Keep,
                "it is known all at once by {step:?}, {trouble:?}"
            );
            for own in &mut self.made {
                own.is_cleared = true;
            }
        }
        let shown = self.shown();
        if is_read {
            let (stay, lost): (Vec<Made>, Vec<Made>) = std::mem::take(&mut self.made)
                .into_iter()
                .partition(|it| shown.contains(&it.ask));
            self.made = stay;
            let lost: Vec<Made> = lost
                .into_iter()
                .filter(|it| it.chosen.approves.is_some() || it.may_have_arrived)
                .collect();
            let sent = lost.iter().filter(|it| it.may_have_arrived).count();
            if !lost.is_empty() {
                let of_lost = match &trouble {
                    Some(Trouble::AlwaysOtherwise { before, .. }) => before.as_deref(),
                    other => other.as_ref(),
                };
                let is_so = match of_lost {
                    Some(Trouble::WaitNoMore | Trouble::AskChanged) => sent == 0,
                    Some(Trouble::DecidedUnclear { sent: own, unsent }) => {
                        (own.count, unsent.count) == (sent, lost.len() - sent) && sent > 0
                    }
                    _ => false,
                };
                hold!(self, is_so, "of {lost:?} it says {trouble:?}");
            }
        }
    }

    /// Always is taken back where it would add something else than was said, and there alone, with a word.
    fn takes_back(&mut self) {
        if self.is_busy() || self.is_in_doubt() {
            return;
        }
        let trouble = self.trouble_of_choices().cloned();
        for (ask, chosen) in self.chosen() {
            let number = self
                .state
                .chat(waiting())
                .and_then(|it| it.number(&ask))
                .unwrap();
            let Some(own) = self
                .made
                .iter()
                .position(|it| it.ask == ask && it.adds.is_some())
            else {
                continue;
            };
            if chosen.always {
                continue;
            }
            let is_told = matches!(&trouble, Some(Trouble::AlwaysOtherwise { .. }));
            let allows = self.state.allows(number).map(|it| it.to_string());
            let now = Some([self.state.always_label(&ask), allows.unwrap_or_default()]);
            hold!(
                self,
                is_told && now != self.made[own].adds,
                "always is taken back: {now:?}, {trouble:?}"
            );
            let ticked = self.made[own].ticked;
            hold!(
                self,
                self.changed.max(self.named) > ticked,
                "always is taken back, and nothing has changed"
            );
            let own = &mut self.made[own];
            own.adds = None;
            own.chosen.always = false;
            if own.chosen.approves == Some(true) || own.chosen.again.is_some() {
                own.ask_again(Again::AlwaysOther);
            }
        }
    }

    fn check(&self, offers: &[Command]) {
        for call in &self.home.calls {
            let chat = self
                .state
                .chat(waiting())
                .filter(|it| !it.thread().is_reading() && self.shown().contains(&call.ask));
            if let Some(asker) = chat.and_then(|it| it.thread().shown()?.asker(&call.ask)) {
                hold!(
                    self,
                    asker.agent == call.by,
                    "{call:?} is said to be of {:?}",
                    asker.agent
                );
            }
        }
        let now = self.chosen();
        for (ask, chosen) in &now {
            let own = self.made.iter().find(|it| it.ask == *ask);
            let own = own.map(|it| it.chosen.clone()).unwrap_or_default();
            hold!(
                self,
                *chosen == own,
                "{chosen:?} is chosen, and the person chose {own:?} on {ask:?}"
            );
        }
        for offer in offers.iter().filter(|it| self.state.check(it).is_ok()) {
            let is_so = match offer {
                Command::Choose(_, ask, Choice::Always(_)) => now.iter().any(|(own, _)| own == ask),
                Command::Choose(_, ask, _) => {
                    now.iter().any(|(own, _)| own == ask) && !self.is_last(ask)
                }
                Command::Decide(_, ask, approves, all) => {
                    self.is_last(ask) && self.all_with(Some((ask, *approves))).as_ref() == Some(all)
                }
                other => panic!("{other:?}"),
            };
            hold!(self, is_so, "a press on what showed before does {offer:?}");
        }
        let is_free = !self.is_busy() && !self.is_in_doubt();
        for ask in self.offered() {
            for (press, approves) in [(Press::Approve, true), (Press::Deny, false)] {
                let offer = self.press(&ask, press).unwrap();
                let sends = self.is_last(&ask);
                let all = self.all_with(Some((&ask, approves)));
                let own = now.iter().find(|it| it.0 == ask);
                let is_chosen = own.is_some_and(|it| it.1.approves == Some(approves));
                let is_so = match &offer {
                    Ok(Command::Decide(_, on, _, said)) => {
                        is_free && sends && *on == ask && Some(said) == all.as_ref()
                    }
                    Ok(_) => is_free && !sends,
                    Err(Refusal::Checking) => {
                        is_free && sends && is_chosen && self.pressed.is_some()
                    }
                    // What always adds can still be being read.
                    Err(Refusal::Unfinished(_)) => {
                        sends
                            && !self.asked.is_empty()
                            && now.iter().any(|(_, chosen)| chosen.always)
                    }
                    Err(Refusal::Sending) => self.is_busy(),
                    Err(Refusal::Undecided) => self.is_in_doubt(),
                    Err(_) => false,
                };
                hold!(
                    self,
                    is_so,
                    "{press:?}: {offer:?}, {:?}, told {:?}",
                    self.trouble(),
                    self.told
                );
                let chat = self.state.shown_chat().unwrap();
                let call = chat.number(&ask).unwrap();
                let button = match press {
                    Press::Approve => InView::Approve(call),
                    _ => InView::Deny(call),
                };
                let label = self.state.control(&Focus::View(button)).unwrap().label;
                let word = if approves { "Approve" } else { "Deny" };
                let adds = match sends {
                    false => KEPT,
                    true if self.shown().len() > 1 => SENDS_ALL,
                    true => "",
                };
                let expected = format!("{word} {adds}");
                hold!(self, label == expected.trim_end(), "it says {label}");
            }
        }
    }
}

/// What an approval for always of `call` adds at the service: what it allows, and where, each context by what `share` is called for it.
fn rule_of(call: &Call, home: &Home, share: impl Fn(ContextId) -> &'static str) -> [String; 2] {
    let tool = &call.ask.call.name;
    let only = call.ask.target().filter(|_| tool == "start_subagent");
    let only = only.map_or(String::new(), |it| {
        format!(" when target is {}", path_of(it, share(it)))
    });
    let on = call.by.map_or(context(PSYOPS), |_| home.target);
    let on = path_of(on, share(on));
    [
        format!("Always allow \u{201c}{tool}{only}\u{201d}"),
        format!("Adds a rule to {on} and everything below it."),
    ]
}

fn decision(chosen: &Chosen) -> Decision {
    match chosen.approves.unwrap() {
        true => Decision::Approve {
            always: chosen.always,
        },
        false => Decision::Deny {
            note: chosen.note.clone(),
        },
    }
}

fn committed() -> Heard {
    Heard::Update(Update::Committed {
        agent: None,
        citations: Vec::new(),
    })
}

/// What is answered where a context is called `share`.
fn elsewhere(share: &'static str, request: &Request) -> Answer {
    WORLD.with_borrow_mut(|(world, known)| {
        let is_it = |it: &&(_, _, _)| it.0 == share && it.1 == *request;
        if let Some((.., answer)) = known.iter().find(is_it) {
            return answer.clone();
        }
        let contexts = &world.store.contexts;
        contexts.rename(&context(SHARE).to_string(), share).unwrap();
        let answer = world.answer(request).unwrap();
        known.push((share, request.clone(), answer.clone()));
        answer
    })
}

fn started() -> State {
    State::new(Start {
        location: Location::read(&chat_path(waiting())),
        is_live: true,
        ..Start::in_zone(Zone::UTC)
    })
}

fn say(interrupts: bool) -> Command {
    let said = message("go");
    let said = if interrupts {
        said.interrupting()
    } else {
        said
    };
    Command::Say(here(waiting()), said)
}

fn walk(life: &Life, depth: usize) -> usize {
    if depth == 0 {
        return 1;
    }
    life.steps()
        .into_iter()
        .map(|step| {
            let mut next = life.clone();
            next.does(step);
            walk(&next, depth - 1)
        })
        .sum()
}

fn beginnings() -> Vec<Life> {
    use Press::*;
    let press = |place, press| Step::Press(place, press);
    let mut one = Home::new();
    one.calls.pop();
    let one = Life::with(one);
    let main = [press(0, Approve)];
    // All but the last press, which sends them.
    let both = [
        press(0, Approve),
        press(0, Always),
        Step::Go(Place::Side),
        press(0, Note),
    ];
    let always = [press(0, Approve), Step::Go(Place::Side), press(0, Always)];
    let lost = Step::Lose { arrived: true };
    let deny = press(0, Deny);
    vec![
        one.clone().after(&[press(0, Always)]),
        one.clone().after(&[press(0, Always), press(0, Approve)]),
        one.clone().after(&[press(0, Approve), lost]),
        // For always, and cut off after the call gave something.
        one.after(&[
            press(0, Always),
            press(0, Approve),
            Step::Arrive,
            Step::Run,
            Step::Fail,
            Step::Read,
            Step::Read,
        ]),
        Life::new().after(&main),
        Life::new().after(&both),
        Life::new().after(&always),
        Life::new().after(&[&both[..], &[deny, Step::Arrive]].concat()),
        Life::new().after(&[&both[..], &[deny, lost]].concat()),
        // Given up, where another call has come by the id of one that may be decided.
        Life::new().after(&[
            press(0, Approve),
            Step::Go(Place::Side),
            press(0, Approve),
            Step::Go(Place::Main),
            Step::Theirs(Theirs::Swap),
            lost,
            Step::Read,
            Step::Dismiss,
        ]),
        // The sub-agent asks by the name that it had asked by, as the decisions are on their way, and nobody is told.
        Life::new().after(&[
            press(0, Approve),
            Step::Go(Place::Side),
            press(0, Approve),
            Step::Theirs(Theirs::Ask { same: true }),
        ]),
    ]
}

/// How many ways there are to end a walk.
const ENDINGS: usize = 4;

/// Walks on as it is drawn, and ends it.
fn walk_on(life: &Life, ending: usize, draws: &[Draw]) {
    let mut life = life.clone();
    life.ending = ending;
    for draw in draws {
        let mut next = life.steps();
        // These begin all of it anew, or are much of what can happen and least of what matters.
        if !draw.is_one_in(6, "anew") {
            next.retain(|step| {
                !matches!(
                    step,
                    Step::Restart { .. } | Step::Go(Place::Elsewhere) | Step::Theirs(_)
                )
            });
        }
        let is_due = |it: &Step| *it == Step::Read || life.sends(it);
        if !draw.is_one_in(3, "about") && next.iter().any(is_due) {
            next.retain(|step| matches!(step, Step::Read | Step::Press(..)));
        }
        life.does(draw.pick(&next));
    }
    life.ends_well();
}

/// `count` walks of `steps` steps on the average, from each beginning to each ending.
fn walk_long(count: u32, steps: usize) {
    let beginnings = beginnings();
    let ways = beginnings.len() * ENDINGS;
    walks(count, ways, 2 * steps, |way, draws| {
        walk_on(&beginnings[way / ENDINGS], way % ENDINGS, draws);
    });
    let (sent, sure, deaf) = (SENT.get(), SURE.get(), DEAF.get());
    let (blind, quiet, late) = (BLIND.get(), QUIET.get(), LATE.get());
    println!(
        "{sent} went, {sure} sure, {deaf} deaf; {blind} unknown calls, {quiet} told to nobody; {late} ends refused once"
    );
    assert!(sent > count as usize, "only {sent} were sent");
    // Nearly all had nothing to excuse as they went. The rest changed after the service had answered the read. What is let go
    // is met, but for the rarest, a call told to nobody, which has a test of its own.
    assert!(sure * 20 > sent * 19, "{sure} of {sent}");
    assert!(deaf * 10 > sent, "{deaf} of {sent}");
    assert!(blind > quiet, "{quiet} of {blind}");
}

#[test]
fn each_decision_is_the_person_s_own_and_goes_once_in_any_order_of_what_happens() {
    let walked = beginnings().iter().map(|life| walk(life, 3)).sum::<usize>();
    assert!(walked > 20_000, "only {walked} were walked");
}

#[test]
fn each_decision_is_the_person_s_own_and_goes_once_in_a_long_walk() {
    walk_long(1_500, 60);
}

/// A sub-agent asks once more by the name of a call that was decided, as the decisions are on their way, and the service tells
/// nobody. It takes the decision for that call, which the client can't prevent: the one thing that is let go though it heard
/// everything. About one walk in a thousand comes here.
#[test]
fn a_call_that_the_service_told_nobody_of_is_the_one_excuse_where_all_was_heard() {
    let mut life = Life::new().after(&[
        Step::Press(0, Press::Approve),
        Step::Go(Place::Side),
        Step::Press(0, Press::Deny),
    ]);
    for step in [
        Step::Theirs(Theirs::Ask { same: true }),
        Step::Lose { arrived: true },
    ] {
        assert!(life.steps().contains(&step), "{step:?}");
        life.does(step);
    }
    life.ends_well();
    assert_eq!((SENT.get(), BLIND.get(), QUIET.get()), (1, 1, 1));
}

/// The person's press waits for a read that takes too long, so they are told that nothing went. Then that read comes, as things were
/// before, and another window decides once more, of which this client hears nothing. Their next press goes by that read, as it
/// must where the way is slow, and the service refuses it. It says so, nothing went that they didn't see, and the press
/// after that goes. That is the one end of a walk that is let go though it was refused: about one in seven thousand.
#[test]
fn decisions_that_go_by_a_read_that_is_old_are_refused_once_and_go_then() {
    let mut life = Life::new().after(&[
        Step::Press(0, Press::Approve),
        Step::Press(0, Press::Always),
        Step::Go(Place::Side),
        Step::Press(0, Press::Note),
        Step::Press(0, Press::Deny),
        Step::Arrive,
    ]);
    let next = |same| Next { same, side: false };
    for step in [
        Step::Keep,
        Step::Ask(next(true)),
        Step::Go(Place::Main),
        Step::Theirs(Theirs::Next(next(false))),
        Step::Press(0, Press::Approve),
        Step::Late,
        Step::Theirs(Theirs::Swap),
        Step::ReadOld,
        Step::Theirs(Theirs::Next(next(true))),
    ] {
        assert!(life.steps().contains(&step), "{step:?}");
        life.does(step);
    }
    // It hears nothing as this ends.
    life.ending = 1;
    life.ends_well();
    assert_eq!(LATE.get(), 1);
}

/// Another window decides, and the sub-agent asks once more. The person's press waits for that call to be read again, as somebody moves
/// that agent's context. So nothing is sent, and what always would add is another thing by then. The call says that, since its box is empty
/// now, and not that it wasn't sent.
#[test]
fn a_box_that_is_emptied_as_its_call_is_asked_again_is_what_the_call_says() {
    let mut life = Life::new().after(&[
        Step::Press(0, Press::Approve),
        Step::Press(0, Press::Always),
        Step::Go(Place::Side),
        Step::Press(0, Press::Note),
    ]);
    for step in [
        Step::Theirs(Theirs::Next(Next {
            same: false,
            side: true,
        })),
        Step::Read,
        Step::Read,
        Step::Press(0, Press::Always),
        Step::Theirs(Theirs::Move),
        Step::Press(0, Press::Approve),
        Step::Read,
    ] {
        assert!(life.steps().contains(&step), "{step:?}");
        life.does(step);
    }
    let says = life.chosen().into_iter().map(|(_, it)| it.again);
    assert_eq!(says.collect::<Vec<_>>(), [Some(Again::AlwaysOther)]);
    life.ends_well();
}

/// The answer to the decisions fails before it says that the service has them, and the person puts that doubt away while no call
/// shows. The read that shows the calls again asks for the one again whose press sent them, as no answer came to it. Only then does
/// the client read that a context is called something else, which empties the box on the other and asks for that one too. So each
/// says a reason of its own, the note stays, and nothing goes until the person decides both.
#[test]
fn calls_that_show_again_after_the_doubt_was_put_away_each_say_why_they_are_asked_again() {
    let mut life = Life::new().after(&[
        Step::Press(0, Press::Approve),
        Step::Press(0, Press::Always),
        Step::Go(Place::Side),
        Step::Press(0, Press::Note),
        Step::Press(0, Press::Deny),
        Step::Arrive,
    ]);
    life.does_each(&[
        Step::Go(Place::Main),
        Step::Cut,
        Step::Say { interrupts: false },
        Step::Lose { arrived: true },
        Step::Fail,
        Step::Dismiss,
        Step::Theirs(Theirs::Rename),
        Step::Read,
    ]);
    let chosen = life.chosen().into_iter().map(|(_, it)| it);
    let says = chosen.map(|it| (it.approves, it.again, it.note));
    let expected = [
        (None, Some(Again::AlwaysOther), String::new()),
        (None, Some(Again::NoAnswer), "no".to_owned()),
    ];
    assert_eq!(says.collect::<Vec<_>>(), expected);
    let said = life.trouble();
    let is_told = matches!(said, Some(Trouble::AlwaysOtherwise { .. }));
    assert!(is_told, "{said:?}");
    assert!(!life.is_busy(), "something goes");
    assert_eq!(SENT.get(), 1, "they went once, by the person's press");
    life.ends_well();
    assert_eq!(SENT.get(), 2, "they go again by the next press alone");
}

/// A context is renamed as the client hears nothing, and only one of the two names that a rule is told by was read again since. The
/// rule is the one that the person was told of all the same, as it goes by the contexts' ids.
#[test]
fn a_rule_is_the_same_where_one_of_its_contexts_is_told_by_the_name_it_had() {
    use Press::{Always, Approve, Deny};
    let press = Step::Press;
    let mut life = Life::new();
    life.does_each(&[
        press(0, Approve),
        press(0, Always),
        Step::Go(Place::Side),
        press(0, Deny),
        Step::Read,
        Step::Arrive,
        Step::Go(Place::Main),
        Step::Say { interrupts: false },
        Step::Lose { arrived: true },
        Step::Run,
        Step::Fail,
        Step::Dismiss,
        Step::Theirs(Theirs::Rename),
        Step::Read,
        press(0, Always),
        Step::Read,
        press(0, Approve),
        Step::Go(Place::Side),
        Step::Read,
        press(0, Deny),
        Step::Read,
        Step::Stop { arrived: true },
    ]);
    let [label, adds] = life.made[0].adds.clone().unwrap();
    assert!(label.ends_with("target is share\u{201d}"), "{label}");
    assert!(adds.starts_with("Adds a rule to shared/psyops "), "{adds}");
    assert_eq!((SENT.get(), BLIND.get()), (2, 0));
    life.ends_well();
}

/// Two calls of the sub-agent wait, and none of the main agent's. So the client has read the rules of the context that the sub-agent
/// works over, and of no other: what always would add where that agent goes next it doesn't know until it has read that too.
fn both_of_the_sub_agent() -> Life {
    let mut life = Life::new();
    life.does_each(&[
        Step::Go(Place::Side),
        Step::Theirs(Theirs::Next(Next {
            same: false,
            side: true,
        })),
        Step::Theirs(Theirs::Ask { same: false }),
        Step::Tell,
    ]);
    life.settle();
    assert_eq!(life.offered().len(), 2);
    life
}

/// A person denies a call and ticks always beside that, and somebody moves its agent's context before they send. The denial goes as it
/// was made, and adds no rule, so where one would go by now is nothing that they missed.
#[test]
fn a_denial_goes_as_it_was_made_whatever_its_box_would_add_by_then() {
    let mut life = both_of_the_sub_agent();
    life.does_each(&[
        Step::Press(1, Press::Deny),
        Step::Press(1, Press::Note),
        Step::Press(1, Press::Always),
        Step::Theirs(Theirs::Move),
        Step::Press(0, Press::Approve),
    ]);
    let note = "no".to_owned();
    let [approved, denied] = [Decision::Approve { always: false }, Decision::Deny { note }];
    assert_eq!(life.reads_and_sends(), Some(vec![approved, denied]));
    life.does(Step::Arrive);
    assert_eq!(BLIND.get(), 0, "nothing is excused");
    life.ends_well();
}

/// The same where the call is approved: its rule would go somewhere else than the person was told as they ticked the box. The read
/// that the press waits for shows that, whether or not the client knows yet what a rule would do there. So nothing goes, the box is empty
/// with a word, and what goes by the next press adds no rule. So it is where they had denied it first, and turned that round after the
/// move, and where the press that sends them denies the other call.
#[test]
fn an_approval_for_always_never_goes_with_a_rule_for_a_place_that_nobody_was_told_of() {
    use Press::{Always, Approve, Deny};
    let press = Step::Press;
    let moves = Step::Theirs(Theirs::Move);
    let (main, side) = (Step::Go(Place::Main), Step::Go(Place::Side));
    let known: [&[Step]; 3] = [
        &[
            press(0, Approve),
            side,
            press(0, Always),
            moves,
            press(0, Approve),
        ],
        &[
            side,
            press(0, Approve),
            press(0, Always),
            moves,
            main,
            press(0, Approve),
        ],
        &[
            side,
            press(0, Deny),
            press(0, Always),
            moves,
            press(0, Approve),
            main,
            press(0, Approve),
        ],
    ];
    let unknown: [&[Step]; 3] = [
        &[
            press(1, Approve),
            press(0, Always),
            moves,
            press(0, Approve),
        ],
        &[
            press(1, Approve),
            press(1, Always),
            moves,
            press(0, Approve),
        ],
        &[
            press(1, Deny),
            press(1, Always),
            moves,
            press(1, Approve),
            press(0, Approve),
        ],
    ];
    let known = known.map(|steps| (Life::new(), steps));
    let denies: &[Step] = &[press(1, Approve), press(1, Always), moves, press(0, Deny)];
    let unknown = unknown.into_iter().chain([denies]);
    let unknown = unknown.map(|steps| (both_of_the_sub_agent(), steps));
    for (mut life, steps) in known.into_iter().chain(unknown) {
        life.does_each(steps);
        assert!(life.pressed.is_some(), "{steps:?}: it was to go");
        assert_eq!(life.reads_and_sends(), None, "{steps:?}");
        let said = life.trouble();
        let is_told = matches!(said, Some(Trouble::AlwaysOtherwise { .. }));
        assert!(is_told, "{steps:?}: {said:?}");
        assert!(!life.chosen().iter().any(|it| it.1.always), "{steps:?}");
        let approved = Decision::Approve { always: false };
        let both = if steps == denies {
            life.does_each(&[press(1, Approve), press(0, Deny)]);
            let note = String::new();
            [Decision::Deny { note }, approved]
        } else {
            life.decides();
            [approved.clone(), approved]
        };
        assert_eq!(life.reads_and_sends(), Some(both.to_vec()), "{steps:?}");
        life.does(Step::Arrive);
        assert_eq!(BLIND.get(), 0, "{steps:?}: nothing is excused");
        life.ends_well();
    }
}

/// Where the client had heard of the move before the person turned their denial round, the box was empty by then.
#[test]
fn a_box_beside_a_denial_is_emptied_before_that_can_become_an_approval() {
    let mut life = both_of_the_sub_agent();
    life.does_each(&[
        Step::Press(1, Press::Deny),
        Step::Press(1, Press::Always),
        Step::Theirs(Theirs::Move),
        Step::Tell,
    ]);
    life.settle();
    assert!(!life.chosen()[1].1.always);
    let said = life.trouble();
    let is_told = matches!(said, Some(Trouble::AlwaysOtherwise { .. }));
    assert!(is_told, "{said:?}");
    life.does_each(&[
        Step::Press(1, Press::Approve),
        Step::Press(0, Press::Approve),
    ]);
    let both = vec![Decision::Approve { always: false }; 2];
    assert_eq!(life.reads_and_sends(), Some(both));
    life.ends_well();
}

/// No answer comes to the decisions on two calls, the one whose press sent them goes, and the person puts the doubt away. The other
/// is asked again at once, so that a press sends it, and not the one that waits no more. The service lets no call go alone, so no
/// walk comes here.
#[test]
fn the_call_that_still_waits_is_asked_again_where_the_one_that_sent_them_all_went() {
    let mut life = Life::new().after(&[
        Step::Press(0, Press::Approve),
        Step::Go(Place::Side),
        Step::Press(0, Press::Deny),
    ]);
    life.does_each(&[Step::Lose { arrived: false }]);
    let home = Rc::make_mut(&mut life.home);
    home.calls.pop();
    home.side.push(vec![returned(own_name(SIDE), "[]")]);
    life.changes();
    life.does_each(&[Step::Read, Step::Read, Step::Dismiss, Step::Go(Place::Main)]);
    let [ask] = &life.shown()[..] else {
        panic!("{:?}", life.shown());
    };
    let offer = life.press(ask, Press::Approve);
    assert!(matches!(offer, Some(Ok(Command::Decide(..)))), "{offer:?}");
    life.ends_well();
}

mod stress {
    use super::*;

    #[test]
    fn each_decision_is_the_person_s_own_and_goes_once_in_longer_walks() {
        let walked = beginnings().iter().map(|life| walk(life, 4)).sum::<usize>();
        assert!(walked > 300_000, "only {walked} were walked");
        walk_long(20_000, 90);
    }
}
