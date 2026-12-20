//! The one owner of a state, which runs what it waits for against the service.

use std::num::NonZeroUsize;
use std::sync::Arc;
use std::time::{Duration, Instant};

use mikoshi_domain::contexts::{Contexts, Path};
use mikoshi_domain::error::Error;
use mikoshi_domain::id::ContextId;
use mikoshi_domain::items::Items;
use mikoshi_domain::search::Searches;
use native_sdk::client::Client;
use native_sdk::error::Error as ServiceError;
use native_sdk::gather::gather;
use native_sdk::page::PageRequest;
use native_sdk::runtime::Runtime;

use crate::command::{Change, Command, Refusal};
use crate::focus::Focus;
use crate::kit::jobs::{Ended, Jobs};
use crate::kit::resend::resend;
use crate::kit::router::{Press, route};
use crate::request::{Answer, Covered, Found, Names, Outcome, Report, Request, is_unanswered};
use crate::state::{Start, State};

const READS_AT_ONCE: NonZeroUsize = NonZeroUsize::new(8).unwrap();

/// How an app treats the service.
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

/// A state, and the work that keeps it fed. It belongs to one thread, the UI's, and nothing here blocks that
/// but [`finish`](Self::finish). Dropping it cancels its work.
#[derive(Debug)]
pub struct App {
    state: State,
    jobs: Jobs<Request, Answer>,
    service: Service,
}

impl App {
    /// Opens the client, and starts its first reads on `runtime`, which the composition root makes. `wake` is
    /// called on another thread when an answer is there for [`settle`](Self::settle) to take. It must not block or panic.
    pub fn new(
        client: &Client,
        runtime: Arc<Runtime>,
        start: Start,
        options: Options,
        wake: impl Fn() + Send + Sync + 'static,
    ) -> Self {
        let mut app = Self {
            state: State::new(start),
            jobs: Jobs::new(runtime, wake),
            service: Service {
                contexts: Contexts::new(client.clone()),
                items: Items::new(client.clone()),
                searches: Searches::new(client.clone()),
                pauses: options.pauses.into(),
            },
        };
        app.keep();
        app
    }

    /// Everything the client shows.
    pub fn state(&self) -> &State {
        &self.state
    }

    /// Runs `command`, or says why not.
    pub fn run(&mut self, command: Command) -> Result<(), Refusal> {
        let ran = self.state.run(command);
        self.keep();
        ran
    }

    /// Does what a click on the control `focus` names does. `None` when it does nothing there.
    pub fn click(&mut self, focus: &Focus) -> Option<Result<(), Refusal>> {
        let offer = self.state.place(focus).role.click().cloned()?;
        Some(offer.and_then(|command| self.run(command)))
    }

    /// Does what `press` means where the focus is. `None` when it means nothing there, and the toolkit may use
    /// it.
    pub fn press(&mut self, press: &Press) -> Option<Result<(), Refusal>> {
        let place = self.state.place(self.state.focus());
        let offer = route(press, &place, &self.state.shortcuts())?;
        Some(offer.and_then(|command| self.run(command)))
    }

    /// Says where the focus is, which a UI does each frame before it hands on the keys.
    pub fn focus_is(&mut self, focus: Focus) {
        self.state.focus_is(focus);
    }

    /// Where the UI has to move the focus, if it has to.
    pub fn take_focus(&mut self) -> Option<Focus> {
        self.state.take_focus()
    }

    /// Says whether the window has room for the side pane beside the view.
    pub fn set_wide(&mut self, is_wide: bool) {
        self.state.set_wide(is_wide);
    }

    /// Takes in every answer that has come, and returns at once. A UI calls it at the start of each frame.
    pub fn settle(&mut self) -> Vec<Report> {
        let mut reports = Vec::new();
        while let Some(ended) = self.jobs.ended() {
            reports.extend(self.take(ended));
        }
        reports
    }

    /// Waits until nothing is under way any more, or for `limit` at most. It blocks, so it is for tests and
    /// command lines.
    pub fn finish(&mut self, limit: Duration) -> Vec<Report> {
        let deadline = Instant::now() + limit;
        let mut reports = Vec::new();
        while let Some(ended) = self.jobs.wait(deadline) {
            reports.extend(self.take(ended));
        }
        reports
    }

    fn take(&mut self, ended: Ended<Request, Answer>) -> Option<Report> {
        let died = || {
            let error = ServiceError::Request("the work ended before its answer".to_owned());
            ended.request.failed(error.into())
        };
        let report = self.state.answer(ended.answer.unwrap_or_else(died));
        self.keep();
        report
    }

    fn keep(&mut self) {
        let service = &self.service;
        self.jobs.keep(self.state.waits_for(), |request| {
            let (service, request) = (service.clone(), request.clone());
            async move { service.answer(request).await }
        });
    }
}

#[derive(Debug, Clone)]
struct Service {
    contexts: Contexts,
    items: Items,
    searches: Searches,
    pauses: Arc<[Duration]>,
}

impl Service {
    async fn answer(&self, request: Request) -> Answer {
        match request {
            Request::Path(context) => {
                let path = self.read(|| self.path(context)).await;
                Answer::Path(context, path)
            }
            Request::Children(tree, parent, page) => {
                let children = self.read(|| self.contexts.children(parent, &page)).await;
                Answer::Children(tree, parent, page, children)
            }
            Request::Covered(context, page) => {
                let covered = self.covered(context, &page).await;
                Answer::Covered(context, page, covered)
            }
            Request::Item(item) => {
                let detail = self.read(|| self.items.find(item)).await;
                Answer::Item(item, Box::new(detail))
            }
            Request::Names(item, contexts, items) => {
                let items = self.items.names(&items).await.into_iter();
                let named = items.filter_map(|(id, name)| Some((id, name.ok()?)));
                let names = Names {
                    items: named.collect(),
                    contexts: self.paths(contexts).await,
                };
                Answer::Names(item, names)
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
                Answer::Search(search, found)
            }
            Request::Change(change) => {
                let outcome = self.change(&change).await;
                Answer::Change(change, outcome)
            }
        }
    }

    async fn read<T, F: Future<Output = Result<T, Error>>>(
        &self,
        read: impl FnMut() -> F,
    ) -> Result<T, Error> {
        resend(&self.pauses, is_unanswered, |_| None, read).await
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

    async fn change(&self, change: &Change) -> Result<Outcome, Error> {
        match change {
            Change::CreateContext(new) => {
                let created = self.send(change, None, || self.contexts.create(new)).await;
                created.map(Outcome::Created)
            }
            Change::RenameContext(id, name) => {
                let before = self.read(|| self.contexts.find(*id)).await?;
                let rename = || self.contexts.rename(*id, name);
                let after = self.send(change, None, rename).await?;
                Ok(Outcome::Altered { before, after })
            }
            Change::MoveContext(id, to) => {
                let before = self.read(|| self.contexts.find(*id)).await?;
                let relocate = || self.contexts.relocate(*id, to);
                let after = self.send(change, None, relocate).await?;
                Ok(Outcome::Altered { before, after })
            }
            Change::DeleteContext {
                context,
                descendants,
            } => {
                let delete = || self.contexts.delete(*context, *descendants);
                self.send(change, Some(()), delete).await?;
                Ok(Outcome::Deleted)
            }
            Change::DeleteItem(item) => {
                self.send(change, Some(()), || self.items.delete(*item))
                    .await?;
                Ok(Outcome::ItemDeleted)
            }
            Change::RetryIngest(item) => {
                let retried = self.send(change, None, || self.items.retry(*item)).await?;
                Ok(Outcome::Retried(retried.state))
            }
        }
    }

    /// Sends a change, and again after no answer when its operation says that is safe. `done` is the answer to
    /// give when sending it again shows that the first did it.
    async fn send<T: Clone, F: Future<Output = Result<T, Error>>>(
        &self,
        change: &Change,
        done: Option<T>,
        send: impl FnMut() -> F,
    ) -> Result<T, Error> {
        let operation = change.operation();
        let pauses: &[Duration] = if operation.is_repeatable() {
            &self.pauses
        } else {
            &[]
        };
        let was_done = |again: &Error| done.clone().filter(|_| operation.was_done(again));
        resend(pauses, is_unanswered, was_done, send).await
    }
}
