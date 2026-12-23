//! An answer too large to hold, read as it arrives or written to a file.

use std::fmt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::client::Client;
use crate::digest::{Digest, Hasher};
use crate::file::{Partial, beside, failed};
use crate::leftovers::Leftovers;
use crate::runtime::{blocking, within};
use native_core::error::Error;
use native_core::request::Verb;

use crate::transport::{Answer, Content, Outgoing};

/// How much is collected before it is written.
const WRITE: usize = 256 << 10;

/// What a download has to turn out to be, as the service's record of it says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Promise {
    /// Its length in bytes. Not one more is read.
    pub length: u64,
    /// Its digest.
    pub digest: Digest,
}

/// An answer whose body is still arriving. Dropping it closes the connection. The service's word for its
/// length and for its type is untrusted: [`save`](Self::save) checks the first, and the second only chooses
/// how to show it.
pub struct Download {
    answer: Answer,
    idle: Duration,
}

impl Client {
    /// Opens the content at `path`. It may take as long as it needs, and fails with [`Error::Timeout`] once
    /// nothing arrives for [`Options::idle_timeout`](crate::client::Options::idle_timeout).
    pub async fn download(&self, path: &[&str]) -> Result<Download, Error> {
        let outgoing = Outgoing {
            verb: Verb::Get,
            target: self.target(path, &[])?,
            accept: "*/*",
            headers: Vec::new(),
            body: Content::default(),
        };
        let answer = within(self.options().request_timeout, self.open(outgoing)).await?;
        Ok(Download {
            answer,
            idle: self.options().idle_timeout,
        })
    }
}

impl Download {
    /// Its media type in lowercase, without parameters, and empty when the service gives none.
    pub fn media_type(&self) -> &str {
        &self.answer.media_type
    }

    /// The first `limit` bytes, or all of them when there are no more than that, and whether those are all.
    /// The rest isn't read.
    pub async fn start(mut self, limit: usize) -> Result<(Vec<u8>, bool), Error> {
        let mut start = Vec::new();
        while let Some(chunk) = within(self.idle, self.answer.chunk()).await? {
            let room = limit - start.len();
            start.extend_from_slice(&chunk[..chunk.len().min(room)]);
            if chunk.len() > room {
                return Ok((start, false));
            }
        }
        Ok((start, true))
    }

    /// All of it, which has to be what `promise` says. `read` is told how many bytes have come.
    pub async fn whole(mut self, promise: Promise, read: impl Fn(u64)) -> Result<Vec<u8>, Error> {
        let mut whole = Vec::new();
        let mut hasher = Hasher::new();
        while let Some(chunk) = within(self.idle, self.answer.chunk()).await? {
            let length = whole.len() as u64 + chunk.len() as u64;
            if length > promise.length {
                let detail = format!("more than its {} bytes arrived", promise.length);
                return Err(Error::Corrupt(detail));
            }
            hasher.push(&chunk);
            whole.extend_from_slice(&chunk);
            read(length);
        }
        if whole.len() as u64 != promise.length {
            let detail = format!("{} of its {} bytes arrived", whole.len(), promise.length);
            return Err(Error::Corrupt(detail));
        }
        if hasher.finish() != promise.digest {
            return Err(Error::Corrupt("its digest is another".to_owned()));
        }
        Ok(whole)
    }

    /// Writes it to the file `to`, which is replaced once everything has arrived and is what `promise` says,
    /// and left as it was otherwise. `written` is told how many bytes have been. Cancelling it leaves nothing
    /// behind.
    pub async fn save(
        self,
        to: &Path,
        promise: Promise,
        leftovers: Option<&Leftovers>,
        written: impl Fn(u64),
    ) -> Result<(), Error> {
        let path = beside(to)?;
        let Some(leftovers) = leftovers else {
            return self.write(path, to, promise, written).await;
        };
        let noted = leftovers.note(&path).await;
        let saved = self.write(path.clone(), to, promise, written).await;
        if let Some(noted) = noted {
            leftovers.settle(noted, path).await;
        }
        saved
    }

    async fn write(
        mut self,
        path: PathBuf,
        to: &Path,
        promise: Promise,
        written: impl Fn(u64),
    ) -> Result<(), Error> {
        let promised = promise.length.to_string();
        if let Some(length) = self.answer.header("content-length")
            && length != promised
        {
            let detail = format!("{length} bytes were announced, and not {promised}");
            return Err(Error::Corrupt(detail));
        }
        let to = to.to_owned();
        let begun = blocking(move || {
            let partial = Partial::create_at(path, &to);
            let partial = partial.map_err(|error| failed("write", &to, &error))?;
            Ok((partial, Hasher::new()))
        })
        .await?;
        let (mut partial, mut hasher) = begun;
        let mut length = 0;
        let mut is_over = false;
        while !is_over {
            let mut piece = Vec::with_capacity(WRITE);
            while piece.len() < WRITE {
                let Some(chunk) = within(self.idle, self.answer.chunk()).await? else {
                    is_over = true;
                    break;
                };
                piece.extend_from_slice(&chunk);
            }
            length += piece.len() as u64;
            if length > promise.length {
                let detail = format!("more than its {promised} bytes arrived");
                return Err(Error::Corrupt(detail));
            }
            (partial, hasher) = blocking(move || {
                partial.write(&piece)?;
                hasher.push(&piece);
                Ok((partial, hasher))
            })
            .await?;
            written(length);
        }
        if length != promise.length {
            let detail = format!("{length} of its {promised} bytes arrived");
            return Err(Error::Corrupt(detail));
        }
        if hasher.finish() != promise.digest {
            return Err(Error::Corrupt("its digest is another".to_owned()));
        }
        blocking(move || partial.keep()).await
    }
}

impl fmt::Debug for Download {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Download({:?})", self.media_type())
    }
}
