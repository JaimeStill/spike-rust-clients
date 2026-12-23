//! What a client asks Mikoshi for, and how often.

use std::num::NonZeroUsize;
use std::sync::Arc;
use std::time::Duration;

use mikoshi_domain::chat::{Reply, Sessions};
use mikoshi_domain::contexts::{Context, Contexts, Name, Path};
use mikoshi_domain::error::Error;
use mikoshi_domain::events::Events;
use mikoshi_domain::id::ContextId;
use mikoshi_domain::items::Items;
use mikoshi_domain::rules::Rules;
use mikoshi_domain::search::Searches;
use mikoshi_domain::uploads::{Reached, Uploads};
use native_core::error::Error as ServiceError;
use native_core::events::Reconnect;
use native_core::page::PageRequest;
use native_http::client::Client;
use native_http::file::Claim;
use native_http::gather::gather;
use native_http::upload::{self, Ticket};

use crate::command::{Address, Change};
use crate::disk::Disk;
use crate::kit::known::Known;
use crate::kit::resend::resend;
use crate::kit::streams::Sink;
use crate::request::{
    Answer, Covered, Found, Heard, Names, Outcome, Request, Ruled, Source, Trouble, is_unanswered,
};
use crate::settings::{self, Setting, Settings};
use crate::uploads::UploadId;

const READS_AT_ONCE: NonZeroUsize = NonZeroUsize::new(8).unwrap();

/// How a client treats the service.
#[derive(Debug, Clone)]
pub struct Options {
    /// How long to wait before each time something is sent again when no answer came: a read, or a change that
    /// is safe to send twice. There are as many more sends as pauses.
    pub pauses: Vec<Duration>,
    /// How long a read that an event asks for waits for more events, so that a burst of them is one read.
    pub calm: Duration,
    /// How the stream of events is opened again after a break.
    pub reconnect: Reconnect,
    /// How many pieces of answers and events one [`settle`](crate::app::App::settle) takes at the most, so that
    /// a frame stays short.
    pub at_once: NonZeroUsize,
    /// How files are sent.
    pub upload: upload::Options,
}

const AT_ONCE: NonZeroUsize = NonZeroUsize::new(4096).unwrap();

impl Default for Options {
    /// Twice more, after half a second and after two, a quarter of a second of calm, and 4096 pieces at once.
    fn default() -> Self {
        Self {
            pauses: vec![Duration::from_millis(500), Duration::from_secs(2)],
            calm: Duration::from_millis(250),
            reconnect: Reconnect::default(),
            at_once: AT_ONCE,
            upload: upload::Options::default(),
        }
    }
}

/// Mikoshi, as a client asks it for things: a [`Request`] goes in and its [`Answer`] comes out, both plain
/// data. It needs no state and no UI. It sends again what got no answer, where that is safe.
#[derive(Debug, Clone)]
pub struct Service {
    /// What each write's key comes from.
    client: Client,
    contexts: Contexts,
    items: Items,
    searches: Searches,
    sessions: Sessions,
    rules: Rules,
    events: Events,
    uploads: Uploads,
    disk: Disk,
    noted: Known<UploadId, Reached>,
    reconnect: Reconnect,
    pauses: Arc<[Duration]>,
}

impl Service {
    /// The service that `disk` was opened for, which keeps there what it keeps.
    pub fn new(disk: Disk, options: Options) -> Self {
        let client = disk.client().clone();
        Self {
            client: client.clone(),
            contexts: Contexts::new(client.clone()),
            items: Items::new(client.clone()),
            searches: Searches::new(client.clone()),
            sessions: Sessions::new(client.clone()),
            rules: Rules::new(client.clone()),
            events: Events::new(client.clone()),
            uploads: Uploads::new(client.clone(), options.upload),
            disk,
            noted: Known::default(),
            reconnect: options.reconnect,
            pauses: options.pauses.into(),
        }
    }

    /// Waits until the ticket is on disk, if there is one. The state hears of it and has it written, so what is on
    /// disk has one writer.
    async fn until_noted(&self, id: UploadId, ticket: Ticket) {
        if self.disk.records.is_some() {
            let ticket = Reached::Sending(ticket);
            self.noted.until(&id, |reached| *reached == ticket).await;
        }
    }

    /// Removes what programs that crashed left half written where a person saves.
    pub async fn tidy(&self) {
        if let Some(leftovers) = &self.disk.leftovers {
            leftovers.clear().await;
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
            Request::Cited(items) => {
                let items = self.items.names(&items).await.into_iter();
                let named = items.filter_map(|(id, name)| Some((id, name.ok()?)));
                Answer::Names(Names {
                    items: named.collect(),
                    contexts: Vec::new(),
                })
            }
            Request::Note(id, noted) => {
                let Some(records) = &self.disk.records else {
                    return Answer::Note(Ok(()));
                };
                let written = match &noted {
                    Some(noted) => records.put(id.0, noted).await,
                    None => records.remove(id.0).await,
                };
                // One that can't be written holds nothing up: the person is told, and it is sent all the same.
                self.noted.tell(id, noted.map(|noted| noted.order.reached));
                Answer::Note(written.map_err(Error::from))
            }
            Request::Place(at) => Answer::Place(self.disk.keep_place(&at).await),
            Request::Settings(settings::Request::Write(choices)) => {
                let Some(settings) = &self.disk.settings else {
                    return Answer::Settings(Ok(None));
                };
                let kept = settings.change(Setting::values(&choices)).await;
                let kept = kept.map(|values| Some(Settings::read(&values)));
                Answer::Settings(kept.map_err(Error::from))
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
            Request::Sessions(context, page) => {
                let sessions = self.read(|| self.sessions.page(context, &page)).await;
                Answer::Sessions(sessions)
            }
            Request::Session(context, session) => {
                let read = self.read(|| self.sessions.find(context, session)).await;
                Answer::Session(Box::new(read))
            }
            Request::Subagent(context, session, agent) => {
                let read = || self.sessions.subagent(context, session, agent);
                Answer::Subagent(Box::new(self.read(read).await))
            }
            Request::Pause(time) => {
                native_http::runtime::pause(time).await;
                Answer::Paused
            }
            Request::Rules(context) => Answer::Rules(Box::new(self.ruled(context).await)),
            Request::Change(change, expected) => {
                Answer::Change(self.change(&change, expected.as_ref()).await)
            }
        }
    }

    /// Puts what `source` gives into `sink`, until its end. Dropping this ends the connection, which is what
    /// stops an answer.
    ///
    /// A message and decisions are sent once. With no answer they may have arrived, and sending them again could
    /// start a second turn.
    pub async fn listen(&self, source: Source, mut sink: Sink<Heard>) -> Sink<Heard> {
        let sent = match source {
            Source::Events => {
                // It is refused only by a client whose address can't be extended, which can't read either.
                if let Ok(mut feed) = self.events.feed(self.reconnect) {
                    loop {
                        sink.send(Heard::Events(feed.next().await)).await;
                    }
                }
                sink.send(Heard::Lost).await;
                return sink;
            }
            Source::Message(address, message) => {
                let (context, session) = match address {
                    Address::Session(context, session) => (context, session),
                    Address::New(context) => {
                        match self.sessions.create(context, &self.client.write()).await {
                            Ok(session) => {
                                let id = session.id;
                                sink.send(Heard::Made(session)).await;
                                (context, id)
                            }
                            Err(error) => {
                                let refused = Heard::Refused(Trouble::of_new_session(error));
                                sink.send(refused).await;
                                return sink;
                            }
                        }
                    }
                };
                self.sessions
                    .send(context, session, &message, &self.client.write())
                    .await
            }
            Source::Decisions(context, session, decisions) => {
                let sent = self
                    .sessions
                    .decide(context, session, &decisions, &self.client.write())
                    .await;
                sent.map(Reply::Answer)
            }
            Source::Upload(id, order) => {
                let slot = sink.slot();
                let sent = self.uploads.send(
                    &order,
                    move |now| slot.show(Heard::Upload(now)),
                    |ticket| self.until_noted(id, ticket),
                );
                let sent = sent.await.map_or_else(Heard::Failed, Heard::Placed);
                sink.send(sent).await;
                return sink;
            }
            Source::Cancel(_, order) => {
                let given_up = self.uploads.cancel(&order).await;
                let given_up = given_up.map_or_else(Heard::Failed, Heard::Cancelled);
                sink.send(given_up).await;
                return sink;
            }
            Source::Content(item, asked) => {
                let (slot, cache) = (sink.slot(), self.disk.cache.as_ref());
                let read = |read| slot.show(Heard::Read(read));
                let preview = self.items.preview(&item, cache, asked, read).await;
                let preview = preview.map_or_else(Heard::Failed, Heard::Preview);
                sink.send(preview).await;
                return sink;
            }
            Source::Save(item, to) => {
                let slot = sink.slot();
                let written = |written| slot.show(Heard::Read(written));
                let leftovers = self.disk.leftovers.as_ref();
                let saved = match Claim::of(to).await {
                    Ok(claim) => {
                        let to = claim.path();
                        let saved = self.items.save(&item, to, leftovers, written).await;
                        saved.map(|()| claim.keep())
                    }
                    Err(error) => Err(error.into()),
                };
                let saved = saved.map_or_else(Heard::Failed, Heard::Saved);
                sink.send(saved).await;
                return sink;
            }
            Source::Stages(item) => {
                if let Ok(mut feed) = self.events.of_item(item, self.reconnect) {
                    loop {
                        sink.send(Heard::Stage(feed.next().await)).await;
                    }
                }
                sink.send(Heard::Lost).await;
                return sink;
            }
        };
        match sent {
            Ok(Reply::Answer(mut answer)) => {
                sink.send(Heard::Started).await;
                while let Some(update) = answer.next().await {
                    sink.send(Heard::Update(update)).await;
                }
            }
            Ok(Reply::Queued(queued)) => sink.send(Heard::Queued(queued)).await,
            Err(error) => sink.send(Heard::Refused(Trouble::Failed(error))).await,
        }
        sink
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

    /// The rules with the tools and the way to each context they name, for which each path is read once.
    async fn ruled(&self, context: ContextId) -> Result<Ruled, Error> {
        let rules = self.read(|| self.rules.of(context)).await?;
        let tools = self.read(|| self.rules.tools()).await?;
        let rows = rules.own.iter().chain(&rules.inherited).flatten();
        let named = rows.flat_map(|rule| rule.targets().chain([rule.context]));
        let mut named: Vec<ContextId> = named.collect();
        named.sort_unstable();
        named.dedup();
        let paths = self.paths(named).await;
        Ok(Ruled {
            rules,
            tools,
            paths,
        })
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
        // One write, whose key every attempt below carries.
        let write = self.client.write();
        match change {
            Change::CreateContext(new) => {
                let created = self.send(change, None, |_| async {
                    Ok(self.contexts.create(new, &write).await?)
                });
                created.await.map(Outcome::Created)
            }
            Change::RenameContext(id, name) => {
                let wanted = |before: &Context| (before.parent(), name.clone());
                let rename = || self.contexts.rename(*id, name, &write);
                self.alter(change, *id, expected, wanted, rename).await
            }
            Change::MoveContext(id, to) => {
                let wanted = |before: &Context| {
                    let name = to.name.as_ref().unwrap_or(before.name());
                    (Some(to.parent), name.clone())
                };
                let relocate = || self.contexts.relocate(*id, to, &write);
                self.alter(change, *id, expected, wanted, relocate).await
            }
            Change::DeleteContext {
                context,
                descendants,
            } => {
                let delete =
                    |_| async { Ok(self.contexts.delete(*context, *descendants, &write).await?) };
                self.send(change, Some(()), delete).await?;
                Ok(Outcome::Deleted)
            }
            Change::DeleteItem(item) => {
                let delete = |_| async { Ok(self.items.delete(*item, &write).await?) };
                self.send(change, Some(()), delete).await?;
                Ok(Outcome::ItemDeleted)
            }
            Change::RetryIngest(item) => {
                let retry = |_| async { Ok(self.items.retry(*item, &write).await?) };
                let retried = self.send(change, None, retry).await?;
                Ok(Outcome::Retried(retried.state))
            }
            Change::SaveSession(context, session, is_saved) => {
                let save = |_| async {
                    let saved = self
                        .sessions
                        .set_saved(*context, *session, *is_saved, &write);
                    Ok(saved.await?)
                };
                self.send(change, None, save).await?;
                Ok(Outcome::SessionSaved(*is_saved))
            }
            Change::SaveAnswer {
                context,
                session,
                seq,
                name,
            } => {
                let save = |_| async {
                    let sessions = &self.sessions;
                    let saved =
                        sessions.save_answer(*context, *session, *seq, name.as_deref(), &write);
                    Ok(saved.await?)
                };
                let item = self.send(change, None, save).await?;
                Ok(Outcome::AnswerSaved(Box::new(item)))
            }
            Change::AddRule(context, rule) => {
                let add = |_| async { Ok(self.rules.add(*context, rule, &write).await?) };
                let added = self.send(change, None, add).await?;
                Ok(Outcome::RuleAdded(Box::new(added)))
            }
            Change::RemoveRule(context, rule) => {
                let remove = |_| async { Ok(self.rules.remove(*context, *rule, &write).await?) };
                self.send(change, Some(()), remove).await?;
                Ok(Outcome::RuleRemoved)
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
