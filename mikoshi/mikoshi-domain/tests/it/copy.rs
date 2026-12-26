//! A copy of an item is opened in another program: only what may be, fetched once, and never one that was changed.
#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use std::fs;
use std::future::poll_fn;
use std::path::PathBuf;
use std::pin::pin;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::task::Poll;
use std::time::{Duration, Instant};

use crate::support;
use crate::support::uploads::folder;
use mikoshi_domain::content::Asked;
use mikoshi_domain::content::copy::{Desk, Handed, Step};
use mikoshi_domain::content::recording::Recordings;
use mikoshi_domain::error::Error;
use mikoshi_domain::items::{Item, Items};
use mikoshi_fixture::server::SOON;
use mikoshi_fixture::speaker::Quiet;
use mikoshi_fixture::store::Store;
use native_core::error::Error as ServiceError;
use native_fixture::desktop::Desktop;
use native_http::cache::Cache;
use native_http::copies::{Copies, Limits};
use native_http::runtime::pause;
use native_open::opener::{Answer, Opener};

const PDF: &str = "application/pdf";
const PAGE: &[u8] = b"%PDF-1.7 a page";

struct Office {
    store: Store,
    service: support::Service,
    folder: PathBuf,
    desktop: Desktop,
    desk: Desk,
}

impl Office {
    fn new(test: &str) -> Self {
        Self::holding(test, Arc::default())
    }

    /// Its service answers no request for content while `held` is.
    fn holding(test: &str, held: Arc<AtomicBool>) -> Self {
        let store = Store::new(1, |it| it);
        let service = store.serve(move |request, _| {
            let begun = Instant::now();
            while request.line.contains("/content") && held.load(SeqCst) && begun.elapsed() < SOON {
                std::thread::sleep(Duration::from_millis(1));
            }
            false
        });
        let folder = folder(test);
        let desktop = Desktop::new(true);
        let desk = Desk {
            copies: Copies::new(folder.join("copies"), Limits::default()),
            opener: Opener::over(&desktop.address),
        };
        Self {
            store,
            service,
            folder,
            desktop,
            desk,
        }
    }
}

/// What came of opening a copy, and how far it was said to be.
type Came = (Result<Handed, Error>, Vec<Step>);

impl Office {
    fn item(&self, name: &str, media_type: &str, bytes: &[u8]) -> Item {
        let held = self.store.add(name, media_type, bytes, &[]);
        serde_json::from_str(&held.json()).unwrap()
    }

    /// Opens a copy, with the portal answering `code` if it is asked, and gives what it was asked to open.
    fn open(&self, item: &Item, cache: Option<&Cache>, code: u32) -> (Came, Option<Vec<u8>>) {
        let items = Items::new(self.service.client());
        let steps = Mutex::new(Vec::new());
        let told = |step| steps.lock().unwrap().push(step);
        let mut asked = None;
        let came = self.service.wait(async {
            let mut opening = pin!(items.open_copy(item, &self.desk, cache, told));
            loop {
                let once = poll_fn(|context| Poll::Ready(opening.as_mut().poll(context)));
                if let Poll::Ready(came) = once.await {
                    return came;
                }
                if let Ok(it) = self.desktop.asked.try_recv() {
                    self.desktop.answer(&it.request, code);
                    asked = Some(it.bytes);
                }
                pause(Duration::from_millis(1)).await;
            }
        });
        ((came, steps.into_inner().unwrap()), asked)
    }

    /// How often content was asked for since this was last called.
    fn fetched(&self) -> usize {
        let arrived = self.service.arrived();
        let is_content = |it: &&support::Received| it.line.contains("/content");
        arrived.iter().filter(is_content).count()
    }

    /// The copies there are, by name.
    fn copies(&self) -> Vec<PathBuf> {
        let folders = fs::read_dir(self.folder.join("copies"));
        let folders = folders.into_iter().flatten().flatten();
        let files = folders.flat_map(|it| fs::read_dir(it.path()).unwrap());
        let mut files: Vec<PathBuf> = files.map(|it| it.unwrap().path()).collect();
        files.sort();
        files
    }
}

#[test]
fn a_copy_is_fetched_once_and_handed_over_and_the_answer_is_the_system_s() {
    let office = Office::new("copy-opened");
    let item = office.item("harbor plan.pdf", PDF, PAGE);
    let ((came, steps), asked) = office.open(&item, None, 0);
    let opened = Handed {
        answer: Answer::Opened,
        changed: Vec::new(),
    };
    assert_eq!(came, Ok(opened.clone()));
    assert_eq!(asked.unwrap(), PAGE);
    assert_eq!(steps.last(), Some(&Step::Handed));
    assert!(steps.contains(&Step::Fetched(item.size)), "{steps:?}");
    assert_eq!(office.fetched(), 1);
    let ((came, steps), _) = office.open(&item, None, 1);
    let dismissed = Handed {
        answer: Answer::Dismissed,
        ..opened
    };
    assert_eq!((came, steps), (Ok(dismissed), vec![Step::Handed]));
    assert_eq!(office.fetched(), 0, "the copy is there");
    // What a person changed is theirs: the next is fetched, and says where theirs lies.
    let copies = office.copies();
    fs::remove_file(&copies[0]).unwrap();
    fs::write(&copies[0], "my own words").unwrap();
    let ((came, _), asked) = office.open(&item, None, 0);
    assert_eq!(came.unwrap().changed, copies);
    assert_eq!(
        asked.unwrap(),
        PAGE,
        "and it is no changed one that is opened"
    );
    assert_eq!(office.fetched(), 1);
    assert_eq!(fs::read(&copies[0]).unwrap(), b"my own words");
}

#[test]
fn what_shows_already_is_copied_and_not_fetched_again() {
    let office = Office::new("copy-cached");
    let cache = Cache::new(office.folder.join("cache"), 1 << 20);
    let bytes = b"\x89PNG\r\n\x1A\n and no picture";
    let item = office.item("a.png", "image/png", bytes);
    let items = Items::new(office.service.client());
    let shown = items.preview(&item, Some(&cache), Asked::ByNobody, |_| {});
    _ = office.service.wait(shown);
    assert_eq!(office.fetched(), 1);
    let ((came, _), asked) = office.open(&item, Some(&cache), 0);
    assert_eq!(came.unwrap().answer, Answer::Opened);
    assert_eq!(asked.unwrap(), bytes);
    assert_eq!(office.fetched(), 0);
    // One that somebody wrote to isn't what is copied.
    let other = office.item("b.png", "image/png", b"\x89PNG\r\n\x1A\n another");
    let shown = items.preview(&other, Some(&cache), Asked::ByNobody, |_| {});
    _ = office.service.wait(shown);
    for file in fs::read_dir(office.folder.join("cache")).unwrap() {
        fs::write(file.unwrap().path(), "somebody's").unwrap();
    }
    office.fetched();
    let ((came, _), asked) = office.open(&other, Some(&cache), 0);
    assert_eq!(came.unwrap().answer, Answer::Opened);
    assert_eq!(asked.unwrap(), b"\x89PNG\r\n\x1A\n another");
    assert_eq!(office.fetched(), 1);
}

/// Each of the two fetches for itself, and the one that is let go of leaves the other whole.
#[test]
fn a_recording_that_is_fetched_to_play_and_to_copy_at_once_comes_whole_to_each_that_stays() {
    #[derive(Debug, Clone, Copy, PartialEq)]
    enum Leaves {
        Nobody,
        Player,
        Copier,
    }
    for leaves in [Leaves::Nobody, Leaves::Player, Leaves::Copier] {
        let held = Arc::new(AtomicBool::new(true));
        let office = Office::holding(&format!("copy-played-{leaves:?}"), Arc::clone(&held));
        let cache = Cache::new(office.folder.join("cache"), 1 << 20);
        let bytes = b"OggS and no more of it";
        let item = office.item("tape.ogg", "audio/ogg", bytes);
        let items =
            Items::new(office.service.client()).playing(Some(Recordings::new(Quiet::still)));
        let (mut copied, mut played, mut asked) = (None, None, 0);
        office.service.wait(async {
            let play = items.preview(&item, Some(&cache), Asked::ByPerson, |_| {});
            let copy = items.open_copy(&item, &office.desk, Some(&cache), |_| {});
            let (mut play, mut copy) = (Some(Box::pin(play)), Some(Box::pin(copy)));
            let begun = Instant::now();
            while play.is_some() || copy.is_some() {
                assert!(begun.elapsed() < SOON, "{leaves:?}: {asked} asked for");
                poll_fn(|context| {
                    if let Some(Poll::Ready(it)) = play.as_mut().map(|it| it.as_mut().poll(context))
                    {
                        (played, play) = (Some(it), None);
                    }
                    if let Some(Poll::Ready(it)) = copy.as_mut().map(|it| it.as_mut().poll(context))
                    {
                        (copied, copy) = (Some(it), None);
                    }
                    Poll::Ready(())
                })
                .await;
                asked += office.fetched();
                if asked == 2 && held.swap(false, SeqCst) {
                    match leaves {
                        Leaves::Nobody => {}
                        Leaves::Player => play = None,
                        Leaves::Copier => copy = None,
                    }
                }
                if let Ok(it) = office.desktop.asked.try_recv() {
                    office.desktop.answer(&it.request, 0);
                    assert_eq!(it.bytes, bytes, "{leaves:?}");
                }
                pause(Duration::from_millis(1)).await;
            }
        });
        assert_eq!(asked, 2, "{leaves:?}");
        let cached = office.service.wait(cache.find(&item.promise())).unwrap();
        if leaves == Leaves::Player {
            assert_eq!((played, cached), (None, None));
        } else {
            assert!(matches!(played, Some(Ok(_))), "{leaves:?}: {played:?}");
            assert_eq!(fs::read(cached.unwrap()).unwrap(), bytes, "{leaves:?}");
        }
        if leaves == Leaves::Copier {
            assert_eq!((copied, office.copies()), (None, Vec::new()));
        } else {
            assert_eq!(copied.unwrap().unwrap().answer, Answer::Opened);
            assert_eq!(office.copies().len(), 1, "{leaves:?}");
        }
    }
}

#[test]
fn what_may_not_be_opened_is_not_even_fetched_and_what_lies_is_not_opened() {
    let office = Office::new("copy-refused");
    let refused = Handed {
        answer: Answer::Refused,
        changed: Vec::new(),
    };
    for (name, media_type) in [
        ("a.exe", PDF),
        ("a.pdf", "application/x-msdownload"),
        ("a.desktop", "text/plain"),
        ("a.svg", "image/svg+xml"),
        ("a.pdf/.sh", PDF),
    ] {
        let item = office.item(name, media_type, PAGE);
        assert!(!item.may_be_opened(), "{name}");
        let ((came, _), asked) = office.open(&item, None, 0);
        assert_eq!((came, asked), (Ok(refused.clone()), None), "{name}");
        assert_eq!(office.fetched(), 0, "{name}");
    }
    assert!(!office.item("a.pdf", PDF, b"").may_be_opened());
    let item = office.item("a.pdf", PDF, b"MZ and a program");
    assert!(item.may_be_opened());
    let ((came, _), asked) = office.open(&item, None, 0);
    assert_eq!((came, asked), (Ok(refused), None));
}

#[test]
fn a_copy_that_is_not_what_was_promised_is_never_there() {
    let office = Office::new("copy-lied");
    let mut item = office.item("a.pdf", PDF, PAGE);
    item.sha256 = office.item("b.pdf", PDF, b"%PDF-1.7 another").sha256;
    item.size = PAGE.len() as u64;
    let ((came, _), asked) = office.open(&item, None, 0);
    let is_told = matches!(&came, Err(Error::Service(ServiceError::Corrupt(_))));
    assert!(is_told && asked.is_none(), "{came:?}");
    assert_eq!(office.copies(), Vec::<PathBuf>::new());
}

/// While the system asks the person, whoever waits may let go: its question is closed with it.
#[test]
fn one_that_is_let_go_of_leaves_the_system_s_question() {
    let office = Office::new("copy-dropped");
    let item = office.item("a.pdf", PDF, PAGE);
    let items = Items::new(office.service.client());
    office.service.wait(async {
        let mut opening = pin!(items.open_copy(&item, &office.desk, None, |_| {}));
        while office.desktop.asked.try_recv().is_err() {
            let once = poll_fn(|context| Poll::Ready(opening.as_mut().poll(context).is_ready()));
            assert!(!once.await, "nobody answered");
            pause(Duration::from_millis(1)).await;
        }
    });
    assert!(office.desktop.pass());
}
