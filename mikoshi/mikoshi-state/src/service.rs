//! What a client asks Mikoshi for, and how often.

use std::num::{NonZeroU16, NonZeroUsize};
use std::sync::Arc;
use std::time::Duration;

use mikoshi_domain::chat::{Reply, Sessions};
use mikoshi_domain::content::copy::{Desk, Handed};
use mikoshi_domain::content::pdf::Pdfs;
use mikoshi_domain::content::recording::Recordings;
use mikoshi_domain::contexts::{Context, Contexts, Name, Path};
use mikoshi_domain::entry::Entry;
use mikoshi_domain::error::Error;
use mikoshi_domain::events::Events;
use mikoshi_domain::id::{ContextId, ItemId};
use mikoshi_domain::items::{Item, Items};
use mikoshi_domain::rules::Rules;
use mikoshi_domain::search::Searches;
use mikoshi_domain::time::Timestamp;
use mikoshi_domain::uploads::{Reached, Uploads};
use native_core::error::Error as ServiceError;
use native_core::events::Reconnect;
use native_core::page::{Page, PageRequest};
use native_http::client::Client;
use native_http::file::Claim;
use native_http::gather::gather;
use native_http::upload::{self, Ticket};
use native_open::opener::{self, Opener};

use crate::command::{Address, Change};
use crate::disk::Disk;
use crate::kit::known::Known;
use crate::kit::resend::resend;
use crate::kit::streams::Sink;
use crate::removal::{are_named_the_same, is_as_shown, is_in_the_same, is_untouched};
use crate::request::{
    Answer, Covered, Expected, Found, Heard, Names, Outcome, Request, Source, Trouble,
    is_unanswered,
};
use crate::rules::Ruled;
use crate::settings::{self, Setting, Settings};
use crate::uploads::UploadId;

const READS_AT_ONCE: NonZeroUsize = NonZeroUsize::new(8).unwrap();

/// How long the names of items are read for, all of an answer's together, which can be of two hundred. What they are for
/// waits for them, and shows an item by its id where its name isn't there by then.
const NAMES_LIMIT: Duration = Duration::from_secs(10);

/// How a client treats the service.
#[derive(Debug, Clone)]
pub struct Options {
    /// How long to wait before each time a read is sent again when no answer came, or until the service answers another
    /// request, though never for less than the first of these. There are as many more sends as pauses. A change is sent once.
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
    /// What draws PDFs. Without it none shows, though each can be saved.
    pub pdfs: Option<Pdfs>,
    /// What opens copies of files in the person's own programs. Without it none is opened, as in a test that isn't to reach
    /// the desktop of whoever runs it.
    pub opener: Option<Opener>,
    /// What plays recordings. Without it none plays, though each can be saved.
    pub recordings: Option<Recordings>,
}

/// What a client says that has no folder for copies, or nothing to open them.
const NO_DESK: &str = "Copies can't be opened here.";

const AT_ONCE: NonZeroUsize = NonZeroUsize::new(4096).unwrap();

impl Default for Options {
    /// Twice more, after half a second and after two, a quarter of a second of calm, 4096 pieces at once, no PDFs, no
    /// recordings and no copies.
    fn default() -> Self {
        Self {
            pauses: vec![Duration::from_millis(500), Duration::from_secs(2)],
            calm: Duration::from_millis(250),
            reconnect: Reconnect::default(),
            at_once: AT_ONCE,
            upload: upload::Options::default(),
            pdfs: None,
            opener: None,
            recordings: None,
        }
    }
}

/// Mikoshi, as a client asks it for things: a [`Request`] goes in and its [`Answer`] comes out, both plain
/// data. It needs no state and no UI. It sends a read again that got no answer, and no change.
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
    desk: Option<Desk>,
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
            items: Items::new(client.clone())
                .drawing(options.pdfs)
                .playing(options.recordings),
            searches: Searches::new(client.clone()),
            sessions: Sessions::new(client.clone()),
            rules: Rules::new(client.clone()),
            events: Events::new(client.clone()),
            uploads: Uploads::new(client.clone(), options.upload),
            desk: (options.opener.zip(disk.copies.clone()))
                .map(|(opener, copies)| Desk { copies, opener }),
            disk,
            noted: Known::default(),
            reconnect: options.reconnect,
            pauses: options.pauses.into(),
        }
    }

    /// Has every read that waits to be tried again try now, since a person asked for that. A change waits for none of this.
    pub fn try_again(&self) {
        self.client.try_again();
    }

    /// Waits until the ticket is on disk, if there is one. The state hears of it and has it written, so what is on
    /// disk has one writer.
    async fn until_noted(&self, id: UploadId, ticket: Ticket) {
        if self.disk.records.is_some() {
            let is_noted = |reached: &Reached| reached.ticket() == Some(&ticket);
            self.noted.until(&id, is_noted).await;
        }
    }

    /// Removes what programs that crashed left half written where a person saves, and the copies whose time is over.
    pub async fn tidy(&self) {
        if let Some(copies) = &self.disk.copies {
            copies.clear().await;
        }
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
            Request::Names(_, contexts, items) => Answer::Names(self.names(contexts, items).await),
            Request::Cited(items) => Answer::Names(self.names(Vec::new(), items).await),
            Request::ContentName(content) => {
                let first = PageRequest {
                    size: Some(NonZeroU16::MIN),
                    ..PageRequest::default()
                };
                let found = self.read(|| self.items.of_content(content, &first)).await;
                let name =
                    |it: Page<Entry<Item, ItemId>>| Some(it.items.into_iter().next()?.ok()?.name);
                Answer::ContentName(found.map(name))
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
                        // The matches show without the names that aren't read by then, each by its item's id.
                        let names = self.items.names(&answer.items(), NAMES_LIMIT).await;
                        Ok(Found {
                            matches: answer.matches(&search.query, &names),
                            query: search.query,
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
            Request::Conversations(sought, page) => {
                Answer::Conversations(self.read(|| self.sessions.all(&sought, &page)).await)
            }
            Request::Said(sought, page) => {
                Answer::Said(self.read(|| self.sessions.said(&sought, &page)).await)
            }
            Request::Session(context, session) => {
                let read = self.read(|| self.sessions.find(context, session)).await;
                Answer::Session(Box::new(read))
            }
            Request::Subagent(context, session, agent) => {
                let read = || self.sessions.subagent(context, session, agent);
                Answer::Subagent(Box::new(self.read(read).await))
            }
            Request::SavedAs(context, session, seq) => {
                let saved = self.read(|| self.sessions.saved_as(context, session, seq));
                let named = |it: Vec<Item>| it.into_iter().map(|it| (it.id, it.name)).collect();
                Answer::SavedAs(saved.await.map(named))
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
                sink.send(Heard::Began(Timestamp::now())).await;
                let slot = sink.slot();
                let sent = self.uploads.send(
                    &order,
                    move |now| slot.show(Heard::Upload(now)),
                    |ticket| self.until_noted(id, ticket),
                );
                let sent = sent.await.map_or_else(Heard::Failed, Heard::Sent);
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
            Source::Page(page) => {
                let came = self.items.draw(&page).await;
                sink.send(Heard::Page(came)).await;
                return sink;
            }
            Source::Recording(ear) => {
                sink.send(Heard::Recording(ear.told().await)).await;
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
            Source::Copy(item) => {
                let slot = sink.slot();
                let told = |step| slot.show(Heard::Copy(step));
                let cache = self.disk.cache.as_ref();
                let handed = match &self.desk {
                    Some(desk) => self.items.open_copy(&item, desk, cache, told).await,
                    None => Ok(Handed {
                        answer: opener::Answer::Unable(NO_DESK.to_owned()),
                        changed: Vec::new(),
                    }),
                };
                let handed = handed.map_or_else(Heard::Failed, Heard::Handed);
                sink.send(handed).await;
                return sink;
            }
            Source::Signals => {
                if let Ok(mut feed) = self.events.signals(self.reconnect) {
                    loop {
                        let heard = feed.next().await;
                        sink.send(Heard::Signal(heard, Timestamp::now())).await;
                    }
                }
                sink.send(Heard::Lost).await;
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
        read: impl FnMut() -> F,
    ) -> Result<T, Error> {
        let first = self.pauses.first().copied().unwrap_or_default();
        let rest = |pause: Duration| {
            // Only what got no answer is sent again, which names no wait of the service's.
            let rest = self
                .client
                .rest(&ServiceError::Timeout, pause, pause.min(first));
            async move { self.client.is_over(&mut { rest }).await }
        };
        resend(&self.pauses, is_unanswered, rest, read).await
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

    /// The way down to each of these that can be read.
    async fn paths(&self, contexts: Vec<ContextId>) -> Vec<(ContextId, Path)> {
        self.names(contexts, Vec::new()).await.contexts
    }

    /// What each of these is called that can be read, and which of them are gone.
    async fn names(&self, contexts: Vec<ContextId>, items: Vec<ItemId>) -> Names {
        let mut names = Names::default();
        for (id, name) in self.items.names(&items, NAMES_LIMIT).await {
            match name {
                Ok(name) => names.items.push((id, name)),
                Err(error) if error.is_gone() => names.gone.items.push(id),
                Err(_) => {}
            }
        }
        let read = |id| async move { (id, self.read(|| self.path(id)).await) };
        let paths = gather(READS_AT_ONCE, contexts.into_iter().map(read).collect()).await;
        for (id, path) in paths {
            match path {
                Ok(path) => names.contexts.push((id, path)),
                Err(error) if error.is_gone() => names.gone.contexts.push(id),
                Err(_) => {}
            }
        }
        names
    }

    /// The way down to each context that was shown by its names, or why one can't be read.
    async fn named_paths(&self, shown: &[(ContextId, Vec<String>)]) -> Result<Names, Error> {
        let read = |id| async move { self.path(id).await.map(|path| (id, path)) };
        let reads = shown.iter().map(|(id, _)| read(*id)).collect();
        let paths = gather(READS_AT_ONCE, reads).await.into_iter();
        Ok(Names {
            contexts: paths.collect::<Result<_, _>>()?,
            ..Names::default()
        })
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

    /// Makes a change, sent once, whatever it is. After no answer it may have been done, which [`Trouble::may_be_done`]
    /// says, and whether to send it again is a person's to decide. That holds for a change too that comes to the same when
    /// it is made twice: another client's can come in between. A second rename or move would undo what that did, and a
    /// second delete would take what that put there.
    ///
    /// A rename and a move read the context just before. With `expected`, nothing is sent unless what the change is about
    /// is still as that says: [`Trouble::Changed`], [`Trouble::PlacedAnew`] or [`Trouble::ChatChanged`] says how it is. The
    /// service takes no precondition but the count of a context's delete, so this closes the gap but for the moment between
    /// the read and the write after it.
    pub async fn change(
        &self,
        change: &Change,
        expected: Option<&Expected>,
    ) -> Result<Outcome, Trouble> {
        let write = self.client.write();
        match change {
            Change::CreateContext(new) => {
                let created = self.contexts.create(new, &write).await?;
                Ok(Outcome::Created(created))
            }
            Change::RenameContext(id, name) => {
                let wanted = |before: &Context| (before.parent(), name.clone());
                let rename = || self.contexts.rename(*id, name, &write);
                self.alter(*id, expected, wanted, rename).await
            }
            Change::MoveContext(id, to) => {
                let wanted = |before: &Context| {
                    let name = to.name.as_ref().unwrap_or(before.name());
                    (Some(to.parent), name.clone())
                };
                let relocate = || self.contexts.relocate(*id, to, &write);
                self.alter(*id, expected, wanted, relocate).await
            }
            Change::DeleteContext {
                context,
                descendants,
            } => {
                if let Some(Expected::Shown { parent, name }) = expected {
                    let now = self.read(|| self.contexts.find(*context)).await;
                    let now = now.map_err(Trouble::NotSent)?;
                    if !is_as_shown(&now, *parent, name) {
                        return Err(Trouble::Changed { now });
                    }
                }
                self.contexts.delete(*context, *descendants, &write).await?;
                Ok(Outcome::Deleted)
            }
            Change::DeleteItem(item) => {
                if let Some(Expected::Placed { places, names }) = expected {
                    let now = self.read(|| self.items.find(*item)).await;
                    let now = now.map_err(Trouble::NotSent)?.item;
                    let is_the_same = is_in_the_same(&now, places);
                    let now = now.placements;
                    let read = if is_the_same {
                        match self.named_paths(names).await {
                            // The item was there just now, so a context that holds it is what is gone.
                            Err(error) if error.is_gone() => None,
                            read => Some(read.map_err(Trouble::NotSent)?),
                        }
                    } else {
                        None
                    };
                    let is_as_shown = read
                        .as_ref()
                        .is_some_and(|it| are_named_the_same(names, it));
                    let read = read.unwrap_or_default();
                    if !is_as_shown {
                        return Err(Trouble::PlacedAnew { now, names: read });
                    }
                }
                self.items.delete(*item, &write).await?;
                Ok(Outcome::ItemDeleted)
            }
            Change::DeleteSession(context, session) => {
                if let Some(Expected::Chat {
                    name,
                    active,
                    waits,
                }) = expected
                {
                    let now = self.read(|| self.sessions.find(*context, *session)).await;
                    let now = now.map_err(Trouble::NotSent)?;
                    let is_waiting = now.waits();
                    let shown = (name.as_deref(), *active, *waits);
                    if !is_untouched(&now.session, is_waiting, shown) {
                        let now = Box::new(now.session);
                        return Err(Trouble::ChatChanged {
                            now,
                            waits: is_waiting,
                            is_untold: is_waiting && !*waits,
                        });
                    }
                }
                self.sessions.delete(*context, *session, &write).await?;
                Ok(Outcome::SessionDeleted)
            }
            Change::RetryIngest(item) => {
                let retried = self.items.retry(*item, &write).await?;
                Ok(Outcome::Retried(retried.state))
            }
            Change::RenameSession(context, session, name) => {
                let sessions = &self.sessions;
                let renamed = sessions.rename(*context, *session, name, &write).await?;
                Ok(Outcome::SessionRenamed(Box::new(renamed)))
            }
            Change::SaveAnswer {
                context,
                session,
                seq,
                name,
            } => {
                let sessions = &self.sessions;
                let item = sessions
                    .save_answer(*context, *session, *seq, name.as_deref(), &write)
                    .await?;
                Ok(Outcome::AnswerSaved(Box::new(item)))
            }
            Change::AddRule(context, rule) => {
                let added = self.rules.add(*context, rule, &write).await?;
                Ok(Outcome::RuleAdded(Box::new(added)))
            }
            Change::RemoveRule(context, rule) => {
                self.rules.remove(*context, *rule, &write).await?;
                Ok(Outcome::RuleRemoved)
            }
        }
    }

    async fn alter<F: Future<Output = Result<Context, Error>>>(
        &self,
        id: ContextId,
        expected: Option<&Expected>,
        wanted: impl Fn(&Context) -> (Option<ContextId>, Name),
        write: impl FnOnce() -> F,
    ) -> Result<Outcome, Trouble> {
        let place = |context: &Context| (context.parent(), context.name().clone());
        let before = self.read(|| self.contexts.find(id)).await;
        let before = before.map_err(Trouble::NotSent)?;
        if let Some(Expected::Left(expected)) = expected
            && place(expected) != place(&before)
        {
            if place(&before) != wanted(&before) {
                return Err(Trouble::Changed { now: before });
            }
            return Ok(Outcome::Altered {
                before: expected.clone(),
                after: before,
            });
        }
        let after = write().await?;
        Ok(Outcome::Altered { before, after })
    }
}
