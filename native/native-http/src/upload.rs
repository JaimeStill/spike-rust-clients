//! Sending a file in pieces, so that what has arrived survives a lost connection and a restart.
//!
//! It speaks draft-ietf-httpbis-resumable-upload-16, as go-web-sdk's `upload` package serves it. The service
//! holds how far an upload got. Each piece says where it starts, and the service takes it whole or not at all,
//! and only at that place, so no piece can be added twice. An [`Upload`] that doesn't know how far it is, after
//! a failure or after it was paused, asks before it sends.
//!
//! The file is read through once before anything is sent, and each piece is checked against that reading. The
//! service is told the whole file's digest first, and finishes only when what it holds has that digest.

use std::future::Future;
use std::pin::pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use native_core::request::{JSON, Verb};

use crate::client::Client;
use crate::digest::Digest;
use crate::file::{BLOCK, Print, Source};
use crate::runtime::{pause, within};
use crate::transport::{Answer, Content, Outgoing, Taken};
use native_core::error::Error;
use native_core::escape::escape;
use native_core::events::Reconnect;

/// How an upload deals with a service that fails or is slow.
#[derive(Debug, Clone, Copy, Default)]
pub struct Options {
    /// How failures are met. Each piece that arrives starts the count again.
    pub retry: Reconnect,
    /// How long it waits.
    pub patience: Patience,
}

/// How long an upload waits before it takes a connection for lost.
#[derive(Debug, Clone, Copy)]
pub struct Patience {
    /// The longest the connection may take nothing more of a piece, or leave it without an answer.
    pub piece: Duration,
    /// The same for the last piece, whose answer comes once the service has stored the whole file.
    pub last: Duration,
}

impl Default for Patience {
    /// go-web-sdk cuts a client that sends less than 64 KiB a second after 30 seconds' grace, which a piece of
    /// 4 MiB reaches after 94, so two minutes outlast it. Nothing says how long storing a file takes, so ten
    /// minutes is a judgement. An upload that gave up asks how far it is, and finishes again.
    fn default() -> Self {
        Self {
            piece: Duration::from_secs(120),
            last: Duration::from_secs(600),
        }
    }
}

/// What finds an upload again after a restart, with the file it was of.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ticket {
    id: String,
    length: u64,
    digest: Digest,
}

impl Ticket {
    /// The digest of the whole file.
    pub fn digest(&self) -> &Digest {
        &self.digest
    }

    /// The length of the whole file.
    pub fn length(&self) -> u64 {
        self.length
    }
}

/// What an upload is doing.
#[derive(Debug, Clone, PartialEq)]
pub enum Progress {
    /// It has read this many bytes of the file, before it sends any.
    Reading(u64),
    /// The service has made room for it. The ticket finds it after a restart.
    Begun(Ticket),
    /// This many bytes are with the service or on their way. It falls back when some were lost.
    Sending(u64),
    /// Everything was sent, and the service is storing it.
    Finishing,
    /// It failed, and tries again in a moment.
    Waiting(Error),
}

/// One file on its way to the service.
///
/// [`send`](Self::send) does all of it. Dropping that future pauses the upload, and sending again goes on from
/// what the service holds. Dropped before [`Progress::Begun`], it may leave the service an empty upload that
/// nobody knows, which expires by itself.
#[derive(Debug)]
pub struct Upload {
    client: Client,
    path: Vec<String>,
    source: Source,
    media_type: String,
    options: Options,
    print: Option<Print>,
    ticket: Option<Ticket>,
    offset: Option<u64>,
    piece: usize,
}

enum Step<T> {
    Further,
    Done(T),
}

impl Upload {
    /// An upload of `source`, to be created at `path`. Nothing is read or sent yet.
    pub fn new(
        client: &Client,
        path: &[&str],
        source: (Source, &str),
        options: Options,
    ) -> Result<Self, Error> {
        options.retry.check()?;
        client.target(path, &[])?;
        let (source, media_type) = source;
        Ok(Self {
            client: client.clone(),
            path: path.iter().map(|&part| part.to_owned()).collect(),
            source,
            media_type: media_type.to_owned(),
            options,
            print: None,
            ticket: None,
            offset: None,
            piece: BLOCK,
        })
    }

    /// Takes up the upload that `ticket` names, which has to be of the same bytes. Sending finds that out.
    pub fn resuming(self, ticket: Ticket) -> Self {
        Self {
            ticket: Some(ticket),
            offset: None,
            ..self
        }
    }

    /// The file.
    pub fn source(&self) -> &Source {
        &self.source
    }

    /// What finds it again, once the service has made room for it.
    pub fn ticket(&self) -> Option<&Ticket> {
        self.ticket.as_ref()
    }

    /// The digest of the file, once it has been read.
    pub fn digest(&self) -> Option<&Digest> {
        self.print.as_ref().map(|print| &print.whole)
    }

    /// Reads the file and has the service make room for it, unless it has some already. Nothing of the file is
    /// sent, so a caller can write the ticket down first, and no piece then goes where nobody finds it again.
    /// [`send`](Self::send) does this too when it wasn't done. It tells and fails as that does.
    pub async fn begin(
        &mut self,
        tell: impl Fn(Progress) + Send + Sync + 'static,
    ) -> Result<(), Error> {
        let tell: Tell = Arc::new(tell);
        self.go_on::<serde::de::IgnoredAny>(&tell, |upload| upload.ticket.is_some())
            .await
            .map(|_| ())
    }

    /// Sends what the service doesn't hold yet, and gives its answer to the whole file. `tell` is called on
    /// the runtime's threads, so it only passes on what it is told.
    ///
    /// A failure that may pass is met as [`Options::retry`] says, and given once that is used up: sending again
    /// goes on. After [`Error::UnknownUpload`], sending again begins anew. After [`Error::FileChanged`], the
    /// file has to be opened again.
    pub async fn send<T: DeserializeOwned>(
        &mut self,
        tell: impl Fn(Progress) + Send + Sync + 'static,
    ) -> Result<T, Error> {
        let tell: Tell = Arc::new(tell);
        // It goes on until there is an answer, since nothing else is enough.
        match self.go_on(&tell, |_| false).await? {
            Some(answer) => Ok(answer),
            None => Err(Error::UnknownUpload),
        }
    }

    /// Takes steps until one gives the answer, or until `is_enough`.
    async fn go_on<T: DeserializeOwned>(
        &mut self,
        tell: &Tell,
        is_enough: impl Fn(&Self) -> bool,
    ) -> Result<Option<T>, Error> {
        if self.print.is_none() {
            let read = |read| tell(Progress::Reading(read));
            self.print = Some(self.source.print(read).await?);
        }
        let digest = self.print.as_ref().map(|print| print.whole);
        let is_same = |ticket: &Ticket| {
            Some(ticket.digest) == digest && ticket.length == self.source.length()
        };
        if self.ticket.as_ref().is_some_and(|ticket| !is_same(ticket)) {
            return Err(Error::FileChanged);
        }
        let mut failures = 0;
        while !is_enough(self) {
            let before = self.offset;
            match self.step(tell).await {
                Ok(Step::Done(answer)) => return Ok(Some(answer)),
                Ok(Step::Further) => {
                    if before.is_some() {
                        failures = 0;
                    }
                }
                Err(Error::UnknownUpload) => {
                    self.ticket = None;
                    return Err(Error::UnknownUpload);
                }
                Err(error) => {
                    failures += 1;
                    if !may_pass(&error) || failures >= self.options.retry.attempts {
                        return Err(error);
                    }
                    tell(Progress::Waiting(error));
                    pause(self.options.retry.wait(failures)).await;
                }
            }
        }
        Ok(None)
    }

    /// Has the service drop what it holds. It says whether there was anything: when there wasn't, after all of
    /// the file was sent, the service may have finished first.
    pub async fn cancel(&mut self) -> Result<bool, Error> {
        let Some(ticket) = self.ticket.take() else {
            return Ok(false);
        };
        match drop_upload(&self.client, &self.path, &ticket).await {
            Err(error) => {
                self.ticket = Some(ticket);
                Err(error)
            }
            held => held,
        }
    }

    async fn step<T: DeserializeOwned>(&mut self, tell: &Tell) -> Result<Step<T>, Error> {
        let Some(ticket) = self.ticket.clone() else {
            let ticket = self.create().await?;
            self.offset = Some(0);
            self.ticket = Some(ticket.clone());
            tell(Progress::Begun(ticket));
            return Ok(Step::Further);
        };
        // Whatever becomes of the request, a cancelled one included, the offset is unknown until it answers.
        match self.offset.take() {
            None => {
                let answer = held(&self.client, &self.path, &ticket).await?;
                let offset = offset_of(&answer, 0, ticket.length)?;
                self.limit(&answer);
                self.offset = Some(offset);
                tell(Progress::Sending(offset));
                Ok(Step::Further)
            }
            Some(offset) => self.append(&ticket, offset, tell).await,
        }
    }

    async fn create(&mut self) -> Result<Ticket, Error> {
        let Some(digest) = self.digest().copied() else {
            return Err(Error::FileChanged);
        };
        let length = self.source.length();
        let path: Vec<&str> = self.path.iter().map(String::as_str).collect();
        let (size, field) = (length.to_string(), digest.field());
        let name = format!(
            "attachment; filename*=UTF-8''{}",
            escape(self.source.name())
        );
        let outgoing = Outgoing {
            verb: Verb::Post,
            target: self.client.target(&path, &[])?,
            accept: JSON,
            headers: vec![
                ("upload-complete", "?0"),
                ("upload-length", &size),
                ("repr-digest", &field),
                ("content-type", &self.media_type),
                ("content-disposition", &name),
            ],
            body: Content::default(),
        };
        let limit = self.client.options().request_timeout;
        let answer = within(limit, self.client.open(outgoing)).await?;
        // Only the id is taken from it. An address could lead to another machine.
        let location = answer.header("location").unwrap_or_default();
        let id = location.trim_end_matches('/').rsplit('/').next();
        let is_word = |byte: u8| byte.is_ascii_alphanumeric() || b"-_~".contains(&byte);
        let id = id.filter(|id| !id.is_empty() && id.bytes().all(is_word));
        let Some(id) = id else {
            let detail = format!("{location:?} doesn't end in an upload's id");
            return Err(undecodable(&answer, detail));
        };
        let id = id.to_owned();
        self.limit(&answer);
        Ok(Ticket { id, length, digest })
    }

    async fn append<T: DeserializeOwned>(
        &mut self,
        ticket: &Ticket,
        offset: u64,
        tell: &Tell,
    ) -> Result<Step<T>, Error> {
        let mut bytes = match &self.print {
            Some(print) if offset < ticket.length => {
                self.source.rest_of_block(print, offset).await?
            }
            _ => Vec::new(),
        };
        bytes.truncate(self.piece);
        let end = offset + bytes.len() as u64;
        let is_last = end == ticket.length;
        if is_last {
            self.source.check().await?;
        }
        if is_last && bytes.is_empty() {
            tell(Progress::Finishing);
        }
        let digest = Digest::of(&bytes).field();
        let at = offset.to_string();
        let taken = Arc::new(AtomicU64::new(offset));
        let body = {
            let (taken, tell) = (Arc::clone(&taken), Arc::clone(tell));
            let taken: Taken = Box::new(move |length| {
                let length = length as u64;
                let so_far = taken.fetch_add(length, Ordering::Relaxed) + length;
                tell(Progress::Sending(so_far));
                if is_last && so_far == end {
                    tell(Progress::Finishing);
                }
            });
            Content::told(bytes, taken)
        };
        let outgoing = Outgoing {
            verb: Verb::Patch,
            target: target_of(&self.client, &self.path, ticket)?,
            accept: JSON,
            headers: vec![
                ("content-type", "application/partial-upload"),
                ("upload-offset", &at),
                ("upload-complete", if is_last { "?1" } else { "?0" }),
                ("content-digest", &digest),
            ],
            body,
        };
        let patience = self.options.patience;
        let patience = if is_last {
            patience.last
        } else {
            patience.piece
        };
        let sent = self.client.exchange(outgoing);
        let mut answer = while_moving(patience, &taken, sent).await?;
        let is_final = answer.header("upload-complete") == Some("?1");
        if answer.is_success() && is_last {
            if !is_final {
                let detail = "the upload is still open after its last piece".to_owned();
                return Err(undecodable(&answer, detail));
            }
            let decoded = within(patience, self.client.decode(answer)).await;
            return decoded.map(|it| Step::Done(it.value));
        }
        if answer.is_success() {
            self.offset = Some(offset_of(&answer, offset + 1, end)?);
            self.limit(&answer);
            return Ok(Step::Further);
        }
        let held = offset_of(&answer, 0, ticket.length).ok();
        let shorter = self.limit(&answer);
        let status = answer.status;
        let limit = self.client.options().request_timeout;
        let refused = within(limit, async { Ok(self.client.refusal(&mut answer).await) });
        let refused = refused.await?;
        match status {
            404 => Err(Error::UnknownUpload),
            // The whole file was judged and refused. One that the service couldn't store comes here with a 5xx
            // and the same field, and is kept for another try.
            _ if is_final && !may_pass(&refused) => {
                self.ticket = None;
                Err(refused)
            }
            409 => {
                self.offset = held;
                Err(refused)
            }
            413 if shorter => {
                self.offset = Some(offset);
                Ok(Step::Further)
            }
            _ => Err(refused),
        }
    }

    /// Takes the most bytes the service accepts in one piece, and says whether that is fewer than before.
    fn limit(&mut self, answer: &Answer) -> bool {
        let field = answer.header("upload-limit").unwrap_or_default();
        let members = field.split(',').filter_map(|it| it.trim().split_once('='));
        let sizes = members.filter(|(name, _)| *name == "max-append-size");
        let mut sizes = sizes.filter_map(|(_, size)| size.parse::<usize>().ok());
        let before = self.piece;
        if let Some(size) = sizes.next().filter(|size| *size > 0) {
            self.piece = size.min(BLOCK);
        }
        self.piece < before
    }
}

type Tell = Arc<dyn Fn(Progress) + Send + Sync>;

impl Client {
    /// How many bytes the service holds of the upload that `ticket` names, or [`Error::UnknownUpload`]. It
    /// changes nothing, so a read-only client may ask.
    pub async fn uploaded(&self, path: &[&str], ticket: &Ticket) -> Result<u64, Error> {
        let path: Vec<String> = path.iter().map(|&part| part.to_owned()).collect();
        let answer = held(self, &path, ticket).await?;
        offset_of(&answer, 0, ticket.length)
    }

    /// Has the service drop the upload that `ticket` names, and says whether it held it.
    pub async fn cancel_upload(&self, path: &[&str], ticket: &Ticket) -> Result<bool, Error> {
        let path: Vec<String> = path.iter().map(|&part| part.to_owned()).collect();
        drop_upload(self, &path, ticket).await
    }
}

fn target_of(client: &Client, path: &[String], ticket: &Ticket) -> Result<String, Error> {
    let path = path.iter().map(String::as_str);
    let path: Vec<&str> = path.chain([ticket.id.as_str()]).collect();
    client.target(&path, &[])
}

async fn ask(client: &Client, verb: Verb, target: String) -> Result<Answer, Error> {
    let outgoing = Outgoing {
        verb,
        target,
        accept: JSON,
        headers: Vec::new(),
        body: Content::default(),
    };
    let answer = within(client.options().request_timeout, client.open(outgoing));
    answer.await.map_err(|error| match error {
        Error::Refused(problem) if problem.status == 404 => Error::UnknownUpload,
        error => error,
    })
}

async fn held(client: &Client, path: &[String], ticket: &Ticket) -> Result<Answer, Error> {
    ask(client, Verb::Head, target_of(client, path, ticket)?).await
}

async fn drop_upload(client: &Client, path: &[String], ticket: &Ticket) -> Result<bool, Error> {
    match ask(client, Verb::Delete, target_of(client, path, ticket)?).await {
        Ok(_) => Ok(true),
        Err(Error::UnknownUpload) => Ok(false),
        Err(error) => Err(error),
    }
}

/// How far the answer says the upload is, which has to be between `least` and `most`.
fn offset_of(answer: &Answer, least: u64, most: u64) -> Result<u64, Error> {
    let field = answer.header("upload-offset").unwrap_or_default();
    let offset = field.parse().ok();
    offset
        .filter(|offset| (least..=most).contains(offset))
        .ok_or_else(|| {
            let detail = format!("{field:?} isn't an offset between {least} and {most}");
            undecodable(answer, detail)
        })
}

fn undecodable(answer: &Answer, detail: String) -> Error {
    Error::Decode {
        status: answer.status,
        detail,
    }
}

/// Besides what [`Error::is_transient`] says, the service answers 408 to a piece that came too slowly, and 409
/// to one that starts elsewhere than it holds, saying where that is.
fn may_pass(error: &Error) -> bool {
    let is_answered = |status| matches!(status, 408 | 409);
    error.is_transient() || matches!(error, Error::Refused(problem) if is_answered(problem.status))
}

/// Runs `request` until nothing more of it is taken for as long as `patience`.
async fn while_moving<T>(
    patience: Duration,
    taken: &AtomicU64,
    request: impl Future<Output = Result<T, Error>>,
) -> Result<T, Error> {
    let mut request = pin!(request);
    let mut seen = taken.load(Ordering::Relaxed);
    loop {
        match within(patience, request.as_mut()).await {
            Err(Error::Timeout) => {
                let now = taken.load(Ordering::Relaxed);
                if now == seen {
                    return Err(Error::Timeout);
                }
                seen = now;
            }
            ended => return ended,
        }
    }
}
