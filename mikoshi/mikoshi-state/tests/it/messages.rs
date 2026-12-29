//! Every order in which the answer to a message, the reads' answers and what a person does next can meet, through [`App`] and
//! with a real stream. The service gives the stream a piece at a time, when the test says so.
//!
//! What a person says goes to the service once for each time that they send it, is there or with the person afterwards, and
//! where it is with both, the person is told.
//!
//! Gone through is what becomes of the message, where among the pieces of its answer the reads' answers and the next act come,
//! and whether the piece right before the act was taken in by then. Until the stream has ended it is counted that each piece
//! has come and no more. After that a frame waits for the state, so that a read's answer that lies there untaken isn't
//! claimed: `orders` has those.
//!
//! What it leaves out: the first message of a new session, decisions, a sub-agent, and an answer that never comes while its
//! connection stays open. Who presses again at once is refused for a second, and what they may do after that is `kept`'s.
#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use std::net::TcpStream;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use mikoshi_domain::chat::NewMessage;
use mikoshi_domain::id::SessionId;
use mikoshi_fixture::answers::{SHARE, TOUR, problem};
use mikoshi_fixture::chat::{
    Held, answered, asked, committed, delta, numbered, queued, took, turn,
};
use mikoshi_fixture::server::{Received, SOON, end, event, open_events, respond};
use mikoshi_fixture::sessions::Kept;
use mikoshi_fixture::store::Store;
use mikoshi_state::app::App;
use mikoshi_state::command::{Address, Command, Field, Refusal};
use mikoshi_state::location::Location;
use mikoshi_state::request::{Request, Source, Trouble};
use mikoshi_state::state::State;

use crate::support::orders::{Counted, Gate, READS, Shared, Table, pauses};
use crate::support::service::id;

const SESSION: u32 = 700;

/// What the service does next with the first message that it is sent.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Part {
    /// It has the message, and says nothing yet. All begins with this.
    Has,
    /// It says that an answer follows.
    Opens,
    /// It takes the message into the chat, and says so.
    Takes,
    /// It says a word.
    Word,
    /// It keeps the answer, takes what waits, and ends.
    Ends,
    /// It has no time for the message.
    Refuses,
    /// It breaks off. What it took stays.
    Breaks,
    /// It takes the message into the chat, and breaks off before it says so.
    TakesAndBreaks,
}

/// What becomes of the first message.
const FATES: [&[Part]; 6] = {
    use Part::*;
    [
        &[Opens, Takes, Word, Ends],
        &[Opens, Takes, Word, Breaks],
        &[Opens, TakesAndBreaks],
        &[Refuses],
        &[Breaks],
        &[TakesAndBreaks],
    ]
};

/// What the person does next.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Next {
    /// They send the same words again, or others.
    Again,
    Another,
    Stop,
    Leave,
    Reload,
}

const NEXT: [Next; 5] = [
    Next::Again,
    Next::Another,
    Next::Stop,
    Next::Leave,
    Next::Reload,
];

/// What comes, one after the other.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Step {
    /// The service does something with the message.
    Says(Part),
    /// It answers the reads.
    Reads,
    /// The person goes on.
    Acts(Next),
}

fn session() -> SessionId {
    numbered(SESSION).parse().unwrap()
}

/// The stand-in's chat.
#[derive(Clone)]
struct Chat {
    store: Store,
    /// The texts that wait until its agent has answered, and whether it is answering.
    waits: Arc<Mutex<Vec<String>>>,
    is_answering: Arc<AtomicBool>,
}

impl Chat {
    /// One where `said` was said and answered before.
    fn new(said: Option<&str>) -> Self {
        let store = Store::usual();
        let empty = Kept::new(&numbered(SESSION), SHARE, Held::default());
        store.sessions.lock().unwrap().all.push(empty);
        let chat = Self {
            store,
            waits: Arc::default(),
            is_answering: Arc::default(),
        };
        if let Some(said) = said {
            chat.keep(&asked(said));
            chat.keep(&answered("Well"));
        }
        chat
    }

    fn change<T>(&self, change: impl FnOnce(&mut Held) -> T) -> T {
        change(self.store.sessions.lock().unwrap().held(&numbered(SESSION)))
    }

    fn keep(&self, item: &str) {
        self.change(|held| {
            let seq = u32::try_from(held.turns.len()).unwrap() + 1;
            held.turns.push(turn(seq, &[item.to_owned()]));
        });
    }

    /// Takes `text` into the chat, and says so.
    fn takes(&self, text: &str, stream: &mut TcpStream) {
        self.keep(&asked(text));
        event(stream, "message_started", &took(&numbered(900), text));
    }

    fn does(&self, part: Part, text: &str, stream: &mut TcpStream) {
        let goes_on = matches!(part, Part::Opens | Part::Takes | Part::Word);
        self.is_answering.store(goes_on, Ordering::SeqCst);
        match part {
            Part::Opens => open_events(stream),
            Part::Takes => self.takes(text, stream),
            Part::Word => event(stream, "text_delta", &delta("Well")),
            Part::Ends => {
                self.keep(&answered("Well"));
                event(stream, "turn_committed", &committed(None));
                self.change(|held| held.queued.clear());
                for text in std::mem::take(&mut *self.waits.lock().unwrap()) {
                    self.takes(&text, stream);
                }
                event(stream, "done", "{}");
                end(stream);
            }
            Part::Refuses => {
                let (status, body) = problem(503, "busy", "");
                respond(stream, status, &body);
            }
            Part::Has | Part::Breaks => {}
            Part::TakesAndBreaks => self.keep(&asked(text)),
        }
    }

    /// Answers any message but the first, at once.
    fn answers(&self, text: &str, stream: &mut TcpStream) {
        if self.is_answering.load(Ordering::SeqCst) {
            let waits = queued(&numbered(901), text);
            self.waits.lock().unwrap().push(text.to_owned());
            self.change(|held| held.queued.push(waits.clone()));
            return respond(stream, 202, &waits);
        }
        open_events(stream);
        self.takes(text, stream);
        event(stream, "done", "{}");
        end(stream);
    }

    /// How often the service has `text`.
    fn count(&self, text: &str) -> usize {
        let is_it = asked(text);
        let turns = self.change(|held| held.turns.iter().filter(|it| it.contains(&is_it)).count());
        turns
            + self
                .waits
                .lock()
                .unwrap()
                .iter()
                .filter(|it| *it == text)
                .count()
    }
}

fn text_of(request: &Received) -> String {
    let body: serde_json::Value = serde_json::from_str(&request.body).unwrap();
    body["text"].as_str().unwrap().to_owned()
}

fn is_message(request: &Received) -> bool {
    request.line.ends_with("/messages")
}

/// One way that it all meets.
struct Meeting {
    chat: Chat,
    /// How often the first message's words stood in the chat before it.
    before: usize,
    table: Table,
    gate: Arc<Gate>,
    parts: Sender<Part>,
    done: Receiver<Part>,
    app: Counted,
    /// What the person wrote, each time that they did, and what of it they sent, in order.
    wrote: Vec<&'static str>,
    sent: Vec<String>,
    /// Whether the stream may have ended, or the person stopped it.
    is_over: bool,
    /// Whether the last act went through.
    went: bool,
    /// Whether it sent words that had come back, since the second in which the client refuses that was over.
    is_late: bool,
}

/// How long the client refuses to send words that have just come back.
const SEEN: Duration = Duration::from_secs(1);

const FIRST: &str = "go";
const OTHER: &str = "more";

impl Meeting {
    /// The person has just sent the first message, and has everything read again.
    fn new(shared: &Shared, was_said: bool) -> Self {
        let chat = Chat::new(was_said.then_some(FIRST));
        let gate = Arc::new(Gate::default());
        let (parts, asked) = channel();
        let (did, done) = channel();
        let (script, own) = (Mutex::new((asked, did)), chat.clone());
        let (passes, posts) = (Arc::clone(&gate), AtomicUsize::new(0));
        let table = shared.table(&chat.store, move |request, stream| {
            if !is_message(request) {
                passes.pass(request);
                return false;
            }
            let text = text_of(request);
            if posts.fetch_add(1, Ordering::SeqCst) > 0 {
                own.answers(&text, stream);
                return true;
            }
            let (asked, did) = &*script.lock().unwrap();
            did.send(Part::Has).unwrap();
            while let Ok(part) = asked.recv() {
                own.does(part, &text, stream);
                did.send(part).unwrap();
                if !matches!(part, Part::Opens | Part::Takes | Part::Word) {
                    break;
                }
            }
            true
        });
        let path = format!("/contexts/{SHARE}/chat/{}", session());
        let mut app = Counted::new(&table, &path);
        app.at_rest();
        table.arrived();
        let mut meeting = Self {
            chat,
            before: usize::from(was_said),
            table,
            gate,
            parts,
            done,
            app,
            wrote: Vec::new(),
            sent: Vec::new(),
            is_over: false,
            went: false,
            is_late: false,
        };
        meeting.says(FIRST).unwrap();
        // Else a stop could end the request before it was sent.
        assert_eq!(meeting.done.recv_timeout(SOON), Ok(Part::Has));
        meeting.gate.shut();
        meeting.app.act(|app| app.run(Command::Reload)).unwrap();
        assert!(meeting.app.waiting(READS) > 0);
        meeting
    }

    /// The person writes `text`, where nothing is written yet, and sends what is.
    fn says(&mut self, text: &'static str) -> Result<(), Refusal> {
        let there = Address::Session(id(SHARE), session());
        if self.app.app.state().draft().is_empty() {
            let write = Command::Write(Field::Message, text.into());
            self.app.act(|app| app.run(write)).unwrap();
            self.wrote.push(text);
        }
        let written = self.app.app.state().draft().to_owned();
        let message = NewMessage::new(written.as_str()).unwrap();
        let state = self.app.app.state();
        let came_back = state.returned().is_some();
        let is_refused = came_back
            && state
                .waits_for()
                .iter()
                .any(|it| it.request == Request::Pause(SEEN));
        let ran = self.app.act(|app| app.run(Command::Say(there, message)));
        assert_eq!(ran == Err(Refusal::CameBack), is_refused);
        self.is_late |= came_back && ran.is_ok();
        if ran.is_ok() {
            self.sent.push(written);
        }
        ran
    }

    /// Has all of `order` come, one after the other. What comes right before the act is taken in by then where `is_taken`.
    fn after(mut self, order: &[Step], is_taken: bool) -> Self {
        for (at, step) in order.iter().enumerate() {
            let is_before = matches!(order.get(at + 1), Some(Step::Acts(_)));
            self.does(*step, is_taken || !is_before);
        }
        self
    }

    fn does(&mut self, step: Step, is_taken: bool) {
        match step {
            Step::Says(part) => {
                self.parts.send(part).unwrap();
                assert_eq!(self.done.recv_timeout(SOON), Ok(part));
                if !self.is_over {
                    self.app.heard();
                    let held = self.held_back();
                    self.app.all_ended_but(held);
                }
                self.is_over |= !matches!(part, Part::Opens | Part::Takes | Part::Word);
            }
            Step::Reads => self.gate.open(READS, self.app.waiting(READS)),
            Step::Acts(next) => self.acts(next),
        }
        if !is_taken {
            return;
        }
        if self.is_over {
            let is_shut = self.gate.is_shut(READS);
            self.app
                .until(|state| !is_sending(state) && (is_shut || is_read(state)));
        } else {
            self.app.act(App::settle);
            self.app.at_rest_behind(&self.gate);
        }
    }

    /// How many reads the service holds back.
    fn held_back(&self) -> usize {
        if self.gate.is_shut(READS) {
            self.app.waiting(READS)
        } else {
            0
        }
    }

    fn acts(&mut self, next: Next) {
        let ran = match next {
            Next::Again => self.says(FIRST),
            Next::Another => self.says(OTHER),
            Next::Stop => {
                let stopped = self.app.act(|app| app.run(Command::Stop(session())));
                self.is_over |= stopped.is_ok();
                stopped
            }
            Next::Leave => {
                let away = Command::Open(Location::Context(id(TOUR)));
                self.app.act(|app| app.run(away))
            }
            Next::Reload => self.app.act(|app| app.run(Command::Reload)),
        };
        self.went = ran.is_ok();
    }
}

fn is_sending(state: &State) -> bool {
    let listens = state.listens();
    listens
        .iter()
        .any(|it| matches!(it.source, Source::Message(..)))
}

fn is_read(state: &State) -> bool {
    state.waits_for().len() == pauses(state)
}

/// Every order of this fate with the reads and the act, and whether what the service does right before the act is taken in.
fn orders(fate: &[Part], next: Next) -> Vec<(Vec<Step>, bool)> {
    let mut orders = Vec::new();
    for reads in 0..=fate.len() {
        for acts in 0..=fate.len() + 1 {
            let mut order: Vec<_> = fate.iter().map(|it| Step::Says(*it)).collect();
            order.insert(reads, Step::Reads);
            order.insert(acts, Step::Acts(next));
            if acts > 0 && matches!(order[acts - 1], Step::Says(_)) {
                orders.push((order.clone(), false));
            }
            orders.push((order, true));
        }
    }
    orders
}

impl Meeting {
    /// Lets all end where the person sees it, and looks at what became of what they sent. It says whether they are told that
    /// something may have arrived.
    fn ends(&mut self, fate: &[Part], what: &str) -> bool {
        let there = Location::read(&format!("/contexts/{SHARE}/chat/{}", session()));
        if self.app.app.state().location() != there {
            self.app.act(|app| app.run(Command::Open(there))).unwrap();
        }
        self.app.until(|state| !is_sending(state) && is_read(state));
        assert_eq!(self.gate.slipped(), [0, 0], "{what}");
        let arrived = self.table.arrived().into_iter();
        let arrived: Vec<_> = arrived.filter(is_message).map(|it| text_of(&it)).collect();
        assert_eq!(arrived, self.sent, "{what}");
        let state = self.app.app.state();
        let mut is_told = false;
        for text in [FIRST, OTHER] {
            let is_first = text == FIRST;
            let before = if is_first { self.before } else { 0 };
            let wrote = before + self.wrote.iter().filter(|it| **it == text).count();
            let sent = before + self.sent.iter().filter(|it| *it == text).count();
            let is_taken = |it: &Part| matches!(it, Part::Takes | Part::TakesAndBreaks);
            let was_left = is_first && !fate.iter().any(is_taken);
            let kept = self.chat.count(text);
            assert_eq!(kept, sent - usize::from(was_left), "{text}: {what}");
            // With the person it lies beside the draft, or is in it: come back, or written and not sent.
            let beside = state.unsent().filter(|it| it.text() == text);
            let mut with_them: Vec<_> = beside.map(|it| Some(it.trouble())).collect();
            let written = state.draft().split("\n\n").filter(|it| *it == text);
            with_them.extend(written.map(|_| state.returned()));
            let count = kept + with_them.len();
            assert!(count >= wrote, "{text} is lost: {what}");
            if count > wrote {
                let says_so = |it: &Trouble| it.may_be_done() || *it == Trouble::Arrived;
                let mut told = with_them.iter().flatten();
                assert!(
                    told.any(|it| says_so(it)),
                    "{text} would go twice, and nobody says so: {with_them:?}, {what}"
                );
                is_told = true;
            }
        }
        is_told
    }
}

/// How often the act went through, and how often the person was told that something may have arrived, of so many meetings.
#[derive(Debug, Default, PartialEq)]
struct Tally {
    met: usize,
    went: usize,
    told: usize,
}

/// Goes through `order`. On a slow machine the second in which the client refuses words that came back may be over before the
/// person sends them again. Then what becomes of them is asserted as ever, and they count as refused.
fn meets(shared: &Shared, was_said: bool, fate: &[Part], order: &[Step], is_taken: bool) -> Tally {
    let what =
        format!("{order:?}, the last before the act taken in: {is_taken}, said before: {was_said}");
    let mut meeting = Meeting::new(shared, was_said).after(order, is_taken);
    let is_told = meeting.ends(fate, &what);
    Tally {
        met: 1,
        went: usize::from(meeting.went && !meeting.is_late),
        told: usize::from(is_told && !meeting.is_late),
    }
}

/// The words were said and answered before, or they are new, so what became of the ones before is never taken for theirs.
#[test]
fn a_message_goes_once_and_is_never_lost_in_any_order_of_its_answer_the_reads_and_the_next_act() {
    let shared = Shared::new();
    let tallies = NEXT.map(|next| {
        let mut all = Tally::default();
        for was_said in [false, true] {
            for fate in FATES {
                for (order, is_taken) in orders(fate, next) {
                    let one = meets(&shared, was_said, fate, &order, is_taken);
                    all.met += one.met;
                    all.went += one.went;
                    all.told += one.told;
                }
            }
        }
        (next, all)
    });
    // A send is refused until the first message's answer has begun, and for a second after that message came back. A stop is
    // refused once nothing runs.
    let all = |went, told| Tally {
        met: 284,
        went,
        told,
    };
    let expected = [
        (Next::Again, all(182, 0)),
        (Next::Another, all(182, 0)),
        (Next::Stop, all(234, 34)),
        (Next::Leave, all(284, 0)),
        (Next::Reload, all(284, 0)),
    ];
    assert_eq!(tallies, expected);
}

/// What shows of the message once all is over: what is written, and what lies beside it.
fn left(meeting: &Meeting) -> (String, usize) {
    let state = meeting.app.app.state();
    (state.draft().to_owned(), state.unsent().count())
}

/// The words lie there untaken as the person presses, or they come once nobody listens any more.
#[test]
fn a_stop_that_crosses_the_first_words_loses_no_message_and_sends_none_again() {
    use Part::*;
    let fate = [Opens, Takes, Word, Ends];
    let [opens, takes, word, ends] = fate.map(Step::Says);
    let stop = Step::Acts(Next::Stop);
    let shared = Shared::new();
    for order in [
        [Step::Reads, opens, takes, word, stop, ends],
        [Step::Reads, opens, takes, stop, word, ends],
    ] {
        let mut meeting = Meeting::new(&shared, false).after(&order, false);
        assert!(meeting.went, "{order:?}");
        assert!(!meeting.ends(&fate, "a stop"));
        let told = meeting.app.app.state().standing(session()).to_string();
        assert_eq!(told, "The answer stopped before it ended.", "{order:?}");
        assert_eq!(left(&meeting), (String::new(), 0), "{order:?}");
        assert_eq!(meeting.chat.count(FIRST), 1);
    }
}

/// The person has seen no word of an answer, and only a look at the session can tell that the message is there.
#[test]
fn a_message_that_was_taken_before_the_stream_broke_is_found_there_and_not_sent_again() {
    let shared = Shared::new();
    for fate in [
        &[Part::TakesAndBreaks][..],
        &[Part::Opens, Part::TakesAndBreaks],
    ] {
        let says = fate.iter().map(|it| Step::Says(*it));
        let order: Vec<_> = says.chain([Step::Reads]).collect();
        let mut meeting = Meeting::new(&shared, false).after(&order, true);
        assert!(!meeting.ends(fate, "it broke"));
        assert_eq!(left(&meeting), (String::new(), 0), "{fate:?}");
        assert_eq!(meeting.chat.count(FIRST), 1);
    }
}

/// The client counts how often the agent was told these words, and doesn't go by the words alone. The second is sent as soon as
/// the first has its answer, or once that was read back.
#[test]
fn a_yes_that_is_lost_isn_t_taken_for_the_one_before_it() {
    let shared = Shared::new();
    for fate in FATES {
        for is_read_back in [false, true] {
            let what = format!("{fate:?}, the first read back: {is_read_back}");
            let (chat, posts) = (Chat::new(None), AtomicUsize::new(0));
            let own = chat.clone();
            let table = shared.table(&chat.store, move |request, stream| {
                if !is_message(request) {
                    return false;
                }
                let text = text_of(request);
                if posts.fetch_add(1, Ordering::SeqCst) == 0 {
                    own.answers(&text, stream);
                } else {
                    for part in fate {
                        own.does(*part, &text, stream);
                    }
                }
                true
            });
            let path = format!("/contexts/{SHARE}/chat/{}", session());
            let mut app = Counted::new(&table, &path);
            app.at_rest();
            for waits_for_reads in [is_read_back, true] {
                let there = Address::Session(id(SHARE), session());
                let write = Command::Write(Field::Message, "yes".into());
                app.act(|app| app.run(write)).unwrap();
                let yes = Command::Say(there, NewMessage::new("yes").unwrap());
                app.act(|app| app.run(yes)).unwrap();
                app.until(|state| !is_sending(state) && (!waits_for_reads || is_read(state)));
            }
            let is_taken = !matches!(fate, [Part::Refuses | Part::Breaks]);
            assert_eq!(chat.count("yes"), 1 + usize::from(is_taken), "{what}");
            let state = app.app.state();
            assert_eq!(state.draft(), if is_taken { "" } else { "yes" }, "{what}");
            assert_eq!(state.unsent().count(), 0, "{what}");
            let is_in_doubt = state.returned().map(Trouble::may_be_done);
            let expected = (!is_taken).then_some(fate == [Part::Breaks]);
            assert_eq!(is_in_doubt, expected, "{what}");
        }
    }
}
