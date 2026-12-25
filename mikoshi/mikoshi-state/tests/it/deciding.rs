//! No decision reaches the service that the person didn't make on that very call, none is sent twice without a word, and
//! what became of one is never said without being known, whatever comes when.
//!
//! A made-up service holds a session with two calls that wait, one of them a sub-agent's. Every order of three steps from
//! each of ten beginnings is walked, and 1,500 walks of 60 steps go on from those at random, each of which ends with the
//! person deciding once more. The stress tests go a step deeper, and walk 20,000 of 90. A walk that fails names its seed and
//! its steps.
//!
//! The steps are what a person does (choose, write a note, send, say something, stop, dismiss, read again, go elsewhere and
//! back, start the client anew), what becomes of what they sent (it arrives, is refused, or gets no answer, whether it
//! arrived or not), what the answer does until it ends, fails or breaks off, what is read (as it is, as it was, or not at
//! all), what the client hears or misses of it, and what another window does to the calls.
//!
//! After each step it holds that
//!
//! - what is sent is what the person chose, on each call that shows, and the service takes each for the very call that it was
//!   chosen on, for always only with the rule that was said before;
//! - nothing goes again while nobody knows whether it arrived, which only a read, or the person, ends;
//! - a choice stays until the service has it, or there is a word that says how many went and which may have arrived;
//! - nothing is sent while the calls are known to be old, and the button says why;
//! - a call is said to be of the agent that made it, or of nobody known;
//! - a press that was meant for what showed before does nothing.
//!
//! The service decides as Mikoshi's `matchDecisions` and `Resume` do (domain/chat/interactions.go at ce3a365): by the name
//! that the model gave a call, one decision for all that wait by it, and none at all unless every one is decided. It is
//! simpler where that shows nothing else, and goes further where the client must hold all the same: a lease is held or not, and has no time; an answer keeps all it decided in one
//! turn, where Mikoshi keeps a sub-agent's as that goes on; a sub-agent that ended may ask again; one call
//! can go alone, or change; and what another window decides is kept at once.
//!
//! One thing the client can't prevent, and the walk lets go and counts: a call that another of its name replaced, of which
//! nobody had told the client as it sent (S12 in context/mikoshi.md).
//!
//! What it leaves out:
//!
//! - whether a call that was approved ran before its answer was cut off, which no read tells, so the words for a decision
//!   that seems not to have arrived say that it may have;
//! - how often a session is looked at before it is said that the decisions seem not to have arrived (`decisions` has that);
//! - that a restart forgets what was chosen and what isn't known;
//! - calls that can't be read, contexts and rules that change or can't be read, sub-agents that start others, and a
//!   sub-agent that works beside calls that wait;
//! - an event of an answer that is lost by itself: an answer is heard to a point, and not after it;
//! - the words of a message, which `kept` follows.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use mikoshi_domain::chat::answer::{Ending, Reason, Update};
use mikoshi_domain::chat::{Decided, Decision, Pending};
use mikoshi_domain::events::{self, Happening};
use mikoshi_domain::id::{ContextId, SubagentId};
use mikoshi_domain::time::Zone;
use mikoshi_fixture::answers::SHARE as IN;
use mikoshi_fixture::chat::{
    Held, answered, asked, called, child, child_transcript, launched, numbered, pending, queued,
    returned, transcript, turn,
};
use mikoshi_state::command::{Command, Field, NoticeKey, Refusal};
use mikoshi_state::decisions::Chosen;
use mikoshi_state::focus::{Focus, InView};
use mikoshi_state::kit::controls::Kind;
use mikoshi_state::location::Location;
use mikoshi_state::request::{Answer, Heard, Listen, Request, Source, Trouble, Wait};
use mikoshi_state::state::{Start, State};
use mikoshi_state::view::View;

use crate::support::chat::{
    agent, chat_path, ended, happened, hear, here, message, parse, paused, plain, posts,
    the_events, took, waiting, waits,
};
use crate::support::states::Dice;
use crate::support::{Frame, PSYOPS, SHARE, TOUR, World, context, gave_up, refusal, silence};

/// The main agent, or the sub-agent.
type Agent = Option<SubagentId>;

/// Something that happens next.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    /// The person presses this on one of the calls that show, by its place.
    Press(usize, Press),
    /// They send what they chose.
    Send,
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
    /// The connection that events come by goes for good, and comes back.
    Cut,
    Connect,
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
    /// Another call by the name of the first comes beside it.
    Twin,
    /// The last goes alone, and comes back as it was.
    Drop,
    Back,
    /// The sub-agent works over another context.
    Move,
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

thread_local! {
    /// What the rest of the world answers, which doesn't change.
    static WORLD: RefCell<(World, Vec<(Request, Answer)>)> = RefCell::new((World::new(), Vec::new()));
    /// How often the service took a decision for a call that the person hadn't chosen on, since nobody had told the client.
    static BLIND: Cell<usize> = const { Cell::new(0) };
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
}

/// A choice as the person made it.
#[derive(Clone, Debug, PartialEq)]
struct Made {
    ask: Pending,
    chosen: Chosen,
    /// What they were told that always adds, as they ticked it.
    adds: Option<[String; 2]>,
    /// How old the reading was that they ticked it on.
    ticked: u32,
    /// Whether it was sent, and nobody has said since that the service refused it.
    may_have_arrived: bool,
    /// The same of an earlier time that it was sent.
    may_have_before: bool,
    /// Whether they were told since that it may be sent again.
    is_cleared: bool,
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
    is_cut: bool,
    /// A call that went, and may come back.
    gone: Option<Call>,
    /// When it was last told that what waits may have changed, until a read that was asked for since says what does.
    told: Option<u32>,
    now: u32,
    /// When what shows of the calls was so at the service.
    read: u32,
    /// When what waits last changed, and when the last decisions were sent.
    changed: u32,
    sent: u32,
    /// Whether something had changed as they were sent that the client hadn't been told of, or it was cut off.
    was_untold: bool,
    next: u32,
    seed: u64,
    trail: Vec<Step>,
}

/// Fails the walk, with the way there.
macro_rules! hold {
    ($life:expr, $holds:expr, $($said:tt)+) => {
        assert!($holds, "{}: seed {}, {:?}", format!($($said)+), $life.seed, $life.trail)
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

fn path_of(of: ContextId) -> &'static str {
    [(SHARE, "share"), (TOUR, "tour"), (PSYOPS, "share/psyops")]
        .into_iter()
        .find_map(|(number, path)| (context(number) == of).then_some(path))
        .unwrap()
}

impl Home {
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

    /// One call gets its result alone.
    fn returns(&mut self, call: &Call) {
        let name = call.ask.call.id.as_str();
        match call.by {
            None => self.main.push(vec![returned(name, "{}")]),
            Some(_) => self.side.push(vec![returned(own_name(name), "[]")]),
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
            is_cut: false,
            gone: None,
            told: None,
            now: 1,
            read: 0,
            changed: 0,
            sent: 0,
            was_untold: false,
            next: 100,
            seed: 0,
            trail: Vec::new(),
        };
        life.settle();
        life.state.events();
        life
    }

    fn after(mut self, steps: &[Step]) -> Self {
        for step in steps {
            if *step == Step::Send {
                self.settle();
            }
            self.does(*step);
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
            let verdict = InView::Verdict(chat.number(ask).unwrap());
            self.state.control(&Focus::View(verdict)).is_some()
        };
        self.shown().into_iter().filter(is_there).collect()
    }

    /// What a press on a call does now, where there is something to press.
    fn press(&self, ask: &Pending, press: Press) -> Option<Result<Command, Refusal>> {
        let call = self.state.chat(waiting())?.number(ask)?;
        let control = |of| self.state.control(&Focus::View(of));
        match press {
            Press::Approve | Press::Deny => match control(InView::Verdict(call))?.kind {
                Kind::Choice { options, .. } => {
                    Some(options[usize::from(press == Press::Deny)].1.clone())
                }
                other => panic!("{other:?}"),
            },
            Press::Always => match control(InView::Always(call))?.kind {
                Kind::Check { toggle, .. } => Some(toggle),
                other => panic!("{other:?}"),
            },
            Press::Note => {
                control(InView::Note(call))?;
                let write = Command::Write(Field::Note(call), "no".to_owned());
                Some(self.state.check(&write).map(|()| write))
            }
        }
    }

    /// What the button that sends them does, where it is there.
    fn offer(&self) -> Option<Result<Command, Refusal>> {
        if self.place() == Place::Elsewhere {
            return None;
        }
        let decide = self.state.control(&Focus::View(InView::Decide))?;
        decide.kind.click().cloned()
    }

    /// What is on its way and has no answer yet.
    fn on_its_way(&self) -> Option<Listen> {
        let answer = self.run.as_ref().and_then(|it| it.listen.as_ref());
        let mut posts = posts(&self.state).into_iter();
        posts.find(|it| Some(it) != answer)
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

    fn is_in_doubt(&self) -> bool {
        self.trouble().is_some_and(Trouble::may_be_done)
    }

    /// Answers whatever isn't of the session, and notes what each read of it would find that is sent now.
    fn answers_others(&mut self) {
        let is_its = |wait: &Wait| match &wait.request {
            Request::Session(_, id) | Request::Subagent(_, id, _) => *id == waiting(),
            _ => false,
        };
        loop {
            let waits = self.state.waits_for().into_iter();
            let Some(wait) = waits.into_iter().find(|it| !is_its(it)) else {
                break;
            };
            let answer = elsewhere(&wait.request);
            self.state.answer(&wait, answer);
        }
        let before = std::mem::take(&mut self.asked);
        let reads = self.state.waits_for().into_iter();
        let reads = reads.map(|wait| {
            let known = before.iter().find(|(known, ..)| *known == wait);
            let (at, home) = known.map_or((self.now, &self.home), |(_, at, home)| (*at, home));
            (wait, at, Rc::clone(home))
        });
        self.asked = reads.collect();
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
        if matches!(self.offer(), Some(Ok(_))) {
            steps.push(Send);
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
        steps.push(Restart { arrived: false });
        if self.on_its_way().is_some_and(|post| self.is_taken(&post)) {
            steps.extend([Stop { arrived: true }, Restart { arrived: true }]);
        }
        if self.is_cut {
            steps.push(Connect);
        } else {
            steps.push(Cut);
            if !self.news.is_empty() {
                steps.extend([Tell, Gap]);
            }
        }
        if self.run.is_none() {
            use self::Theirs::{Back, Decide, Drop, Move, Next, Swap, Twin};
            if self.gone.is_some() {
                steps.push(Theirs(Back));
            }
            if self.home.calls.is_empty() {
                steps.extend(NEXT.map(|next| Theirs(Next(next))));
            } else {
                steps.extend(NEXT.map(|next| Theirs(Next(next))));
                steps.extend([Decide, Swap, Drop].map(Theirs));
                if self.home.calls.len() < 3 {
                    steps.push(Theirs(Twin));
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
                    steps.extend([Run, Keep]);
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
        let before = self.chosen();
        let offers: Vec<Command> = self
            .offered()
            .iter()
            .flat_map(|ask| {
                [Press::Approve, Press::Deny, Press::Always].map(|press| self.press(ask, press))
            })
            .chain([self.offer()])
            .flatten()
            .flatten()
            .collect();
        let was_in_doubt = self.is_in_doubt();
        // A sub-agent's turns say nothing of what waits.
        let is_read = matches!(step, Step::Read | Step::ReadOld)
            && matches!(self.asked[0].0.request, Request::Session(..));
        self.now += 1;
        self.trail.push(step);
        self.happens(step);
        self.answers_others();
        self.check_told(step, is_read, was_in_doubt);
        self.check(&before, &offers);
    }

    /// Whatever happened, once all of it is heard the person knows where they are, and can go on: by deciding, or where two
    /// calls share a name, by a message that denies them.
    fn ends_well(&mut self) {
        if self.is_cut {
            self.does(Step::Connect);
        }
        for _ in 0..50 {
            let next = if self.on_its_way().is_some() {
                Step::Arrive
            } else if self.is_heard() {
                let is_deciding = self.run.as_ref().is_some_and(|it| !it.does.is_empty());
                if is_deciding { Step::Keep } else { Step::End }
            } else if self.run.is_some() {
                Step::Notice { keeps: false }
            } else if !self.news.is_empty() {
                Step::Tell
            } else if !self.asked.is_empty() {
                Step::Read
            } else if self.place() != Place::Main {
                Step::Go(Place::Main)
            } else if self.state.control(&Focus::View(InView::Reload)).is_some() {
                // Where a read has failed there is a button to read it again.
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
        let shown = self.shown();
        hold!(
            self,
            shown.iter().eq(self.home.calls.iter().map(|it| &it.ask)),
            "{shown:?} shows"
        );
        if shown.is_empty() {
            return;
        }
        if !self.state.chat(waiting()).unwrap().takes_all_choices() {
            self.does(Step::Say { interrupts: true });
            self.does(Step::Arrive);
            hold!(self, self.run.is_some(), "it denies nothing");
            return;
        }
        for place in [Place::Main, Place::Side] {
            if self.place() != place {
                self.does(Step::Go(place));
                self.settle();
            }
            for at in 0..self.offered().len() {
                if self
                    .chosen()
                    .iter()
                    .any(|(ask, chosen)| *ask == self.offered()[at] && chosen.approves.is_none())
                {
                    self.does(Step::Press(at, Press::Approve));
                }
            }
        }
        hold!(
            self,
            matches!(self.offer(), Some(Ok(_))),
            "{:?}",
            self.offer()
        );
        self.does(Step::Send);
        self.does(Step::Arrive);
        hold!(
            self,
            self.run.as_ref().is_some_and(|it| it.is_theirs),
            "it was refused"
        );
    }

    fn happens(&mut self, step: Step) {
        match step {
            Step::Press(place, press) => self.presses(place, press),
            Step::Send => self.sends(),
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
            Step::Reload => assert_eq!(self.state.run(Command::Reload), Ok(())),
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
                (self.is_cut, self.told) = (false, None);
            }
            Step::Tell => {
                let events = the_events(&self.state);
                let told = std::mem::take(&mut self.news).into_iter().map(happened);
                hear(&mut self.state, &events, told);
                self.told = Some(self.now);
            }
            Step::Gap | Step::Connect => {
                let missed = step == Step::Gap;
                let events = the_events(&self.state);
                let connected = events::Heard::Connected { missed };
                hear(&mut self.state, &events, [Heard::Events(connected)]);
                self.news.clear();
                self.is_cut = false;
                self.told = Some(self.now);
            }
            Step::Cut => {
                let events = the_events(&self.state);
                let lost = events::Heard::Lost(silence());
                hear(&mut self.state, &events, [Heard::Events(lost)]);
                self.is_cut = true;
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
            Theirs::Drop => {
                let home = Rc::make_mut(&mut self.home);
                let gone = home.calls.pop().unwrap();
                home.returns(&gone);
                self.gone = Some(gone);
            }
            Theirs::Back => {
                let back = self.gone.take().unwrap();
                Rc::make_mut(&mut self.home).ask(back);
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
        assert_eq!(self.state.run(command), Ok(()));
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
            });
            self.made.len() - 1
        });
        let made = &mut self.made[place];
        match press {
            Press::Approve => made.chosen.approves = Some(true),
            Press::Deny => {
                made.chosen.approves = Some(false);
                made.adds = None;
            }
            Press::Always => {
                made.ticked = self.read;
                made.adds = if made.adds.is_some() {
                    None
                } else {
                    Some(said)
                }
            }
            Press::Note => made.chosen.note = "no".to_owned(),
        }
        made.chosen.always = made.adds.is_some();
    }

    fn sends(&mut self) {
        let send = self.offer().unwrap().unwrap();
        let Command::Decide(_, decided) = &send else {
            panic!("{send:?}")
        };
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
        for own in &mut self.made {
            own.is_cleared = false;
            own.may_have_before = own.may_have_arrived;
            own.may_have_arrived = true;
        }
        self.sent = self.now;
        self.was_untold = self.is_cut || !self.news.is_empty();
        SENT.set(SENT.get() + 1);
        let count = posts(&self.state).len();
        assert_eq!(self.state.run(send.clone()), Ok(()));
        hold!(self, self.state.run(send).is_err(), "it is pressed twice");
        assert_eq!(posts(&self.state).len(), count + 1);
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
                let said = own.adds.as_ref().is_none_or(|said| {
                    let [label, adds] = rule_of(call, &self.home);
                    said[0] == label && said[1].starts_with(&adds)
                });
                *taken == decision(&own.chosen) && said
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

    fn runs(&mut self) {
        let run = self.run.as_ref().unwrap();
        let mut told = Vec::new();
        for (call, decision) in run.does.iter().filter(|(call, _)| call.by.is_none()) {
            told.push(Heard::Update(Update::Returned {
                agent: None,
                call: call.ask.call.id.clone(),
                output: "{}".to_owned(),
            }));
            if call.ask.call.name == "start_subagent"
                && matches!(decision, Decision::Approve { .. })
            {
                told.push(Heard::Update(Update::Started {
                    agent: agent(),
                    call: call.ask.call.id.clone(),
                    target: call.ask.target().unwrap(),
                    name: None,
                }));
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
        if matches!(wait.request, Request::Session(..)) && step != Step::Miss {
            self.read = if step == Step::Read { self.now } else { at };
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
        let trouble = self.trouble().cloned();
        self.takes_back(trouble.as_ref());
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
                .filter(|it| it.chosen != Chosen::default())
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
    fn takes_back(&mut self, trouble: Option<&Trouble>) {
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
            let is_told = matches!(trouble, Some(Trouble::AlwaysOtherwise { .. }));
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
                self.changed > ticked,
                "always is taken back, and nothing has changed"
            );
            self.made[own].adds = None;
            self.made[own].chosen.always = false;
        }
    }

    fn check(&self, before: &[(Pending, Chosen)], offers: &[Command]) {
        for call in &self.home.calls {
            let chat = self
                .state
                .chat(waiting())
                .filter(|_| self.shown().contains(&call.ask));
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
                Command::Choose(_, ask, _) => now.iter().any(|(own, _)| own == ask),
                _ => now == before,
            };
            hold!(self, is_so, "a press on what showed before does {offer:?}");
        }
        let chat = self.state.chat(waiting());
        let is_free = !self.is_busy() && !self.is_in_doubt();
        if let Some(offer) = self.offer() {
            let chat = chat.unwrap();
            let is_old = chat.thread().is_reading() || self.told.is_some();
            let is_stale = chat.stale().is_some();
            let is_whole =
                now.iter().all(|(_, chosen)| chosen.approves.is_some()) && chat.takes_all_choices();
            let is_so = match &offer {
                Ok(_) => is_free && is_whole && !is_old && !is_stale,
                // That ends by itself, or once the person reads it again.
                Err(Refusal::CallsReading) => is_free && is_whole && !self.asked.is_empty(),
                Err(Refusal::CallsOld) => is_free && is_whole && is_stale,
                Err(_) => !is_free || !is_whole,
            };
            hold!(self, is_so, "{offer:?}, told {:?}", self.told);
        }
    }
}

/// What an approval for always of `call` adds at the service: what it allows, and where.
fn rule_of(call: &Call, home: &Home) -> [String; 2] {
    let tool = &call.ask.call.name;
    let only = call.ask.target().filter(|_| tool == "start_subagent");
    let only = only.map_or(String::new(), |it| {
        format!(" when target is {}", path_of(it))
    });
    let on = path_of(call.by.map_or(context(PSYOPS), |_| home.target));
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

fn elsewhere(request: &Request) -> Answer {
    WORLD.with_borrow_mut(|(world, known)| {
        if let Some((_, answer)) = known.iter().find(|(asked, _)| asked == request) {
            return answer.clone();
        }
        let answer = world.answer(request).unwrap();
        known.push((request.clone(), answer.clone()));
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
        .map(|step| walk(&life.clone().after(&[step]), depth - 1))
        .sum()
}

fn beginnings() -> Vec<Life> {
    use Press::*;
    let press = |place, press| Step::Press(place, press);
    let mut one = Home::new();
    one.calls.pop();
    let one = Life::with(one);
    let main = [press(0, Approve)];
    let both = [
        press(0, Approve),
        press(0, Always),
        Step::Go(Place::Side),
        press(0, Deny),
        press(0, Note),
    ];
    let always = [
        press(0, Approve),
        Step::Go(Place::Side),
        press(0, Approve),
        press(0, Always),
    ];
    let lost = Step::Lose { arrived: true };
    vec![
        one.clone().after(&[press(0, Approve)]),
        one.clone()
            .after(&[press(0, Approve), press(0, Always), Step::Send]),
        one.clone().after(&[press(0, Approve), Step::Send, lost]),
        // For always, and cut off after the call gave something.
        one.after(&[
            press(0, Approve),
            press(0, Always),
            Step::Send,
            Step::Arrive,
            Step::Run,
            Step::Fail,
            Step::Read,
            Step::Read,
        ]),
        Life::new().after(&main),
        Life::new().after(&both),
        Life::new().after(&always),
        Life::new().after(&[&both[..], &[Step::Send, Step::Arrive]].concat()),
        Life::new().after(&[&both[..], &[Step::Send, lost]].concat()),
        // Given up, where another call has come by the id of one that may be decided.
        Life::new().after(&[
            press(0, Approve),
            Step::Go(Place::Side),
            press(0, Approve),
            Step::Go(Place::Main),
            Step::Send,
            Step::Theirs(Theirs::Swap),
            lost,
            Step::Read,
            Step::Dismiss,
        ]),
    ]
}

/// Walks on at random, and ends it.
fn walk_on(life: &Life, seed: u64, steps: usize) -> Life {
    let mut dice = Dice(seed);
    let mut life = life.clone();
    life.seed = seed;
    for _ in 0..steps {
        let mut next = life.steps();
        // These begin all of it anew, or are much of what can happen and least of what matters.
        if dice.roll(6) > 0 {
            next.retain(|step| {
                !matches!(
                    step,
                    Step::Restart { .. } | Step::Go(Place::Elsewhere) | Step::Theirs(_)
                )
            });
        }
        if dice.roll(3) > 0 && next.iter().any(|it| matches!(it, Step::Send | Step::Read)) {
            next.retain(|step| matches!(step, Step::Send | Step::Read | Step::Press(..)));
        }
        life.does(next[dice.roll(next.len())]);
    }
    life.ends_well();
    life
}

/// `count` walks of `steps` steps, from each beginning in turn.
fn walk_long(count: u64, steps: usize) {
    for (seed, life) in (1..=count).zip(beginnings().iter().cycle()) {
        walk_on(life, seed, steps);
    }
    let (sent, blind) = (SENT.get(), BLIND.get());
    assert!(sent as u64 > count, "only {sent} were sent");
    // What is let go because nobody could know is a small part, and is met.
    assert!(blind > 0 && blind * 10 < sent, "{blind} of {sent}");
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

mod stress {
    use super::*;

    #[test]
    fn each_decision_is_the_person_s_own_and_goes_once_in_longer_walks() {
        let walked = beginnings().iter().map(|life| walk(life, 4)).sum::<usize>();
        assert!(walked > 300_000, "only {walked} were walked");
        walk_long(20_000, 90);
    }
}
