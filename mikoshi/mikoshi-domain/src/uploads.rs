//! Files on their way into a context.
//!
//! An [`Order`] is all it takes to send one, and to go on after a restart: where the file is, where it goes,
//! and how far it came. Sending it uploads the file, which makes an item of it, and then places that item.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use native_core::error::Error as ServiceError;
use native_core::page::PageRequest;
use native_http::client::Client;
use native_http::file::Source;
use native_http::runtime::pause;
use native_http::upload::{Options, Progress, Ticket, Upload};
use serde::{Deserialize, Serialize};

use crate::content::kind::media_type_of;
use crate::error::Error;
use crate::id::{ContextId, ItemId};
use crate::items::{Item, ItemType, Items};

const PATH: [&str; 1] = ["uploads"];

/// A file to bring into a context.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Order {
    /// Where the file is.
    pub path: PathBuf,
    /// The context it goes in, which can't be a query context.
    pub context: ContextId,
    /// How far it came.
    pub reached: Reached,
}

/// How far an [`Order`] came, as far as the service keeps it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Reached {
    /// Nowhere.
    #[default]
    Nothing,
    /// The service has room for it, and maybe some of it.
    Sending(Ticket),
    /// All of it was sent, and no answer to that has come yet, so the service may have made an item of it. Sending it
    /// again asks how much the service has, and makes no second item.
    Sent(Ticket),
    /// It is this item, which isn't known to be in the context yet.
    Arrived(ItemId),
}

impl Reached {
    /// What finds the upload at the service, where it may still hold it.
    pub fn ticket(&self) -> Option<&Ticket> {
        match self {
            Self::Sending(ticket) | Self::Sent(ticket) => Some(ticket),
            Self::Nothing | Self::Arrived(_) => None,
        }
    }
}

/// How an [`Order`] stands. Each says all there is to say, so only the latest counts.
#[derive(Debug, Clone, PartialEq)]
pub struct Now {
    /// The file's length in bytes.
    pub length: u64,
    /// How far it came.
    pub reached: Reached,
    /// What is done for it.
    pub doing: Doing,
}

/// What is done for an [`Order`].
#[derive(Debug, Clone, PartialEq)]
pub enum Doing {
    /// The file is read through, of which this many bytes are done.
    Reading(u64),
    /// It is sent, of which this many bytes are done.
    Sending(u64),
    /// The service makes an item of it.
    Finishing,
    /// The item is placed.
    Placing,
    /// Something went wrong, and it is tried again in a moment.
    Waiting(Error),
}

/// What became of an [`Order`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placed {
    /// The item.
    pub item: ItemId,
    /// Whether it was in the context before.
    pub was_there: bool,
}

/// What became of an [`Order`] that was cancelled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cancelled {
    /// Nothing of it is left.
    Stopped,
    /// The service had all of it first. It is this item, which wasn't placed and wasn't deleted.
    Arrived(ItemId),
}

/// The operations on uploads.
#[derive(Debug, Clone)]
pub struct Uploads {
    client: Client,
    items: Items,
    options: Options,
}

type Tell = Arc<dyn Fn(Now) + Send + Sync>;

/// Commands, which change what the service holds.
impl Uploads {
    /// Makes the service over `client`.
    pub fn new(client: Client, options: Options) -> Self {
        Self {
            items: Items::new(client.clone()),
            client,
            options,
        }
    }

    /// Sends `order`, from where it is. `tell` is called on the runtime's threads, and only passes on what it
    /// is told. Dropping this pauses it: the same order with what [`Now::reached`] said last goes on.
    ///
    /// `noted` is awaited for each ticket the service gives, after `tell` was told it and before anything of the
    /// file is sent. It ends once the ticket is where a restart finds it, or can't be. So a file is never sent
    /// twice because what was known of the first time is gone.
    ///
    /// A file that changed on the way is refused with [`ServiceError::FileChanged`], and one that has changed
    /// since the order came so far is too. To send it as it is now takes a new order.
    ///
    /// When the answer to the last piece is lost, the service has forgotten the upload and the item is looked
    /// for by its content and name. The service itself makes no second item of the same content and name, so
    /// one found that way is the one it would have given.
    pub async fn send<F: Future<Output = ()>>(
        &self,
        order: &Order,
        tell: impl Fn(Now) + Send + Sync + 'static,
        noted: impl Fn(Ticket) -> F,
    ) -> Result<Placed, Error> {
        let tell: Tell = Arc::new(tell);
        if let Reached::Arrived(item) = order.reached {
            return self.place(item, order, 0, true, &tell).await;
        }
        let source = Source::open(&order.path).await?;
        let (name, length) = (source.name().to_owned(), source.length());
        let media_type = media_type_of(&name);
        let mut upload = Upload::new(&self.client, &PATH, (source, media_type), self.options)?;
        if let Some(ticket) = order.reached.ticket() {
            upload = upload.resuming(ticket.clone());
        }
        // What was told last, so that each step begins from there.
        let known = Known::new(Mutex::new(order.reached.clone()));
        let mut was_forgotten = false;
        let item = loop {
            let is_new = upload.ticket().is_none();
            upload.begin(told(&tell, length, &known)).await?;
            if is_new && let Some(ticket) = upload.ticket() {
                noted(ticket.clone()).await;
            }
            match upload.send::<Item>(told(&tell, length, &known)).await {
                Ok(item) => break item.id,
                Err(ServiceError::UnknownUpload) if !was_forgotten => {
                    was_forgotten = true;
                    if let Some(digest) = upload.digest().copied()
                        && let Some(item) = self.find(*digest.as_bytes(), &name).await?
                    {
                        break item;
                    }
                    *lock(&known) = Reached::Nothing;
                }
                Err(error) => return Err(error.into()),
            }
        };
        self.place(item, order, length, false, &tell).await
    }

    /// Gives `order` up, from where it is, and has the service drop what it holds of it. Nobody may be sending
    /// it.
    pub async fn cancel(&self, order: &Order) -> Result<Cancelled, Error> {
        let ticket = match &order.reached {
            Reached::Nothing => return Ok(Cancelled::Stopped),
            Reached::Arrived(item) => return Ok(Cancelled::Arrived(*item)),
            Reached::Sending(ticket) | Reached::Sent(ticket) => ticket,
        };
        let held = self.trying(|| async { Ok(self.client.cancel_upload(&PATH, ticket).await?) });
        if held.await? {
            return Ok(Cancelled::Stopped);
        }
        let name = order.path.file_name().unwrap_or_default().to_string_lossy();
        let found = self.find(*ticket.digest().as_bytes(), &name).await?;
        Ok(found.map_or(Cancelled::Stopped, Cancelled::Arrived))
    }

    /// The file item with this content and this name.
    async fn find(&self, digest: [u8; 32], name: &str) -> Result<Option<ItemId>, Error> {
        let mut request = PageRequest::default();
        loop {
            let page = self.trying(|| self.items.of_content(digest.into(), &request));
            let page = page.await?;
            let mut items = page.items.iter().flatten();
            let is_it = |item: &&Item| item.name == name && item.item_type == ItemType::File;
            if let Some(item) = items.find(is_it) {
                return Ok(Some(item.id));
            }
            match request.following(&page)? {
                Some(next) => request = next,
                None => return Ok(None),
            }
        }
    }

    /// Places the item, after a look whether it is there already. An order that had come this far before may
    /// have placed it itself, so then it isn't said to have been there.
    async fn place(
        &self,
        item: ItemId,
        order: &Order,
        length: u64,
        is_again: bool,
        tell: &Tell,
    ) -> Result<Placed, Error> {
        tell(Now {
            length,
            reached: Reached::Arrived(item),
            doing: Doing::Placing,
        });
        let context = order.context;
        let was_there = !is_again && self.trying(|| self.items.is_placed(item, context)).await?;
        if !was_there {
            let write = self.client.write();
            self.trying(|| self.items.place(item, context, &write))
                .await?;
        }
        Ok(Placed { item, was_there })
    }

    /// Does what is safe to do twice, again after a failure that may pass.
    async fn trying<T, F: Future<Output = Result<T, Error>>>(
        &self,
        attempt: impl Fn() -> F,
    ) -> Result<T, Error> {
        let mut failures = 0;
        loop {
            match attempt().await {
                Err(error)
                    if error.is_transient() && failures + 1 < self.options.retry.attempts =>
                {
                    failures += 1;
                    pause(self.options.retry.wait(failures)).await;
                }
                ended => return ended,
            }
        }
    }
}

/// How far an order came, which each step of it goes on from.
type Known = Arc<Mutex<Reached>>;

fn lock(known: &Known) -> std::sync::MutexGuard<'_, Reached> {
    known
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Makes of each step of an upload how its order stands.
fn told(tell: &Tell, length: u64, known: &Known) -> impl Fn(Progress) + Send + Sync + 'static {
    let (tell, known) = (Arc::clone(tell), Arc::clone(known));
    move |progress| {
        let mut known = lock(&known);
        let ticket = known.ticket().cloned();
        let doing = match progress {
            Progress::Reading(read) => Doing::Reading(read),
            Progress::Begun(ticket) => {
                *known = Reached::Sending(ticket);
                Doing::Sending(0)
            }
            Progress::Sending(count) => {
                // It is sent still, or the service has just said how much it holds, so it has made nothing of it.
                if let Some(ticket) = ticket {
                    *known = Reached::Sending(ticket);
                }
                Doing::Sending(count)
            }
            Progress::Finishing => {
                if let Some(ticket) = ticket {
                    *known = Reached::Sent(ticket);
                }
                Doing::Finishing
            }
            Progress::Waiting(error) => Doing::Waiting(error.into()),
        };
        tell(Now {
            length,
            reached: known.clone(),
            doing,
        });
    }
}
