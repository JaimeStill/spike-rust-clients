//! A file on its way to a service that this module can make fail.

use std::fs;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use native_core::error::Error;
use native_core::events::Reconnect;
use native_fixture::server::Connection;
use native_fixture::uploads::Uploads;
use native_http::file::Source;
use native_http::upload::{Options, Progress, Upload};

use super::{SOON, Service, folder, runtime};

pub const MIB: usize = 1 << 20;

pub const PATH: [&str; 1] = ["uploads"];

/// Bytes that differ from place to place, so that a piece in the wrong place shows.
pub fn bytes(length: usize) -> Vec<u8> {
    let words = (0..length.div_ceil(8) as u64).flat_map(|word| (word * 31).to_le_bytes());
    words.take(length).collect()
}

pub fn uploads(limit: usize) -> Uploads {
    Uploads::new(limit, |name, media_type, bytes| {
        let length = bytes.len();
        (201, format!(r#"["{name}","{media_type}",{length}]"#))
    })
}

pub fn serve(uploads: &Uploads) -> Service {
    let (tears, answers) = (uploads.clone(), uploads.clone());
    Service::tearing(
        move |request| tears.tear(request),
        move |request, stream| {
            answers.answer(request, stream);
            Connection::Closes
        },
    )
}

pub fn quick() -> Options {
    let delay = Duration::from_millis(1);
    Options {
        retry: Reconnect {
            attempts: 3,
            delay,
            longest_delay: delay,
        },
        ..Options::default()
    }
}

pub struct Case {
    pub service: Service,
    pub path: PathBuf,
}

impl Case {
    pub fn new(test: &str, uploads: &Uploads, length: usize) -> Self {
        let path = folder(test).join("tape é.bin");
        fs::write(&path, bytes(length)).unwrap();
        Self {
            service: serve(uploads),
            path,
        }
    }

    pub fn upload(&self) -> Upload {
        self.upload_with(quick())
    }

    pub fn upload_with(&self, options: Options) -> Upload {
        let source = self.service.wait(Source::open(&self.path)).unwrap();
        let source = (source, "audio/flac");
        Upload::new(&self.service.client(), &PATH, source, options).unwrap()
    }

    pub fn send(&self, upload: &mut Upload) -> (Result<Arrived, Error>, Vec<Progress>) {
        let (sender, told) = channel();
        let sent = upload.send(move |progress| _ = sender.send(progress));
        (self.service.wait(sent), told.iter().collect())
    }

    /// The methods of the requests so far, and where each piece started.
    pub fn requests(&self) -> Vec<String> {
        let requests = self.service.arrived().into_iter();
        let line = |request: native_fixture::server::Received| {
            let (method, _) = request.line.split_once(' ').unwrap();
            let offset = request.header("upload-offset");
            offset.map_or(method.to_owned(), |at| format!("{method} {at}"))
        };
        requests.map(line).collect()
    }
}

pub type Arrived = (String, String, usize);

pub fn arrived(length: usize) -> Arrived {
    ("tape é.bin".to_owned(), "audio/flac".to_owned(), length)
}

/// Pauses an upload while the answer to piece `piece` is held back.
pub fn paused(case: &Case, piece: usize) -> Upload {
    let mut upload = case.upload();
    let (sender, told) = channel();
    let mut seen = 0;
    {
        let runtime = runtime();
        let mut sending = Box::pin(upload.send::<Arrived>(move |it| _ = sender.send(it)));
        let mut context = std::task::Context::from_waker(std::task::Waker::noop());
        while seen < piece {
            let is_over = runtime.block_on(std::future::poll_fn(|_| {
                std::task::Poll::Ready(sending.as_mut().poll(&mut context).is_ready())
            }));
            assert!(!is_over);
            seen += case
                .service
                .arrived()
                .iter()
                .filter(|it| it.line.starts_with("PATCH"))
                .count();
            std::thread::yield_now();
        }
    }
    drop(told);
    upload
}

/// What is done to a file that is on its way.
pub type Change = Box<dyn FnOnce(&Case)>;

/// Changes the file once the first of its three blocks was sent.
pub fn changed_by(
    test: &str,
    change: impl FnOnce(&Case),
) -> (Result<Arrived, Error>, Uploads, u64) {
    let length = 9 * MIB;
    let (uploads, release) = uploads(4 * MIB).holds("PATCH", 1);
    let case = Case::new(test, &uploads, length);
    let (sender, told) = channel();
    let mut upload = case.upload();
    let answer = std::thread::scope(|scope| {
        let sending = scope.spawn(|| {
            let sent = upload.send(move |it| _ = sender.send(it));
            runtime().block_on(sent)
        });
        until_sent(&told, 4 * MIB as u64);
        change(&case);
        release.send(()).unwrap();
        sending.join().unwrap()
    });
    (answer, uploads, length as u64)
}

pub fn until_sent(told: &Receiver<Progress>, length: u64) {
    let is_sent = |it| matches!(it, Progress::Sending { sent, .. } if sent == length);
    while !is_sent(told.recv_timeout(SOON).unwrap()) {}
}
