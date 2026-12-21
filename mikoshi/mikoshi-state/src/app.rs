//! The one owner of a state, which runs what it waits for and listens to against the service.

use std::num::NonZeroUsize;
use std::sync::Arc;
use std::time::{Duration, Instant};

use native_sdk::runtime::{Runtime, Task, pause};

use crate::command::{Command, Pick, Refusal};
use crate::disk::Disk;
use crate::focus::Focus;
use crate::kit::bell::Bell;
use crate::kit::jobs::{Ended, Jobs};
use crate::kit::router::{Press, route};
use crate::kit::streams::{Piece, Streams, Taken};
use crate::request::{Answer, Heard, Listen, Pace, Report, Wait};
use crate::service::{Options, Service};
use crate::state::{Start, State};

/// How much of one stream waits for a UI that is slow to take it.
const ROOM: NonZeroUsize = NonZeroUsize::new(256).unwrap();

/// Gives `state` what `streams` have for it, `at_once` pieces at the most, and says whether that was all. One that
/// ended while the state still listens has lost the rest, which the state hears here. Its stream is held until the
/// state has heard that, so no order of this and [`Streams::keep`] starts it again and sends its message twice.
pub fn hear(
    state: &mut State,
    streams: &mut Streams<Listen, Heard>,
    at_once: NonZeroUsize,
) -> bool {
    for _ in 0..at_once.get() {
        let is_ready = |listen: &Listen, piece: &Piece<Heard>| match piece {
            Piece::Item(heard) => state.is_ready(listen, heard),
            Piece::End(_) => true,
        };
        let Some((listen, piece)) = streams.next(is_ready) else {
            return true;
        };
        match piece {
            Taken::Item(heard) => state.hear(&listen, heard),
            // It changes nothing after a proper end, since nothing listens any more.
            Taken::End(_, tag) => {
                state.hear(&listen, Heard::Lost);
                // Only now that the state has heard it may the same stream be started again.
                streams.acknowledge(tag);
            }
        }
    }
    false
}

/// A state, and the work that keeps it fed. It belongs to one thread, the UI's, and nothing here blocks that
/// but [`finish`](Self::finish). Dropping it cancels its work.
#[derive(Debug)]
pub struct App {
    state: State,
    jobs: Jobs<Wait, Answer>,
    streams: Streams<Listen, Heard>,
    service: Service,
    calm: Duration,
    at_once: NonZeroUsize,
    bell: Bell,
    wake: Wake,
    _tidying: Task,
}

#[derive(Clone)]
struct Wake(Arc<dyn Fn() + Send + Sync>);

impl std::fmt::Debug for Wake {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Wake")
    }
}

impl App {
    /// Opens the client of the service `disk` was opened for, and starts its first reads on `runtime`, which the
    /// composition root makes. `wake` is
    /// called on another thread, or on this one within [`settle`](Self::settle), when something is there for
    /// `settle` to take. It must not block or panic. Each wake must be answered by `settle`, whether the window
    /// is drawn or not: an upload waits there until it is noted on disk.
    pub fn new(
        disk: Disk,
        runtime: Arc<Runtime>,
        start: Start,
        options: Options,
        wake: impl Fn() + Send + Sync + 'static,
    ) -> Self {
        let bell = Bell::default();
        let rung = bell.clone();
        let wake = Wake(Arc::new(move || {
            rung.ring();
            wake();
        }));
        let (for_jobs, for_streams) = (wake.clone(), wake.clone());
        let (calm, at_once) = (options.calm, options.at_once);
        let service = Service::new(disk, options);
        let tidies = service.clone();
        let mut app = Self {
            _tidying: runtime.spawn(async move { tidies.tidy().await }),
            state: State::new(start),
            jobs: Jobs::new(Arc::clone(&runtime), move || (for_jobs.0)()),
            streams: Streams::new(runtime, ROOM, move || (for_streams.0)()),
            calm,
            at_once,
            service,
            bell,
            wake,
        };
        app.keep();
        app
    }

    /// Everything the client shows.
    pub fn state(&self) -> &State {
        &self.state
    }

    /// Takes the sets a person can choose from, as [`State::offer_sets`] does, and keeps what
    /// that chooses anew.
    pub fn offer_sets(&mut self, offered: crate::settings::Offered) {
        self.state.offer_sets(offered);
        self.keep();
    }

    /// Says what is wrong with the sets the screen is drawn from, as [`State::tell_of_look`] does.
    pub fn tell_of_look(&mut self, told: Option<String>) {
        self.state.tell_of_look(told);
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

    /// What to announce besides the reports.
    pub fn take_news(&mut self) -> Vec<String> {
        self.state.take_news()
    }

    /// What the shell is to ask the person for with the system's own dialog, if anything.
    pub fn take_pick(&mut self) -> Option<Pick> {
        self.state.take_pick()
    }

    /// Says whether the window has room for the side pane beside the view.
    pub fn set_wide(&mut self, is_wide: bool) {
        self.state.set_wide(is_wide);
    }

    /// Takes in every answer that has come and what the streams have given, and returns at once. A UI calls it
    /// at the start of each frame, and when it is woken while it draws none, such as with its window hidden: an
    /// upload waits here for what is noted of it. When more came than fits a frame, it wakes the UI for another.
    pub fn settle(&mut self) -> Vec<Report> {
        let mut reports = Vec::new();
        // An answer can start more work, which may end before the last of these is taken in, and is for the next
        // frame: it wakes the UI for that.
        let ended: Vec<_> = std::iter::from_fn(|| self.jobs.ended()).collect();
        for ended in ended {
            reports.extend(self.take(ended));
        }
        let is_all = hear(&mut self.state, &mut self.streams, self.at_once);
        self.keep();
        if !is_all {
            (self.wake.0)();
        }
        reports
    }

    /// Waits until nothing is under way any more, or for `limit` at most: no read, no change, no answer, and no
    /// upload. It blocks, so it is for tests and command lines. Listening to events goes on and isn't waited
    /// for.
    pub fn finish(&mut self, limit: Duration) -> Vec<Report> {
        self.wait_until(limit, |state| {
            let listens = state.listens();
            let is_still = listens.iter().all(|it| it.source.is_endless());
            is_still && state.waits_for().is_empty()
        })
    }

    /// Waits until `is_so`, or for `limit` at most. It blocks, so it is for tests and command lines.
    pub fn wait_until(&mut self, limit: Duration, is_so: impl Fn(&State) -> bool) -> Vec<Report> {
        let deadline = Instant::now() + limit;
        let mut reports = Vec::new();
        loop {
            reports.extend(self.settle());
            if is_so(&self.state) || !self.bell.wait(deadline) {
                return reports;
            }
        }
    }

    fn take(&mut self, ended: Ended<Wait, Answer>) -> Option<Report> {
        let Ended {
            request,
            answer,
            tag,
        } = ended;
        let answer = answer.unwrap_or_else(|| request.request.died());
        let report = self.state.answer(&request, answer);
        // Only now that the state has applied it may the same request be started again.
        self.jobs.acknowledge(tag);
        report
    }

    fn keep(&mut self) {
        let service = &self.service;
        self.jobs.keep(self.state.waits_for(), |wait| {
            let (service, request) = (service.clone(), wait.request.clone());
            let rest = (wait.pace == Pace::Calm).then_some(self.calm);
            async move {
                if let Some(rest) = rest {
                    pause(rest).await;
                }
                service.answer(request).await
            }
        });
        self.streams.keep(self.state.listens(), |listen, sink| {
            let (service, source) = (service.clone(), listen.source.clone());
            async move { service.listen(source, sink).await }
        });
    }
}
