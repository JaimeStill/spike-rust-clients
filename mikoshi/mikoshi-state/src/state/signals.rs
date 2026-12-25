//! The signal-flow view in the state: its read while it shows, and the job a person chooses.

use mikoshi_domain::digest::Sha256;
use mikoshi_domain::error::Error;
use mikoshi_domain::signals::JobId;
use mikoshi_domain::time::Timestamp;

use super::State;
use crate::command::Refusal;
use crate::request::{Heard, Listen, Request, Source};
use crate::signals::{Shown, SignalsView};
use crate::uploads::Upload;
use crate::view::View;

impl State {
    /// The signal-flow view, while it shows.
    pub fn signals(&self) -> Option<&SignalsView> {
        match &self.view {
            View::Signals(view) => Some(view),
            _ => None,
        }
    }

    /// What the signal-flow view shows at `now`, while it shows, with this client's own uploads.
    pub fn signals_at(&self, now: Timestamp) -> Option<Shown<'_>> {
        let own = self.uploads.all().iter().filter_map(Upload::became);
        Some(Shown::at(self.signals()?, now, &self.zone, own))
    }

    fn signals_mut(&mut self) -> Option<&mut SignalsView> {
        match &mut self.view {
            View::Signals(view) => Some(view),
            _ => None,
        }
    }

    /// Has the read begin, once, where the view has just come to show.
    pub(super) fn begin_signals(&mut self) {
        if self.signals().is_some_and(|view| view.turn == 0) {
            let turn = self.next_turn();
            if let Some(view) = self.signals_mut() {
                view.turn = turn;
            }
        }
    }

    pub(super) fn reload_signals(&mut self) {
        let turn = self.next_turn();
        if let Some(view) = self.signals_mut() {
            view.reload(turn);
        }
    }

    pub(super) fn check_begin_events(&self) -> Result<(), Refusal> {
        self.signals().map(|_| ()).ok_or(Refusal::NotThere)
    }

    pub(super) fn check_show_job(&self, job: &JobId) -> Result<(), Refusal> {
        let job = self.signals().and_then(|view| view.flow().job(job));
        job.map(|_| ()).ok_or(Refusal::NotThere)
    }

    pub(super) fn show_job(&mut self, job: &JobId) {
        if let Some(view) = self.signals_mut() {
            view.flow_mut().choose(job);
        }
    }

    pub(super) fn signals_listen(&self) -> Option<Listen> {
        let view = self.signals().filter(|view| view.is_reading())?;
        self.is_live.then_some(Listen {
            turn: view.turn,
            source: Source::Signals,
        })
    }

    pub(super) fn hear_signal(&mut self, heard: Heard) {
        if let Some(view) = self.signals_mut() {
            match heard {
                Heard::Signal(heard, at) => view.hear(heard, at),
                Heard::Lost => view.break_down(),
                _ => {}
            }
        }
    }

    pub(super) fn names_of_contents(&self) -> impl Iterator<Item = Request> {
        let wanted = self.signals().into_iter().flat_map(SignalsView::wanted);
        wanted.map(Request::ContentName)
    }

    /// Takes the name that was found. A read that failed isn't sent again for each event that follows: it counts as none
    /// until the connection comes back or a person reloads.
    pub(super) fn take_content_name(
        &mut self,
        content: Sha256,
        found: Result<Option<String>, Error>,
    ) {
        if let Some(view) = self.signals_mut() {
            view.flow_mut().name_content(content, found.unwrap_or(None));
        }
    }
}
