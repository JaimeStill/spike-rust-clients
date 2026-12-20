//! The one owner of a state, which runs what it waits for against the service.

use std::sync::Arc;
use std::time::{Duration, Instant};

use native_sdk::client::Client;
use native_sdk::runtime::Runtime;

use crate::command::{Command, Refusal};
use crate::focus::Focus;
use crate::kit::jobs::{Ended, Jobs};
use crate::kit::router::{Press, route};
use crate::request::{Answer, Report, Wait};
use crate::service::{Options, Service};
use crate::state::{Start, State};

/// A state, and the work that keeps it fed. It belongs to one thread, the UI's, and nothing here blocks that
/// but [`finish`](Self::finish). Dropping it cancels its work.
#[derive(Debug)]
pub struct App {
    state: State,
    jobs: Jobs<Wait, Answer>,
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
            service: Service::new(client, options),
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

    /// Does what a click on one of the options of the choice `focus` names does, by the option's place. `None`
    /// when there is no such option.
    pub fn pick(&mut self, focus: &Focus, option: usize) -> Option<Result<(), Refusal>> {
        let offer = self.state.place(focus).role.pick(option).cloned()?;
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

    fn take(&mut self, ended: Ended<Wait, Answer>) -> Option<Report> {
        let Ended { request, answer } = ended;
        let answer = answer.unwrap_or_else(|| request.request.died());
        let report = self.state.answer(&request, answer);
        self.keep();
        report
    }

    fn keep(&mut self) {
        let service = &self.service;
        self.jobs.keep(self.state.waits_for(), |wait| {
            let (service, request) = (service.clone(), wait.request.clone());
            async move { service.answer(request).await }
        });
    }
}
