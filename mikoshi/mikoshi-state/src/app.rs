//! The one owner of a state, which runs what it waits for and listens to against the service.

use std::num::NonZeroUsize;
use std::sync::Arc;
use std::time::{Duration, Instant};

use native_http::runtime::{Runtime, Task, pause};

use crate::command::{Command, Refusal};
use crate::disk::Disk;
use crate::focus::Focus;
use crate::kit::bell::Bell;
use crate::kit::controls::{Press, route};
use crate::kit::jobs::{Ended, Jobs};
use crate::kit::streams::{Piece, Streams, Taken};
use crate::request::{Answer, Heard, Listen, Pace, Wait};
use crate::service::{Options, Service};
use crate::state::{Event, Start, State};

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

    /// Runs `command`, or says why not.
    pub fn run(&mut self, command: Command) -> Result<(), Refusal> {
        let tries_again = command == Command::Reload;
        let ran = self.state.run(command);
        if tries_again && ran.is_ok() {
            // Before what it asks for is sent, so that this waits as any other where it fails.
            self.service.try_again();
        }
        self.keep();
        ran
    }

    /// Does what a click on the control `focus` names does. `None` when it does nothing there.
    pub fn click(&mut self, focus: &Focus) -> Option<Result<(), Refusal>> {
        let offer = self.state.place(focus).kind.click().cloned()?;
        Some(offer.and_then(|command| self.run(command)))
    }

    /// Does what a click on one of the options of the choice `focus` names does, by the option's place. `None`
    /// when there is no such option.
    pub fn pick(&mut self, focus: &Focus, option: usize) -> Option<Result<(), Refusal>> {
        let offer = self.state.place(focus).kind.pick(option).cloned()?;
        Some(offer.and_then(|command| self.run(command)))
    }

    /// Does what `press` means on the control `focus` names, which has the focus: the UI owns it, and says where
    /// it is with each press. `None` when it means nothing there, and the toolkit may use it. A letter that stands for an arrow is
    /// given as that arrow: the page says where one does ([`Page::steered`](native_interface::Page::steered)).
    pub fn press(&mut self, focus: &Focus, press: &Press) -> Option<Result<(), Refusal>> {
        let place = self.state.place(focus);
        let offer = route(press, &place, &self.state.shortcuts())?;
        Some(offer.and_then(|command| self.run(command)))
    }

    /// What happened since this was last asked, oldest first, each once: the outbox, as [`State::events`].
    pub fn events(&mut self) -> Vec<Event> {
        self.state.events()
    }

    /// Takes in every answer that has come and what the streams have given, and returns at once. A UI calls it
    /// at the start of each frame, and when it is woken while it draws none, such as with its window hidden: an
    /// upload waits here for what is noted of it. When more came than fits a frame, it wakes the UI for another.
    /// What that changed is in [`events`](Self::events).
    pub fn settle(&mut self) {
        // An answer can start more work, which may end before the last of these is taken in, and is for the next
        // frame: it wakes the UI for that.
        let ended: Vec<_> = std::iter::from_fn(|| self.jobs.ended()).collect();
        for ended in ended {
            self.take(ended);
        }
        let is_all = hear(&mut self.state, &mut self.streams, self.at_once);
        self.keep();
        if !is_all {
            (self.wake.0)();
        }
    }

    /// Waits until nothing is under way any more, or for `limit` at most: no read, no change, no answer, and no
    /// upload, and returns what happened meanwhile, from the outbox. It blocks, so it is for tests and command
    /// lines, whose frame loop it is. Listening to the service's events goes on and isn't waited for.
    pub fn finish(&mut self, limit: Duration) -> Vec<Event> {
        self.wait_until(limit, |state| {
            let listens = state.listens();
            let is_still = listens.iter().all(|it| it.source.is_endless());
            is_still && state.waits_for().is_empty()
        })
    }

    /// Waits until `is_so`, or for `limit` at most, and returns what happened meanwhile, from the outbox. It
    /// blocks, so it is for tests and command lines.
    pub fn wait_until(&mut self, limit: Duration, is_so: impl Fn(&State) -> bool) -> Vec<Event> {
        let deadline = Instant::now() + limit;
        let mut events = Vec::new();
        loop {
            self.settle();
            events.extend(self.events());
            if is_so(&self.state) || !self.bell.wait(deadline) {
                return events;
            }
        }
    }

    fn take(&mut self, ended: Ended<Wait, Answer>) {
        let Ended {
            request,
            answer,
            tag,
        } = ended;
        let answer = answer.unwrap_or_else(|| request.request.died());
        self.state.answer(&request, answer);
        // Only now that the state has applied it may the same request be started again.
        self.jobs.acknowledge(tag);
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
