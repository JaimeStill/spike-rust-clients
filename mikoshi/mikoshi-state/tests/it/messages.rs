//! A message through [`App`], whose stream the test's service gives a piece at a time.
#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use std::net::TcpStream;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use mikoshi_domain::chat::NewMessage;
use mikoshi_domain::time::Zone;
use mikoshi_fixture::answers::SHARE;
use mikoshi_fixture::chat::{Held, asked, delta, numbered, took, turn};
use mikoshi_fixture::server::{SOON, Service, event, open_events, runtime, wait_for_close};
use mikoshi_fixture::sessions::Kept;
use mikoshi_fixture::store::Store;
use mikoshi_state::app::App;
use mikoshi_state::command::{Address, Command, Field};
use mikoshi_state::disk::Disk;
use mikoshi_state::location::Location;
use mikoshi_state::request::Wait;
use mikoshi_state::service::Options;
use mikoshi_state::state::Start;

use crate::support::service::id;

/// What the service does next with the message that it has.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Part {
    /// It says that an answer follows.
    Opens,
    /// It takes the message into the chat, and says so.
    Takes,
    /// It says a word.
    Word,
    /// It sees that nobody listens any more.
    Alone,
}

const THERE: u32 = 700;

struct Talk {
    app: App,
    store: Store,
    service: Service,
    parts: Sender<Part>,
    done: Receiver<Part>,
    wakes: Receiver<()>,
    woken: usize,
    due: usize,
    waits: Vec<Wait>,
}

fn does(part: Part, store: &Store, stream: &mut TcpStream) {
    match part {
        Part::Opens => open_events(stream),
        Part::Takes => {
            let mut sessions = store.sessions.lock().unwrap();
            let held = sessions.held(&numbered(THERE));
            held.turns.push(turn(1, &[asked("go")]));
            drop(sessions);
            event(stream, "message_started", &took(&numbered(900), "go"));
        }
        Part::Word => event(stream, "text_delta", &delta("Well")),
        Part::Alone => wait_for_close(stream),
    }
}

impl Talk {
    fn new() -> Self {
        let store = Store::usual();
        let there = Kept::new(&numbered(THERE), SHARE, Held::default());
        store.sessions.lock().unwrap().all.push(there);
        let (parts, asked) = channel();
        let (did, done) = channel();
        let (asked, did, own) = (Mutex::new(asked), Mutex::new(did), store.clone());
        let service = store.serve(move |request, stream| {
            if !request.line.ends_with("/messages") {
                return false;
            }
            while let Ok(part) = { asked.lock().unwrap().recv() } {
                does(part, &own, stream);
                did.lock().unwrap().send(part).unwrap();
            }
            true
        });
        let (woke, wakes) = channel();
        let start = Start {
            location: Location::read(&format!("/contexts/{SHARE}/chat/{}", numbered(THERE))),
            is_live: false,
            ..Start::in_zone(Zone::UTC)
        };
        let options = Options {
            calm: Duration::ZERO,
            ..Options::default()
        };
        let disk = Disk::none(service.client());
        let app = App::new(disk, Arc::new(runtime()), start, options, move || {
            _ = woke.send(());
        });
        let waits = app.state().waits_for();
        let mut talk = Self {
            app,
            store,
            service,
            parts,
            done,
            wakes,
            woken: 0,
            due: waits.len(),
            waits,
        };
        talk.rests();
        talk
    }

    fn act<T>(&mut self, act: impl FnOnce(&mut App) -> T) -> T {
        let done = act(&mut self.app);
        let waits = self.app.state().waits_for();
        self.due += waits.iter().filter(|it| !self.waits.contains(it)).count();
        self.waits = waits;
        done
    }

    /// Waits until all that is due has come.
    fn comes(&mut self) {
        while self.woken < self.due {
            self.wakes.recv_timeout(SOON).unwrap();
            self.woken += 1;
        }
    }

    fn rests(&mut self) {
        while !self.waits.is_empty() {
            self.comes();
            self.act(App::settle);
        }
    }

    /// Has the service do this, which gives the app one piece where it `is_heard`, and waits for that.
    fn part(&mut self, part: Part, is_heard: bool) {
        self.parts.send(part).unwrap();
        assert_eq!(self.done.recv_timeout(SOON), Ok(part));
        self.due += usize::from(is_heard);
        self.comes();
    }
}

#[test]
fn a_stop_and_the_first_words_meet_in_either_order() {
    let there = Address::Session(id(SHARE), numbered(THERE).parse().unwrap());
    let Address::Session(_, session) = there else {
        unreachable!()
    };
    for words_first in [true, false] {
        for _ in 0..200 {
            let mut talk = Talk::new();
            let go = NewMessage::new("go").unwrap();
            talk.act(|app| app.run(Command::Write(Field::Message, "go".into())))
                .unwrap();
            talk.act(|app| app.run(Command::Say(there, go))).unwrap();
            talk.part(Part::Opens, true);
            talk.act(App::settle);
            talk.rests();
            talk.part(Part::Takes, true);
            talk.act(App::settle);
            talk.rests();
            if words_first {
                talk.part(Part::Word, true);
                assert!(talk.wakes.try_recv().is_err());
            }
            talk.act(|app| app.run(Command::Stop(session))).unwrap();
            talk.part(Part::Alone, false);
            if !words_first {
                talk.part(Part::Word, false);
            }
            println!(
                "{words_first} {:?} {:?}",
                talk.app.state().draft(),
                talk.waits.len()
            );
            assert_eq!(
                talk.store
                    .sessions
                    .lock()
                    .unwrap()
                    .held(&numbered(THERE))
                    .turns
                    .len(),
                1
            );
            _ = talk.service.arrived();
        }
    }
}
