//! How far the ingest of the file that shows is: its five stages under the button that opens them, in the web client's order
//! and words. Which there are, how each stands and whether they are open is the state's.
//!
//! What is said of a stage stands in one list of [parts](StagePart), which the page is declared from and which is laid out.

use super::session::{Piece, Placed};
use super::{Command, Id, Region, Screen, StagePart};
use crate::Feed;
use mikoshi_domain::signals::duration_text;
use mikoshi_domain::stages::{Stage, Standing};
use mikoshi_domain::time::Timestamp;
use mikoshi_state::state::Live;
use native_components::layout::Part;
use native_components::{Contents, StepMark, Theme, said, step_size};
use native_interface::aria::Role;
use native_interface::{Control, Stop, Text};
use native_view::{Page, Ui};

/// What a tool is told they are.
pub(super) const STAGES: &str = "Stages";
/// What is said of an ingest that is over and of which no event came.
const UNKEPT: &str =
    "Nothing is known of its stages: the service keeps what happened for a week only.";
/// What is said of a stage of which that is so, while others are told of.
const PART_UNKEPT: &str = "Details are no longer kept";
const READING: &str = "Reading the stages\u{2026}";
/// What is said while the stream of them is opened again.
const REAWAITED: &str = "Reconnecting\u{2026}";
/// What is said once nothing more is heard of it.
const UNHEARD: &str = "What happens from here on isn't heard. Open the file again to go on.";

/// How a stage stands, in the web client's words.
fn standing(stage: &Stage) -> &'static str {
    match stage.standing {
        Standing::Pending => "Pending",
        Standing::Active => "In progress",
        Standing::Complete => "Complete",
        Standing::Failed => "Failed",
        Standing::Unknown => "Not known",
    }
}

/// The number of an attempt that isn't the first.
fn again(stage: &Stage) -> Option<u32> {
    stage.attempt.filter(|attempt| *attempt > 1)
}

/// The mark of the stage in this place.
fn mark(at: usize, stage: &Stage) -> StepMark {
    match stage.standing {
        // The marks have none for what isn't known: its number claims no more than the words beside it.
        Standing::Pending | Standing::Unknown => StepMark::Waiting(at + 1),
        Standing::Active => StepMark::Active,
        Standing::Complete => StepMark::Done,
        Standing::Failed => StepMark::Failed,
    }
}

impl<F: Feed> Screen<F> {
    fn steps(&self) -> Option<[Stage; 5]> {
        self.item()?.steps()
    }

    /// Whether they are open.
    fn shows_stages(&self) -> bool {
        self.item().is_some_and(|it| it.shows_stages())
    }

    /// When a stage began that goes on, or when it ended and how long it took. The state has no clock, so how long one has
    /// gone on isn't said.
    fn when(&self, stage: &Stage) -> Option<String> {
        let zone = self.feed.state().zone();
        let at = |time: Timestamp| time.local(zone).in_words_to_the_second();
        if stage.standing == Standing::Active {
            return stage.began.map(|began| format!("since {}", at(began)));
        }
        let ended = stage.ended?;
        let began = stage.began.filter(|began| *began <= ended);
        let took = began.map(|began| format!(", took {}", duration_text(ended.since(began))));
        Some(at(ended) + &took.unwrap_or_default())
    }

    /// Whether what is missing of the stages is no longer kept, rather than still to come.
    fn has_all_that_is_kept(&self) -> bool {
        let stages = self.item().and_then(|it| it.stages());
        stages.is_some_and(|it| it.knows_history() && *it.live() == Live::Connected)
    }

    /// What is said of a stage, in order.
    fn parts_of(&self, stage: &Stage) -> Vec<(StagePart, String)> {
        // One that goes on failed before.
        let reason = stage.reason.as_ref().map(|why| match stage.standing {
            Standing::Active => format!("The attempt before failed: {why}"),
            _ => why.clone(),
        });
        let is_unkept = stage.is_unkept && self.has_all_that_is_kept();
        let note = stage.note.clone();
        let parts = [
            (StagePart::Name, Some(stage.name.to_owned())),
            (StagePart::Standing, Some(standing(stage).to_owned())),
            (StagePart::When, self.when(stage)),
            (
                StagePart::Attempt,
                again(stage).map(|attempt| format!("Attempt {attempt}")),
            ),
            (
                StagePart::Note,
                note.or_else(|| is_unkept.then(|| PART_UNKEPT.to_owned())),
            ),
            (StagePart::Reason, reason),
        ];
        let parts = parts.into_iter();
        parts.filter_map(|(part, it)| Some((part, it?))).collect()
    }

    /// What is said over the stages, or in their place: that they are read, that nothing is known of them, or why nothing
    /// more is heard.
    pub(super) fn stages_said(&self) -> Option<String> {
        let has_steps = self.steps().is_some();
        let stages = self.item()?.stages()?;
        match stages.live() {
            Live::Lost(error) => Some(format!("What happens isn't heard now. {error}")),
            Live::Reconnecting => Some(REAWAITED.to_owned()),
            Live::Ended => Some(UNHEARD.to_owned()),
            Live::Waiting | Live::Connected if has_steps => None,
            Live::Connected if stages.knows_history() => Some(UNKEPT.to_owned()),
            Live::Waiting | Live::Connected => Some(READING.to_owned()),
        }
    }

    /// How far the ingest is, for the one status that tells how it stands, so that a tool is told of each stage once, and of
    /// no batch: those come many in a second. Nothing of it until all that happened before has been told, which is no news.
    /// Of one that is over it says why, where that isn't said by how it ended.
    pub(super) fn stage_told(&self) -> Option<String> {
        let stages = self.item()?.stages().filter(|it| it.knows_history())?;
        let ingest = self.item()?.ingest()?;
        if ingest.is_ended() {
            let reason = stages.stages().reason().filter(|_| ingest.is_retryable());
            return reason.map(str::to_owned);
        }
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

    /// Declares them, where they are open.
    pub(super) fn declare_stages(&self, page: &mut Page<'_, Id, Command>) {
        if !self.shows_stages() {
            return;
        }
        // The focus goes there from Retry.
        let whole = Control {
            stop: Stop::Program,
            ..Control::inert(STAGES, Role::Group)
        };
        page.open(Id::Region(Region::Stages), whole, Vec::new());
        self.declare_said(page, [(Region::Unheard, self.stages_said().is_some())]);
        for (at, stage) in self.steps().iter().flatten().enumerate() {
            let parts = self.parts_of(stage).into_iter().map(|(part, said)| {
                let id = Id::Region(Region::StagePart(at, part));
                (id, Text::from(said))
            });
            page.text(Id::Region(Region::Stage(at)), parts);
        }
        page.close();
    }

    /// Finds the place of them, from their own corner, where they are this wide and open.
    pub(super) fn arrange_stages(
        &self,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        width: f32,
    ) -> Option<Placed> {
        let whole = Id::Region(Region::Stages);
        ui.control(&whole)?;
        let page = Contents::of(ui, &whole);
        let steps = self.steps();
        let mut parts = Part::column().key(whole).gap(theme.space.xs);
        for id in page.ids() {
            match id {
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
        Some(placed)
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
