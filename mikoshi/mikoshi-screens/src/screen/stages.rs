//! How the file that shows was read, or how far that is: its five stages in the web client's order and words, on a tab of
//! its details, and one line beneath its actions for as long as not all of it is read. Which stages there are and how each stands
//! is the state's.
//!
//! What is said of a stage stands in one list of [parts](StagePart), which the page is declared from and which is laid out.

use super::session::{Piece, Placed};
use super::{Command, Id, Region, Screen, StagePart};
use crate::Feed;
use mikoshi_domain::items::IngestState;
use mikoshi_domain::legible;
use mikoshi_domain::signals::duration_text;
use mikoshi_domain::stages::{Stage, Standing};
use mikoshi_domain::time::Timestamp;
use mikoshi_state::state::Live;
use native_components::layout::Part;
use native_components::{Contents, StepMark, Theme, said, step_size};
use native_interface::Text;
use native_view::{Page, Ui};

/// What is said over the stages where some of what happened in them is gone, and of each of those.
const PART_UNKEPT: &str =
    "Some details are no longer kept: the service keeps what happened for a week only.";
const NO_TIME: &str = "Its time is no longer kept";
/// What a tool is told once all of it is read.
const READ: &str = "Mikoshi has read all of this file.";
/// Where the job did its part and the service couldn't keep what it made.
const UNSAVED: &str = "It was processed, but it couldn't be saved for search.";
const READING: &str = "Reading the stages\u{2026}";
/// What is said while the stream of them is opened again.
const REAWAITED: &str = "Reconnecting\u{2026}";
/// What is said once nothing more is heard of it.
const UNHEARD: &str = "What happens from here on isn't heard. Open the file again to go on.";

/// How many letters show of why a step failed, which can hold a whole answer of another service, and of a worker's name.
const MOST_OF_WHY: usize = 2000;
const MOST_OF_NAME: usize = 100;

/// The step after the job's own work, in which what that read is kept for search.
const INGESTED: usize = 4;

/// How a stage stands, in the web client's words, and none of one that came only so far: what it says of itself is all that is so.
fn standing(stage: &Stage) -> Option<&'static str> {
    Some(match stage.standing {
        Standing::Pending => "Pending",
        Standing::Active => "In progress",
        Standing::Complete => "Complete",
        Standing::Failed => "Failed",
        Standing::Cancelled => "Cancelled",
        Standing::Unknown => "Not known",
        Standing::Partly => return None,
    })
}

/// The number of an attempt that isn't the first.
fn again(stage: &Stage) -> Option<u32> {
    stage.attempt.filter(|attempt| *attempt > 1)
}

/// How long it took, and where it was tried again how long the last attempt did, which is all that its times are of.
fn took(stage: &Stage) -> Option<String> {
    let (began, ended) = stage.began.zip(stage.ended)?;
    let took = (began <= ended).then(|| duration_text(ended.since(began)))?;
    Some(match again(stage) {
        Some(attempts) => format!("the last of {attempts} attempts took {took}"),
        None => format!("took {took}"),
    })
}

/// The mark of the stage in this place.
fn mark(at: usize, stage: &Stage) -> StepMark {
    match stage.standing {
        Standing::Pending => StepMark::Waiting(at + 1),
        Standing::Unknown => StepMark::Unknown,
        Standing::Active => StepMark::Active,
        Standing::Complete => StepMark::Done,
        Standing::Failed => StepMark::Failed,
        Standing::Cancelled => StepMark::Stopped,
        Standing::Partly => StepMark::Partly,
    }
}

/// What the service was told by others, with what would hide or turn a letter shown by its number, and how much more there is than the
/// first `most` letters.
fn quoted(text: &str, most: usize) -> String {
    let text = text.trim();
    // It is cut as the service sent it: a letter's number is written after that, and is never cut itself, nor counted.
    let Some((first, left)) = legible::first(text, most) else {
        return legible::plain(text).into_owned();
    };
    let first = legible::plain(first);
    format!("{first}\u{2026} ({left} more letters don't show.)")
}

/// Where the reading isn't whole, what that means for who searches. Nothing of a state that this client doesn't know.
fn reading(state: &IngestState) -> Option<&'static str> {
    Some(match state {
        IngestState::Pending => "Mikoshi hasn't begun to read this file.",
        IngestState::Running => {
            "Mikoshi is still reading this file. A search finds all of it once that is done."
        }
        IngestState::Failed => {
            "Mikoshi couldn't read all of this file, so a search may miss what is in it."
        }
        IngestState::Incomplete => {
            "Mikoshi read only part of this file, so a search may miss some of it."
        }
        IngestState::Cancelled => {
            "Reading this file was cancelled, so a search may miss what is in it."
        }
        IngestState::Completed | IngestState::Unknown(_) => return None,
    })
}

impl<F: Feed> Screen<F> {
    fn steps(&self) -> Option<[Stage; 5]> {
        self.item()?.steps()
    }

    /// What is said beneath the item's actions for as long as not all of it is read. Where it failed it names the step at which it
    /// did, as that is called among the events, where the service's own words are.
    pub(super) fn unwhole(&self) -> Option<String> {
        let ingest = self.item()?.ingest()?;
        let own = reading(&ingest)?;
        // One that is incomplete or was stopped says so itself.
        let at = self
            .item()?
            .failed_at()
            .filter(|_| ingest == IngestState::Failed);
        Some(match at {
            None => own.to_owned(),
            Some((INGESTED, _)) => format!("{own} {UNSAVED}"),
            Some((_, stage)) => format!("{own} It stopped at {}.", stage.name),
        })
    }

    /// The same as a tool is told it: with the stage that is under way, and once all of it is read that too, which is seen as the
    /// line goes.
    pub(super) fn unwhole_told(&self) -> Option<String> {
        let Some(own) = self.unwhole() else {
            let is_read = self.item()?.ingest()? == IngestState::Completed;
            return is_read.then(|| READ.to_owned());
        };
        Some(match self.stage_told() {
            Some(more) => format!("{own} {more}"),
            None => own,
        })
    }

    /// When the file was read, and in how long since it was queued for that.
    pub(super) fn took(&self) -> Option<String> {
        let [_, queued, processing, _, ingested] = self.steps()?;
        if ingested.standing != Standing::Complete {
            return None;
        }
        // The queue and the job's end are told by one clock, and that all was saved by another. It may have been read again long after it
        // was uploaded.
        let own = queued.ended.zip(processing.ended);
        let took = own.filter(|(began, ended)| began <= ended);
        let took = took.map(|(began, ended)| format!(" in {}", duration_text(ended.since(began))));
        let day = processing.ended.or(ingested.ended)?;
        let day = day.local(self.feed.state().zone()).date_in_words();
        Some(format!("Processed{} on {day}", took.unwrap_or_default()))
    }

    /// When the file was uploaded, since when a stage goes on, or how long one took, or when it ended where that isn't known. The
    /// state has no clock, so how long one has gone on isn't said.
    fn when(&self, at: usize, stage: &Stage) -> Option<String> {
        let zone = self.feed.state().zone();
        let said = |time: Timestamp| time.local(zone).in_words_to_the_second();
        if at == 0 {
            let is_there = stage.standing == Standing::Complete;
            // The item's own, which is kept for as long as that, and stands among its facts too.
            let made = self.detail().map(|it| it.item.created);
            return made.filter(|_| is_there).map(said);
        }
        if stage.is_unkept {
            return Some(NO_TIME.to_owned());
        }
        if stage.standing == Standing::Active {
            return stage.began.map(|began| format!("since {}", said(began)));
        }
        let ended = stage.ended?;
        Some(match took(stage) {
            Some(took) if stage.standing == Standing::Complete => took,
            Some(took) => format!("{}, {took}", said(ended)),
            None => said(ended),
        })
    }

    /// What is said of a stage, in order.
    fn parts_of(&self, at: usize, stage: &Stage) -> Vec<(StagePart, String)> {
        // One that goes on failed before.
        let reason = stage.reason.as_ref().map(|it| quoted(it, MOST_OF_WHY));
        let reason = reason.map(|why| match stage.standing {
            Standing::Active => format!("The attempt before failed: {why}"),
            _ => why,
        });
        let when = self.when(at, stage);
        // Where it is said how long the last one took, so is which that was.
        let attempt = again(stage).filter(|_| took(stage).is_none());
        let parts = [
            (StagePart::Name, Some(stage.name.to_owned())),
            (StagePart::Standing, standing(stage).map(str::to_owned)),
            (StagePart::When, when),
            (
                StagePart::Attempt,
                attempt.map(|attempt| format!("Attempt {attempt}")),
            ),
            // Why comes before which machine it was: that is what a person came for.
            (StagePart::Reason, reason),
            (
                StagePart::Note,
                stage.note.as_ref().map(|it| quoted(it, MOST_OF_NAME)),
            ),
        ];
        let parts = parts.into_iter();
        parts.filter_map(|(part, it)| Some((part, it?))).collect()
    }

    /// What is said over the stages, or in their place: that they are read, that nothing or not all is known of them, or why
    /// nothing more is heard. What is missing may still come until all that happened before has been told.
    pub(super) fn stages_said(&self) -> Option<String> {
        let steps = self.steps();
        let stages = self.item()?.stages()?;
        match stages.live() {
            Live::Lost(error) => Some(format!("What happens isn't heard now. {error}")),
            Live::Reconnecting => Some(REAWAITED.to_owned()),
            Live::Ended => Some(UNHEARD.to_owned()),
            Live::Connected if stages.knows_history() => match steps {
                None => None,
                Some(each) => {
                    // When it was uploaded the item says too.
                    let lacks_some = each.iter().skip(1).any(|it| it.is_unkept);
                    lacks_some.then(|| PART_UNKEPT.to_owned())
                }
            },
            Live::Waiting | Live::Connected => steps.is_none().then(|| READING.to_owned()),
        }
    }

    /// How far an ingest is that goes on, for the one status that tells how it stands, so that a tool is told of each stage
    /// once, and of no batch: those come many in a second. Nothing of it until all that happened before has been told, which is no
    /// news.
    fn stage_told(&self) -> Option<String> {
        self.item()?.stages().filter(|it| it.knows_history())?;
        self.item()?.ingest().filter(|it| !it.is_ended())?;
        let [_, queued, processing, ..] = self.steps()?;
        let attempt = again(&processing).map(|attempt| format!(", attempt {attempt}"));
        let attempt = attempt.unwrap_or_default();
        Some(match (processing.standing, queued.standing) {
            (Standing::Active, _) => format!("Processing{attempt}."),
            (Standing::Complete, _) => "Processing is complete.".to_owned(),
            (Standing::Failed, _) => "Processing failed.".to_owned(),
            (Standing::Pending, Standing::Complete) => "Queued.".to_owned(),
            _ => return None,
        })
    }

    /// Declares them, beneath what is said of all of them.
    pub(super) fn declare_stages(&self, page: &mut Page<'_, Id, Command>) {
        let said = [
            (Region::Took, self.took().is_some()),
            (Region::Unheard, self.stages_said().is_some()),
        ];
        self.declare_said(page, said);
        for (at, stage) in self.steps().iter().flatten().enumerate() {
            let parts = self.parts_of(at, stage).into_iter().map(|(part, said)| {
                let id = Id::Region(Region::StagePart(at, part));
                (id, Text::from(said))
            });
            page.text(Id::Region(Region::Stage(at)), parts);
        }
    }

    /// Finds the place of them, from their own corner, where they are this wide.
    pub(super) fn arrange_stages(&self, ui: &mut Ui<'_, Id>, theme: &Theme, width: f32) -> Placed {
        let page = Contents::of(ui, &Id::Region(Region::Panel));
        let steps = self.steps();
        let mut parts = Part::column().gap(theme.space.xs);
        for id in page.ids() {
            match id {
                Id::Region(Region::Took) => {
                    parts = parts.with([said(ui, id, theme.small(theme.ink))]);
                }
                Id::Region(Region::Unheard) => {
                    parts = parts.with([said(ui, id, theme.small(theme.muted))]);
                }
                Id::Region(Region::Stage(at)) => {
                    let stage = steps.as_ref().and_then(|it| it.get(*at));
                    let stage = stage.map(|stage| self.stage(ui, theme, stage, (id, page.ids())));
                    parts = parts.with(stage);
                }
                _ => {}
            }
        }
        let measures = &mut self.measures(ui, (width, f32::INFINITY));
        let places = self.laid(parts, &page, measures, width);
        let mut placed = Placed::of(&places);
        placed.pieces = std::mem::take(&mut placed.said);
        placed.outlines = self.outlines(&places).collect();
        let tops: Vec<_> = (0..)
            .map_while(|at| places.get(&Id::Region(Region::Stage(at))))
            .collect();
        for (at, stage) in steps.iter().flatten().enumerate() {
            let Some(place) = tops.get(at) else { break };
            let next = tops.get(at + 1).map(|it| it.top);
            placed.steps.push((*place, mark(at, stage), next));
        }
        placed
    }

    /// One stage: beside its mark its name, over how it stands, and more about that.
    fn stage(
        &self,
        ui: &Ui<'_, Id>,
        theme: &Theme,
        stage: &Stage,
        (id, page): (&Id, &[Id]),
    ) -> Piece {
        let quiet = theme.small(theme.muted);
        let Id::Region(Region::Stage(own)) = id else {
            return Part::column();
        };
        let ink = mark(*own, stage).ink(theme);
        // A line of its own for the name, one for how it stands, and one for each thing more.
        let mut lines = [const { Vec::new() }; 3];
        for id in page {
            let Id::Region(Region::StagePart(at, part)) = id else {
                continue;
            };
            if at != own {
                continue;
            }
            let (line, style) = match part {
                StagePart::Name => (0, theme.reading(theme.ink).weighing(theme.strong)),
                StagePart::Standing => (1, theme.small(ink).weighing(theme.strong)),
                StagePart::When | StagePart::Attempt => (1, quiet.clone()),
                StagePart::Note => (2, quiet.clone()),
                StagePart::Reason => (2, theme.small(theme.ink)),
            };
            lines[line].push(said(ui, id, style));
        }
        let [name, stands, more] = lines;
        let stands = Part::row()
            .wrap()
            .gap(theme.space.xs2)
            .row_gap(0.0)
            .with(stands);
        let words = Part::column().with(name).with([stands]).with(more);
        let mark = Part::column().width(step_size(theme)).shrink(0.0);
        let row = Part::row().gap(theme.space.xs).key(id.clone());
        row.with([mark, words.flex_share(1.0).min_width(0.0)])
    }
}
