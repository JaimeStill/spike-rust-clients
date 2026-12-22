//! What a person wrote is never lost and never sent twice, and what an answer committed stays, whatever comes when.
//!
//! A made-up service holds one session. Every order of what a person does and what the service answers is walked to a
//! depth, and longer ones at random, and what is written is looked for after each step: in a draft, on its way, or at
//! the service.

use std::cell::RefCell;

use mikoshi_domain::chat::answer::{Ending, Reason};
use mikoshi_fixture::answers::SHARE as IN;
use mikoshi_fixture::chat::{Held, SESSION, answered, asked, numbered, queued, transcript, turn};
use mikoshi_state::chat::Standing;
use mikoshi_state::command::{Command, Field, Refusal};
use mikoshi_state::focus::{Focus, InView};
use mikoshi_state::kit::controls::Kind;
use mikoshi_state::location::Location;
use mikoshi_state::request::{Answer, Heard, Listen, Request, Source, Trouble};
use mikoshi_state::state::{Start, State};

use crate::support::chat::{
    chat_path, committed, ended, hear, parse, plain, posts, quiet, said, text, took, waits,
};
use crate::support::states::{Dice, at};
use crate::support::{PSYOPS, TOUR, World, context, refusal, silence};

/// Something that happens next.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    /// The person writes a word more.
    Write,
    /// They send it, with the key that waits its turn or the one that interrupts, and press it twice.
    Send { interrupts: bool },
    /// They stop what is under way. What had no answer yet had arrived, or not.
    Stop { arrived: bool },
    /// They go to one of the [`places`].
    Go(usize),
    /// The service refuses the message that is on its way.
    Refuse,
    /// Its answer is lost, whether it arrived or not.
    Lose { arrived: bool },
    /// It waits in the service's queue.
    Queue,
    /// Its answer starts, and takes what waited before it.
    Start,
    /// The answer takes the next message that waits.
    Take,
    /// It says a word.
    Say,
    /// It commits a turn.
    Commit,
    /// It ends as it should.
    End,
    /// It fails.
    Fail,
    /// Its connection breaks.
    Break,
    /// The session is read.
    Read,
    /// It can't be read.
    Miss,
}

/// The session that the tests write in, another, the list they are in, another context's, and home.
fn places() -> [String; 5] {
    [
        chat_path(quiet()),
        chat_path(plain()),
        format!("{}/chat", at(PSYOPS)),
        format!("{}/chat", at(TOUR)),
        "/".to_owned(),
    ]
}

thread_local! {
    /// What the rest of the world answers, which doesn't change.
    static WORLD: RefCell<(World, Vec<(Request, Answer)>)> = RefCell::new((World::new(), Vec::new()));
}

/// The client, and the service it can't see into.
#[derive(Clone)]
struct Life {
    state: State,
    /// The turns that the service keeps, what waits there, and what the answer under way took.
    turns: Vec<String>,
    queued: Vec<(u32, String)>,
    taken: Vec<(u32, String)>,
    /// What the answer has said since its last commit.
    words: String,
    answer: Option<Listen>,
    /// Every word written, and every one committed.
    written: Vec<String>,
    committed: Vec<String>,
    /// Those a person sent again after being told that they may have arrived.
    risked: Vec<String>,
    next: u32,
    trail: Vec<Step>,
}

impl Life {
    fn new() -> Self {
        let state = State::new(Start {
            location: Location::read(&places()[0]),
            ..Start::default()
        });
        let mut life = Self {
            state,
            turns: vec![turn(1, &[asked("Hello?"), answered("Yes.")])],
            queued: Vec::new(),
            taken: Vec::new(),
            words: String::new(),
            answer: None,
            written: Vec::new(),
            committed: Vec::new(),
            risked: Vec::new(),
            next: 1,
            trail: Vec::new(),
        };
        life.settle();
        life
    }

    fn number(&mut self) -> u32 {
        self.next += 1;
        self.next
    }

    /// What a read of the session gives.
    fn session(&self) -> Answer {
        let queued = self.taken.iter().chain(&self.queued);
        let held = Held {
            turns: self.turns.clone(),
            queued: queued.map(|(id, text)| queued_as(*id, text)).collect(),
            ..Held::default()
        };
        let read = transcript(SESSION, &held).replace(IN, &context(PSYOPS).to_string());
        Answer::Session(Box::new(Ok(parse(&read))))
    }

    /// Answers what isn't the session, and with `reads` that too.
    fn answers(&mut self, reads: Option<bool>) -> bool {
        let mut has_read = false;
        while let Some(wait) = self
            .state
            .waits_for()
            .into_iter()
            .find(|wait| reads.is_some() || !is_the_session(&wait.request))
        {
            let answer = if is_the_session(&wait.request) {
                has_read = true;
                if reads == Some(true) {
                    self.session()
                } else {
                    wait.request.failed(silence())
                }
            } else {
                elsewhere(&wait.request)
            };
            self.state.answer(&wait, answer);
            if has_read {
                // One read a step.
                break;
            }
        }
        has_read
    }

    fn settle(&mut self) {
        while self.answers(Some(true)) {}
        self.answers(Some(true));
    }

    /// The message that is on its way, if one is.
    fn on_its_way(&self) -> Option<(Listen, String)> {
        let mut posts = posts(&self.state).into_iter();
        let post = posts.find(|it| self.answer.as_ref() != Some(it))?;
        let text = text_of(&post);
        Some((post, text))
    }

    fn is_here(&self) -> bool {
        self.state.location().to_string() == places()[0]
    }

    /// All that can happen now.
    fn steps(&self) -> Vec<Step> {
        use Step::*;
        let mut steps: Vec<Step> = (0..places().len()).map(Go).collect();
        steps.retain(|step| {
            let Go(place) = step else { return true };
            self.state.location().to_string() != places()[*place]
        });
        if self.offer(false).is_some() {
            steps.push(Write);
        }
        if self.is_here() {
            steps.push(Send { interrupts: false });
            if self.answer.is_some() {
                steps.push(Send { interrupts: true });
            }
        }
        let on_its_way = self.on_its_way().is_some();
        if self.is_here() && self.state.check(&Command::Stop(quiet())).is_ok() {
            steps.push(Stop { arrived: false });
            if on_its_way {
                steps.push(Stop { arrived: true });
            }
        }
        if on_its_way {
            steps.extend([
                Refuse,
                Lose { arrived: false },
                Lose { arrived: true },
                Queue,
            ]);
            if self.answer.is_none() {
                steps.push(Start);
            }
        }
        if self.answer.is_some() {
            steps.extend([Say, Fail, Break]);
            // A turn starts with what it takes.
            if !self.queued.is_empty() && self.words.is_empty() {
                steps.push(Take);
            }
            let is_done = self.words.is_empty() && self.taken.is_empty();
            steps.push(if is_done { End } else { Commit });
        }
        if self
            .state
            .waits_for()
            .iter()
            .any(|wait| is_the_session(&wait.request))
        {
            steps.extend([Read, Miss]);
        }
        steps
    }

    /// What the message's key asks for, where there is a message to write.
    fn offer(&self, interrupts: bool) -> Option<Result<Command, Refusal>> {
        let control = self.state.control(&Focus::View(InView::Message))?;
        let Kind::Area { submit, urgent } = control.kind else {
            panic!("a message has several lines");
        };
        Some(if interrupts { urgent } else { submit })
    }

    fn take(&mut self, id: u32, text: String) {
        let answer = self.answer.clone().unwrap();
        hear(&mut self.state, &answer, [took(id, &text)]);
        self.taken.push((id, text));
    }

    /// The answer is over at the service, which gives back the messages it took.
    fn cut(&mut self) {
        self.answer = None;
        self.words.clear();
        let taken = std::mem::take(&mut self.taken);
        self.queued.splice(0..0, taken);
    }

    fn does(&mut self, step: Step) {
        self.trail.push(step);
        match step {
            Step::Write => {
                let word = format!("w{};", self.number());
                let before = self.state.draft();
                let text = if before.is_empty() {
                    word.clone()
                } else {
                    format!("{before}\n\n{word}")
                };
                assert_eq!(self.state.run(Command::Write(Field::Message, text)), Ok(()));
                self.written.push(word);
            }
            Step::Send { interrupts } => {
                let Some(Ok(send)) = self.offer(interrupts) else {
                    return;
                };
                let draft = self.state.draft().to_owned();
                let trouble = self.state.shown_chat().and_then(|chat| chat.trouble());
                if trouble.is_some_and(Trouble::may_be_done) {
                    let sent = self.written.iter().filter(|word| draft.contains(*word));
                    self.risked.extend(sent.cloned());
                }
                let count = posts(&self.state).len();
                assert_eq!(self.state.run(send.clone()), Ok(()));
                assert_eq!(self.state.draft(), "", "it goes with its message");
                assert!(self.state.run(send).is_err(), "pressed twice");
                assert_eq!(posts(&self.state).len(), count + 1);
            }
            Step::Stop { arrived } => {
                let on_its_way = self.on_its_way();
                let was_answering = self.answer.is_some();
                assert_eq!(self.state.run(Command::Stop(quiet())), Ok(()));
                assert_eq!(posts(&self.state), [], "it hangs up");
                self.cut();
                if let Some((_, text)) = on_its_way.filter(|_| arrived) {
                    let id = self.number();
                    self.queued.push((id, text));
                }
                if was_answering {
                    let standing = self.state.standing(quiet());
                    assert_eq!(standing, Standing::Stopped, "it says so: {:?}", self.trail);
                }
            }
            Step::Go(place) => {
                let to = Location::read(&places()[place]);
                assert_eq!(self.state.run(Command::Open(to)), Ok(()));
            }
            Step::Refuse | Step::Lose { .. } => {
                let (post, text) = self.on_its_way().unwrap();
                let trouble = if step == Step::Refuse {
                    refusal(422, "too long")
                } else {
                    silence()
                };
                if step == (Step::Lose { arrived: true }) {
                    let id = self.number();
                    self.queued.push((id, text));
                }
                let refused = Heard::Refused(Trouble::Failed(trouble));
                hear(&mut self.state, &post, [refused]);
            }
            Step::Queue => {
                let (post, text) = self.on_its_way().unwrap();
                let id = self.number();
                hear(&mut self.state, &post, [Heard::Queued(waits(id, &text))]);
                self.queued.push((id, text));
            }
            Step::Start => {
                let (post, text) = self.on_its_way().unwrap();
                hear(&mut self.state, &post, [Heard::Started]);
                self.answer = Some(post);
                for (id, text) in std::mem::take(&mut self.queued) {
                    self.take(id, text);
                }
                let id = self.number();
                self.take(id, text);
            }
            Step::Take => {
                let (id, text) = self.queued.remove(0);
                self.take(id, text);
            }
            Step::Say => {
                let word = format!("a{};", self.number());
                let answer = self.answer.clone().unwrap();
                hear(&mut self.state, &answer, [text(None, &word)]);
                self.words += &word;
            }
            Step::Commit => {
                let answer = self.answer.clone().unwrap();
                hear(&mut self.state, &answer, [committed()]);
                let taken = std::mem::take(&mut self.taken);
                let mut parts: Vec<_> = taken.iter().map(|(_, text)| asked(text)).collect();
                if !self.words.is_empty() {
                    parts.push(answered(&self.words));
                    self.committed.push(std::mem::take(&mut self.words));
                }
                let seq = u32::try_from(self.turns.len()).unwrap() + 1;
                self.turns.push(turn(seq, &parts));
            }
            Step::End | Step::Fail | Step::Break => {
                let answer = self.answer.clone().unwrap();
                let end = match step {
                    Step::End => ended(Ending::Done),
                    Step::Fail => ended(Ending::Failed {
                        reason: Reason::Model,
                        message: "away".to_owned(),
                    }),
                    _ => Heard::Lost,
                };
                hear(&mut self.state, &answer, [end]);
                self.cut();
            }
            Step::Read => assert!(self.answers(Some(true))),
            Step::Miss => assert!(self.answers(Some(false))),
        }
        self.answers(None);
    }

    /// What is written in each place, as a person who goes there finds it.
    fn drafts(&self) -> Vec<String> {
        let drafts = places().map(|place| {
            let mut state = self.state.clone();
            // A dialog or a drawer would be in the way, and none opens here.
            assert_eq!(state.run(Command::Open(Location::read(&place))), Ok(()));
            state.draft().to_owned()
        });
        drafts.into()
    }

    /// How often the service has a word.
    fn holds(&self, word: &str) -> usize {
        let waiting = self.queued.iter().chain(&self.taken).map(|(_, text)| text);
        let all = self.turns.iter().chain(waiting);
        all.map(|text| text.matches(word).count()).sum()
    }

    /// Looks for everything after a step.
    fn check(&self) {
        let drafts = self.drafts().join(" ");
        let on_its_way = self.on_its_way().map(|(_, text)| text).unwrap_or_default();
        for word in &self.written {
            let is_there =
                drafts.contains(word) || on_its_way.contains(word) || self.holds(word) > 0;
            assert!(is_there, "{word} is lost: {:?}", self.trail);
        }
        let chat = self.state.chat(quiet());
        if chat.is_some_and(|chat| chat.thread().shown().is_some()) {
            let said = said(&self.state, quiet(), None);
            for word in &self.committed {
                assert_eq!(
                    said.matches(word).count(),
                    1,
                    "{word}: {said} {:?}",
                    self.trail
                );
            }
        }
    }

    /// Ends all that is under way, reads the session, and looks where each word came to be.
    fn end(mut self) {
        if self.answer.is_some() {
            self.does(Step::Break);
        }
        if self.on_its_way().is_some() {
            self.does(Step::Lose { arrived: false });
        }
        // Whoever comes back to it reads it again, whatever was missed.
        self.does(Step::Go(4));
        self.does(Step::Go(0));
        self.settle();
        self.check();
        let drafts = self.drafts().join(" ");
        for word in &self.written {
            let (held, written) = (self.holds(word), drafts.matches(word.as_str()).count());
            let is_once = matches!((held, written), (1, 0) | (0, 1));
            let is_risked = self.risked.contains(word);
            assert!(
                is_once || is_risked,
                "{word} is {held} times at the service and {written} times in a draft: {:?}",
                self.trail
            );
        }
        // And each that waits shows, once.
        let thread = self.state.shown_chat().unwrap().thread().shown().unwrap();
        let waiting = thread.queued().iter().flatten();
        let waiting: Vec<_> = waiting.map(|it| it.message.text.clone()).collect();
        let kept: Vec<_> = self.queued.iter().map(|(_, text)| text.clone()).collect();
        assert_eq!(waiting, kept, "{:?}", self.trail);
    }
}

fn queued_as(id: u32, text: &str) -> String {
    queued(&numbered(id), text)
}

fn is_the_session(request: &Request) -> bool {
    matches!(request, Request::Session(_, session) if *session == quiet())
}

fn text_of(post: &Listen) -> String {
    match &post.source {
        Source::Message(_, message) => message.text().to_owned(),
        other => panic!("{other:?}"),
    }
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

/// Walks every order of steps this deep, and returns how many there were.
fn walk(life: &Life, depth: usize) -> usize {
    if depth == 0 {
        life.clone().end();
        return 1;
    }
    let steps = life.steps().into_iter();
    let walked = steps.map(|step| {
        let mut next = life.clone();
        next.does(step);
        next.check();
        walk(&next, depth - 1)
    });
    walked.sum()
}

/// From a message that is written, one on its way, one on its way beside an answer, and one whose answer was lost,
/// every order of three steps.
#[test]
fn nothing_written_is_lost_or_sent_twice_in_any_order_of_what_happens() {
    let mut written = Life::new();
    written.does(Step::Write);
    let send = Step::Send { interrupts: false };
    let mut sent = written.clone();
    sent.does(send);
    let mut answering = sent.clone();
    for step in [
        Step::Start,
        Step::Say,
        Step::Commit,
        Step::Say,
        Step::Write,
        send,
    ] {
        answering.does(step);
    }
    let mut lost = sent.clone();
    lost.does(Step::Lose { arrived: true });
    let count: usize = [written, sent, answering, lost]
        .iter()
        .map(|life| walk(life, 3))
        .sum();
    assert!(count > 2_000, "only {count} were walked");
}

/// Longer ones than can all be walked.
#[test]
fn nothing_written_is_lost_or_sent_twice_in_a_long_walk() {
    for seed in 1..=400 {
        let mut dice = Dice(seed);
        let mut life = Life::new();
        for _ in 0..40 {
            let mut steps = life.steps();
            // Going about is most of what can happen, and least of what matters.
            if dice.roll(4) > 0 {
                steps.retain(|step| !matches!(step, Step::Go(_)) || !life.is_here());
            }
            if steps.is_empty() {
                continue;
            }
            life.does(steps[dice.roll(steps.len())]);
            life.check();
        }
        life.end();
    }
}
