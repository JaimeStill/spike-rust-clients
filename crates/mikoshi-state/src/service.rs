//! What a client asks Mikoshi for, and how often.

use std::num::NonZeroUsize;
use std::sync::Arc;
use std::time::Duration;

use mikoshi_domain::contexts::{Context, Contexts, Name, Path};
use mikoshi_domain::error::Error;
use mikoshi_domain::id::ContextId;
use mikoshi_domain::items::Items;
use mikoshi_domain::search::Searches;
use native_sdk::client::Client;
use native_sdk::error::Error as ServiceError;
use native_sdk::gather::gather;
use native_sdk::page::PageRequest;

use crate::command::Change;
use crate::kit::resend::resend;
use crate::request::{Answer, Covered, Found, Names, Outcome, Request, Trouble, is_unanswered};

const READS_AT_ONCE: NonZeroUsize = NonZeroUsize::new(8).unwrap();

/// How a client treats the service.
#[derive(Debug, Clone)]
pub struct Options {
    /// How long to wait before each time something is sent again when no answer came: a read, or a change that
    /// is safe to send twice. There are as many more sends as pauses.
    pub pauses: Vec<Duration>,
}

impl Default for Options {
    /// Twice more, after half a second and after two.
    fn default() -> Self {
        Self {
            pauses: vec![Duration::from_millis(500), Duration::from_secs(2)],
        }
    }
}

/// Mikoshi, as a client asks it for things: a [`Request`] goes in and its [`Answer`] comes out, both plain
/// data. It needs no state and no UI. It sends again what got no answer, where that is safe.
#[derive(Debug, Clone)]
pub struct Service {
    contexts: Contexts,
    items: Items,
    searches: Searches,
    pauses: Arc<[Duration]>,
}

impl Service {
    /// The service `client` reaches.
    pub fn new(client: &Client, options: Options) -> Self {
        Self {
            contexts: Contexts::new(client.clone()),
            items: Items::new(client.clone()),
            searches: Searches::new(client.clone()),
            pauses: options.pauses.into(),
        }
    }

    /// Asks for what `request` says, and waits for what comes of it.
    pub async fn answer(&self, request: Request) -> Answer {
        match request {
            Request::Path(context) => {
                let path = self.read(|| self.path(context)).await;
                Answer::Path(path)
            }
            Request::Children(_, parent, page) => {
                let children = self.read(|| self.contexts.children(parent, &page)).await;
                Answer::Children(children)
            }
            Request::Covered(context, page) => {
                let covered = self.covered(context, &page).await;
                Answer::Covered(covered)
            }
            Request::Item(item) => {
                let detail = self.read(|| self.items.find(item)).await;
                Answer::Item(Box::new(detail))
            }
            Request::Names(_, contexts, items) => {
                let items = self.items.names(&items).await.into_iter();
                let named = items.filter_map(|(id, name)| Some((id, name.ok()?)));
                let names = Names {
                    items: named.collect(),
                    contexts: self.paths(contexts).await,
                };
                Answer::Names(names)
            }
            Request::Search(search) => {
                let answer = self.read(|| self.searches.run(&search)).await;
                let found = match answer {
                    Ok(answer) => {
                        let names = self.items.names(&answer.items()).await;
                        Ok(Found {
                            matches: answer.matches(&search.query, &names),
                            semantic: answer.semantic,
                        })
                    }
                    Err(error) => Err(error),
                };
                Answer::Search(found)
            }
            Request::Change(change, expected) => {
                Answer::Change(self.change(&change, expected.as_ref()).await)
            }
        }
    }

    async fn read<T, F: Future<Output = Result<T, Error>>>(
        &self,
        mut read: impl FnMut() -> F,
    ) -> Result<T, Error> {
        resend(&self.pauses, is_unanswered, |_| None, |_| read()).await
    }

    async fn path(&self, context: ContextId) -> Result<Path, Error> {
        let path = self.contexts.path(context).await?;
        if path
            .contexts()
            .last()
            .is_some_and(|last| last.id() == context)
        {
            return Ok(path);
        }
        Err(Error::Service(ServiceError::Decode {
            status: 200,
            detail: format!("the path to {context} ends elsewhere"),
        }))
    }

    async fn paths(&self, contexts: Vec<ContextId>) -> Vec<(ContextId, Path)> {
        let read = |id| async move { (id, self.path(id).await) };
        let paths = gather(READS_AT_ONCE, contexts.into_iter().map(read).collect()).await;
        let paths = paths.into_iter();
        paths
            .filter_map(|(id, path)| Some((id, path.ok()?)))
            .collect()
    }

    /// The items with the way to each one's place, for which each path is read once.
    async fn covered(&self, context: ContextId, page: &PageRequest) -> Result<Covered, Error> {
        let page = self.read(|| self.items.covered(context, page)).await?;
        let mut places = Vec::new();
        for item in page.items.iter().flatten() {
            if !item.placements.contains(&context) {
                places.extend(&item.placements);
            }
        }
        places.sort_unstable();
        places.dedup();
        let paths = self.paths(places).await;
        let paths: Vec<Path> = paths.into_iter().map(|(_, path)| path).collect();
        let below = page.items.iter().map(|item| {
            let path = item.as_ref().ok()?.placed_below(context, &paths)?;
            Some(path.names().cloned().collect())
        });
        let below = below.collect();
        Ok(Covered { page, below })
    }

    /// Makes a change. It is sent again after no answer only when its operation says that is safe.
    ///
    /// A rename and a move read the context just before. With `expected`, nothing is sent unless the context
    /// is still in the same place with the same name. Before one is sent again, the context is read again:
    /// when it is as asked, that is the answer, and when it is neither that nor as it was,
    /// [`Trouble::Changed`] leaves it as it is.
    ///
    /// The service takes no precondition, so this closes the gap but for the moment between a read and the
    /// write after it: a change someone makes right then is overwritten. So is one made before a send that
    /// was slow on its way, and got no answer, arrives after all.
    pub async fn change(
        &self,
        change: &Change,
        expected: Option<&Context>,
    ) -> Result<Outcome, Trouble> {
        match change {
            Change::CreateContext(new) => {
                let created = self.send(change, None, |_| async {
                    Ok(self.contexts.create(new).await?)
                });
                created.await.map(Outcome::Created)
            }
            Change::RenameContext(id, name) => {
                let wanted = |before: &Context| (before.parent(), name.clone());
                let rename = || self.contexts.rename(*id, name);
                self.alter(change, *id, expected, wanted, rename).await
            }
            Change::MoveContext(id, to) => {
                let wanted = |before: &Context| {
                    let name = to.name.as_ref().unwrap_or(before.name());
                    (Some(to.parent), name.clone())
                };
                let relocate = || self.contexts.relocate(*id, to);
                self.alter(change, *id, expected, wanted, relocate).await
            }
            Change::DeleteContext {
                context,
                descendants,
            } => {
                let delete = |_| async { Ok(self.contexts.delete(*context, *descendants).await?) };
                self.send(change, Some(()), delete).await?;
                Ok(Outcome::Deleted)
            }
            Change::DeleteItem(item) => {
                let delete = |_| async { Ok(self.items.delete(*item).await?) };
                self.send(change, Some(()), delete).await?;
                Ok(Outcome::ItemDeleted)
            }
            Change::RetryIngest(item) => {
                let retry = |_| async { Ok(self.items.retry(*item).await?) };
                let retried = self.send(change, None, retry).await?;
                Ok(Outcome::Retried(retried.state))
            }
        }
    }

    async fn alter<F: Future<Output = Result<Context, Error>>>(
        &self,
        change: &Change,
        id: ContextId,
        expected: Option<&Context>,
        wanted: impl Fn(&Context) -> (Option<ContextId>, Name),
        write: impl Fn() -> F,
    ) -> Result<Outcome, Trouble> {
        let place = |context: &Context| (context.parent(), context.name().clone());
        let find = || self.contexts.find(id);
        let before = self.read(find).await.map_err(Trouble::NotSent)?;
        let wanted = wanted(&before);
        if let Some(expected) = expected
            && place(expected) != place(&before)
        {
            if place(&before) != wanted {
                return Err(Trouble::Changed { now: before });
            }
            return Ok(Outcome::Altered {
                before: expected.clone(),
                after: before,
            });
        }
        let (was, wanted, write) = (&before, &wanted, &write);
        let send = |is_again: bool| async move {
            if is_again {
                let now = find().await?;
                if place(&now) == *wanted {
                    return Ok(now);
                }
                if place(&now) != place(was) {
                    return Err(Trouble::Changed { now });
                }
            }
            Ok(write().await?)
        };
        let after = self.send(change, None, send).await?;
        Ok(Outcome::Altered { before, after })
    }

    /// Sends a change, and again after no answer when its operation says that is safe. `done` is the answer to
    /// give when sending it again shows that the first did it.
    async fn send<T: Clone, F: Future<Output = Result<T, Trouble>>>(
        &self,
        change: &Change,
        done: Option<T>,
        mut send: impl FnMut(bool) -> F,
    ) -> Result<T, Trouble> {
        let operation = change.operation();
        let pauses: &[Duration] = if operation.is_repeatable() {
            &self.pauses
        } else {
            &[]
        };
        let is_unanswered =
            |trouble: &Trouble| matches!(trouble, Trouble::Failed(error) if is_unanswered(error));
        let was_done = |trouble: &Trouble| match trouble {
            Trouble::Failed(error) if operation.was_done(error) => done.clone(),
            _ => None,
        };
        let mut was_sent_again = false;
        let sent = resend(pauses, is_unanswered, was_done, |is_again| {
            was_sent_again = is_again;
            send(is_again)
        });
        match sent.await {
            Err(Trouble::Failed(error)) if was_sent_again && leaves_open(&error) => {
                Err(Trouble::Unsure(error))
            }
            other => other,
        }
    }
}

/// Whether a refusal of a change sent again leaves open whether the first was done. One that says how things
/// are now doesn't.
fn leaves_open(error: &Error) -> bool {
    !is_unanswered(error) && !error.is_gone() && !matches!(error, Error::Unconfirmed { .. })
}
