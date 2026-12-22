//! A service on loopback whose answers and events a test writes by hand.

use std::net::TcpStream;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use mikoshi_domain::id::SessionId;
use mikoshi_fixture::answers::{SHARE, page, problem};
use mikoshi_fixture::chat::{Held, numbered, queued, session, transcript};
use mikoshi_fixture::server::{
    Received, SOON, Service, end, event, open_events, respond, resumable, runtime, wait_for_close,
};
use mikoshi_fixture::store::Store;
use mikoshi_state::app::App;
use mikoshi_state::command::{Address, Command};
use mikoshi_state::disk::Disk;
use mikoshi_state::location::Location;
use mikoshi_state::request::Pace;
use mikoshi_state::service::Options;
use mikoshi_state::state::Start;
use native_core::events::Reconnect;

use super::service::id;

/// What to do next on a stream that is open.
pub enum Say {
    /// Send an event by its name and data.
    Event(&'static str, String),
    /// Send an event that a reader can resume after.
    At(&'static str, String),
    /// End it as the service does.
    End,
    /// Break the connection.
    Break,
    /// Wait for the reader to hang up, and tell of it.
    Await,
}

/// The test's end of one stream.
pub struct Line {
    /// The request that opened it.
    pub request: Received,
    say: Sender<Say>,
    closed: Receiver<()>,
}

impl Line {
    pub fn say(&self, name: &'static str, data: impl Into<String>) {
        self.say.send(Say::Event(name, data.into())).unwrap();
    }

    pub fn at(&self, cursor: &'static str, data: String) {
        self.say.send(Say::At(cursor, data)).unwrap();
    }

    pub fn does(&self, what: Say) {
        self.say.send(what).unwrap();
    }

    /// Whether the client hangs up.
    pub fn is_hung_up(&self) -> bool {
        _ = self.say.send(Say::Await);
        self.closed.recv_timeout(SOON).is_ok()
    }
}

/// What the service holds, which a test changes as it goes on.
#[derive(Default)]
pub struct Holds {
    pub sessions: Vec<(String, Held)>,
    /// What becomes of each message sent, in order. With none left, it streams.
    pub replies: Vec<Reply>,
}

pub enum Reply {
    Queues(u32),
    Silence,
    Refuses(u16, &'static str),
}

pub struct Desk {
    pub service: Service,
    pub holds: Arc<Mutex<Holds>>,
    answers: Receiver<Line>,
    feeds: Receiver<Line>,
    pub reads: Arc<AtomicUsize>,
}

fn serve(stream: &mut TcpStream, request: &Received, lines: &Mutex<Sender<Line>>) {
    let (say, says) = channel();
    let (close, closed) = channel();
    open_events(stream);
    let request = request.clone();
    let line = Line {
        request,
        say,
        closed,
    };
    if lines.lock().unwrap().send(line).is_err() {
        return;
    }
    for say in says {
        match say {
            Say::Event(name, data) => event(stream, name, &data),
            Say::At(cursor, data) => resumable(stream, cursor, &data),
            Say::End => return end(stream),
            Say::Break => return,
            Say::Await => {
                wait_for_close(stream);
                _ = close.send(());
                return;
            }
        }
    }
}

impl Desk {
    pub fn new(sessions: Vec<(&str, Held)>) -> Self {
        let sessions = sessions.into_iter();
        let holds = Arc::new(Mutex::new(Holds {
            sessions: sessions.map(|(id, held)| (id.to_owned(), held)).collect(),
            replies: Vec::new(),
        }));
        let (answer, answers) = channel();
        let (feed, feeds) = channel();
        let (answer, feed) = (Mutex::new(answer), Mutex::new(feed));
        let reads = Arc::new(AtomicUsize::new(0));
        let (held, count) = (Arc::clone(&holds), Arc::clone(&reads));
        let service = Store::usual().serve(move |request, stream| {
            let line = request.line.as_str();
            let path = line.split('?').next().unwrap_or(line);
            let parts: Vec<&str> = path.split('/').collect();
            let (status, body) = match parts[..] {
                ["GET ", "api", "events"] => {
                    serve(stream, request, &feed);
                    return true;
                }
                ["POST ", "api", "contexts", _, "sessions", _, "messages"] => {
                    let mut held = held.lock().unwrap();
                    let reply = (!held.replies.is_empty()).then(|| held.replies.remove(0));
                    drop(held);
                    match reply {
                        None => {
                            serve(stream, request, &answer);
                            return true;
                        }
                        Some(Reply::Silence) => return true,
                        Some(Reply::Queues(number)) => {
                            #[derive(serde::Deserialize)]
                            struct Sent {
                                text: String,
                            }
                            let sent: Sent = super::chat::parse(&request.body);
                            (202, queued(&numbered(number), &sent.text))
                        }
                        Some(Reply::Refuses(status, detail)) => problem(status, detail, ""),
                    }
                }
                ["POST ", "api", "contexts", _, "sessions", _, "decisions"] => {
                    problem(409, "the session holds no call awaiting a decision", "")
                }
                ["POST ", "api", "contexts", _, "sessions"] => {
                    let id = numbered(1);
                    let mut held = held.lock().unwrap();
                    held.sessions.push((id.clone(), Held::default()));
                    (201, session(&id))
                }
                ["GET ", "api", "contexts", _, "sessions"] => {
                    let held = held.lock().unwrap();
                    let rows = held.sessions.iter().map(|(id, _)| session(id));
                    (200, page(&rows.collect::<Vec<_>>()))
                }
                ["GET ", "api", "contexts", _, "sessions", asked] => {
                    count.fetch_add(1, Ordering::SeqCst);
                    let held = held.lock().unwrap();
                    let mut sessions = held.sessions.iter();
                    match sessions.find(|(id, _)| id == asked) {
                        Some((id, held)) => (200, transcript(id, held)),
                        None => problem(404, "the session does not exist", ""),
                    }
                }
                _ => return false,
            };
            respond(stream, status, &body);
            true
        });
        Self {
            service,
            holds,
            answers,
            feeds,
            reads,
        }
    }

    /// The stream of the next message that is answered.
    pub fn answer(&self) -> Line {
        self.answers.recv_timeout(SOON).unwrap()
    }

    /// The next connection for events.
    pub fn feed(&self) -> Line {
        self.feeds.recv_timeout(SOON).unwrap()
    }

    pub fn keeps(&self, id: &str, change: impl FnOnce(&mut Held)) {
        let mut holds = self.holds.lock().unwrap();
        let found = holds.sessions.iter_mut().find(|(known, _)| known == id);
        change(&mut found.unwrap().1);
    }

    pub fn open(&self, path: &str, is_live: bool) -> App {
        let mut app = self.open_calm(path, is_live, Duration::from_millis(50));
        super::finished(&mut app, SOON);
        app
    }

    /// Opens a client that lets a read an event asks for rest for `calm`.
    pub fn open_calm(&self, path: &str, is_live: bool, calm: Duration) -> App {
        let options = Options {
            calm,
            ..Options::default()
        };
        self.open_with(path, is_live, options, || {})
    }

    /// Opens a client that treats the service as `options` say, but for trying again in no time, and that
    /// calls `wake`.
    pub fn open_with(
        &self,
        path: &str,
        is_live: bool,
        options: Options,
        wake: impl Fn() + Send + Sync + 'static,
    ) -> App {
        let start = Start {
            location: Location::read(path),
            is_live,
            ..Start::default()
        };
        let brief = Duration::from_millis(1);
        let options = Options {
            pauses: vec![brief; 2],
            reconnect: Reconnect {
                delay: brief,
                longest_delay: brief,
                ..Reconnect::default()
            },
            ..options
        };
        let client = self.service.client();
        let mut app = App::new(
            Disk::none(client),
            Arc::new(runtime()),
            start,
            options,
            wake,
        );
        app.wait_until(SOON, |state| {
            let waits = state.waits_for();
            waits.iter().all(|wait| wait.pace == Pace::Calm)
        });
        app
    }

    /// The bodies of the messages that arrived since this was last asked.
    pub fn messages(&self) -> Vec<String> {
        self.posts().into_iter().map(|(body, _)| body).collect()
    }

    /// The messages that arrived since this was last asked, each with the key of the write it was an attempt at.
    pub fn posts(&self) -> Vec<(String, Option<String>)> {
        let arrived = self.service.arrived().into_iter();
        let posts = arrived.filter(|it| it.line.starts_with("POST"));
        let key = |it: &mikoshi_fixture::server::Received| {
            it.header("idempotency-key").map(str::to_owned)
        };
        posts
            .map(|it| (key(&it), it.body))
            .map(|(key, body)| (body, key))
            .collect()
    }
}

pub fn address(session: &str) -> Address {
    Address::Session(id(SHARE), session.parse().unwrap())
}

pub fn say(session: &str, text: &str) -> Command {
    Command::Say(address(session), super::chat::message(text))
}

pub fn path(session: &str) -> String {
    format!("/contexts/{SHARE}/chat/{session}")
}

pub fn known(session: &str) -> SessionId {
    session.parse().unwrap()
}

pub fn go(app: &mut App, command: Command) {
    assert_eq!(app.run(command), Ok(()));
}
