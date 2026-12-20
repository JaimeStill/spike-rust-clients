//! Uploads, content, and stages as a state hears of them, and an app on a service that holds files.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use mikoshi_domain::events::Heard as Told;
use mikoshi_domain::id::ItemId;
use mikoshi_domain::items::IngestState;
use mikoshi_domain::stages::{Progress, Step};
use mikoshi_domain::uploads::{Doing, Now, Placed, Reached};
use mikoshi_fixture::answers::SHARE as SHARED;
use mikoshi_fixture::server::{SOON, Service, respond, runtime};
use mikoshi_fixture::store::Store;
use mikoshi_state::app::App;
use mikoshi_state::command::Command;
use mikoshi_state::disk::Disk;
use mikoshi_state::location::Location;
use mikoshi_state::request::{Heard, Listen, Source};
use mikoshi_state::service::Options;
use mikoshi_state::state::{Start, State};
use mikoshi_state::uploads::{Upload, UploadId};
use native_sdk::events::Reconnect;
use native_sdk::folders::Folders;
use native_sdk::upload;

use super::chat::hear;
use super::service::usual;
use super::{SHARE, context, gone, item};

fn first(state: &State, is_it: impl Fn(&Source) -> bool) -> Option<Listen> {
    let mut listens = state.listens().into_iter();
    listens.find(|it| is_it(&it.source))
}

pub fn content(state: &State) -> Option<Listen> {
    first(state, |it| matches!(it, Source::Content(..)))
}

pub fn stages(state: &State) -> Option<Listen> {
    first(state, |it| matches!(it, Source::Stages(_)))
}

pub fn save(state: &State) -> Option<Listen> {
    first(state, |it| matches!(it, Source::Save(..)))
}

/// What listens for the upload of the file `name`, be it sent or given up.
pub fn upload(state: &State, name: &str) -> Option<Listen> {
    let id = named(state, name).id();
    first(
        state,
        |it| matches!(it, Source::Upload(of, _) | Source::Cancel(of, _) if *of == id),
    )
}

pub fn named<'a>(state: &'a State, name: &str) -> &'a Upload {
    let mut uploads = state.uploads().iter();
    uploads.find(|it| it.name() == name).unwrap()
}

pub fn step(step: Step) -> Heard {
    Heard::Stage(Told::Event(Ok(Progress {
        time: None,
        job: None,
        step,
    })))
}

/// An ingest that failed.
pub fn ingest() -> [Heard; 3] {
    let outcome = IngestState::Failed;
    let reason = Some("no model".to_owned());
    [
        Heard::Stage(Told::Connected { missed: true }),
        step(Step::Uploaded),
        step(Step::Ended { outcome, reason }),
    ]
}

pub fn sending(sent: u64, reached: Reached) -> Heard {
    Heard::Upload(Now {
        length: 100,
        reached,
        doing: Doing::Sending(sent),
    })
}

pub fn placed(item: ItemId, was_there: bool) -> Heard {
    Heard::Placed(Placed { item, was_there })
}

/// Uploads five files into share: one is there, one failed, one is paused, one is given up, and one is sent.
pub fn uploads(state: &mut State) {
    let files = ["there", "failed", "paused", "cancelled", "sent"];
    let files = files.map(PathBuf::from).to_vec();
    let upload_all = Command::Upload(context(SHARE), files);
    assert_eq!(state.run(upload_all), Ok(()));
    let listen = upload(state, "there").unwrap();
    hear(state, &listen, [placed(item(1), true)]);
    let listen = upload(state, "failed").unwrap();
    hear(state, &listen, [Heard::Failed(gone())]);
    let id = |state: &State, name| named(state, name).id();
    let pause: fn(UploadId) -> Command = Command::Pause;
    for command in [
        pause(id(state, "paused")),
        Command::Cancel(id(state, "cancelled")),
    ] {
        assert_eq!(state.run(command), Ok(()));
    }
    let listen = upload(state, "sent").unwrap();
    hear(state, &listen, [sending(40, Reached::Nothing)]);
}

/// A service with a store, and the folders of one person on one machine.
pub struct Place {
    pub store: Store,
    pub service: Service,
    pub folder: PathBuf,
}

impl Place {
    pub fn new(test: &str, store: Store) -> Self {
        let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("place-{test}"));
        _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        let of_store = store.clone();
        let service = store.serve(move |request, stream| {
            if !of_store.answer(request, stream) {
                let (status, body) = usual(request);
                respond(stream, status, &body);
            }
            true
        });
        Self {
            store,
            service,
            folder,
        }
    }

    pub fn folders(&self) -> Folders {
        Folders {
            settings: self.folder.join("settings"),
            state: self.folder.join("state"),
            cache: self.folder.join("cache"),
        }
    }

    pub fn file(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.folder.join(name);
        fs::write(&path, bytes).unwrap();
        path
    }

    /// Opens a client, as after a restart.
    pub fn open(&self, path: &str) -> App {
        let brief = Duration::from_millis(1);
        let reconnect = Reconnect {
            attempts: 3,
            delay: brief,
            longest_delay: brief,
        };
        let (disk, left) = Disk::open(&self.folders());
        let start = Start {
            location: Location::read(path),
            is_live: false,
            left,
            ..Start::default()
        };
        let options = Options {
            pauses: vec![brief; 2],
            upload: upload::Options {
                retry: reconnect,
                ..upload::Options::default()
            },
            reconnect,
            disk,
            ..Options::default()
        };
        let runtime = Arc::new(runtime());
        App::new(&self.service.client(), runtime, start, options, || {})
    }

    /// Opens a client once the one before is gone, whose last work can take a moment to let go.
    pub fn reopen(&self) -> App {
        let since = Instant::now();
        loop {
            let app = self.open("/");
            if !app.state().uploads().is_empty() || since.elapsed() > SOON {
                return app;
            }
        }
    }

    /// What is noted on disk of unfinished uploads.
    pub fn notes(&self) -> Vec<String> {
        fn files(folder: &Path, found: &mut Vec<String>) {
            for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    files(&path, found);
                } else if path.extension().is_some_and(|it| it == "json") {
                    found.extend(fs::read_to_string(path));
                }
            }
        }
        let mut found = Vec::new();
        files(&self.folder.join("state"), &mut found);
        found
    }
}

pub fn share() -> String {
    format!("/contexts/{SHARED}")
}
