//! Where the analysis that shows came from, under what is in it: a row for each thing known of that, by its name, with links
//! to what it names. The rows and their order are the web client's.
//!
//! What is said and what is used stand in one list of [rows](Row), which the page is declared from and which is laid out, so
//! that a tool hears them in the order an eye finds them.

use super::page::Leave;
use super::session::Placed;
use super::{Command, Id, Region, Screen};
use crate::Feed;
use mikoshi_domain::content::json::format_json;
use mikoshi_domain::items::{Approval, Citation, Making, Origin};
use mikoshi_domain::occurrence::Occurrence;
use mikoshi_state::focus::{Focus, InView};
use mikoshi_state::view::Lead;
use native_components::{Theme, link_size};
use native_surface::{Job, Point, Rect, Style};
use native_view::{Page, Ui};

/// What stands over it.
pub(super) const ORIGIN: &str = "Origin";
/// What is said of one that this client can't read, or of how it was made.
const UNREADABLE: &str = "This client can't read where this analysis came from.";
/// What is said where a sub-agent ran with nobody's approval, and where nothing is cited, in the web client's words.
const NO_APPROVAL: &str = "None: a stored rule allowed the call.";
const NO_CITATIONS: &str = "None.";
/// How wide the place is at least, in em, for the names to stand beside what is said, as the web client has it.
const BESIDE: f32 = 32.0;
/// Where a text that is cut can be read whole: what was said and called is in the session, and a system prompt is nowhere
/// else.
const IN_SESSION: &str = "The session has all of it, for as long as it is kept.";
const NOWHERE: &str = "This client shows the rest nowhere.";
/// How many letters of a text show at most. The service keeps what a person wrote and a system prompt whole, however long
/// they are, and all of it is laid out at once here.
const MOST: usize = 20_000;

/// One thing known of an origin.
struct Row {
    what: &'static str,
    parts: Vec<Said>,
}

/// What a row says, each part under the one before.
enum Said {
    Text(String),
    /// An id, a name of the service's, or JSON.
    Code(String),
    /// A link.
    Lead(Lead),
    /// A link to an item that is cited, and where in it.
    Cited(Lead, String),
    /// The button that shows the system prompt.
    Prompt,
}

fn row(what: &'static str, said: Said) -> Row {
    let parts = vec![said];
    Row { what, parts }
}

/// A text, and where it is longer than shows, what is left out of it and where that is.
fn text(text: &str, whole: &str) -> String {
    let Some((end, _)) = text.char_indices().nth(MOST) else {
        return text.to_owned();
    };
    let left = text[end..].chars().count();
    format!(
        "{}\u{2026}\n({left} more letters don't show. {whole})",
        &text[..end]
    )
}

fn schema(json: &str) -> String {
    let laid_out = format_json(json, usize::MAX).unwrap_or_else(|_| json.to_owned());
    text(&laid_out, IN_SESSION)
}

/// Where in an item a cited text is, as the web client's origin says it.
fn place_of(at: &Occurrence) -> String {
    let sha = at.chunk.source_text_sha256.to_string();
    let (source, chunk, span) = (at.source.as_str(), &at.chunk, at.span);
    format!(
        "{source}, sha256:{}\u{2026} chunker {}, index {}, bytes {}\u{2013}{}",
        sha.get(..12).unwrap_or(&sha),
        chunk.chunker,
        chunk.index,
        span.start,
        span.end
    )
}

fn cited(citations: &[Citation]) -> Row {
    let mut parts = Vec::new();
    for (text, citation) in citations.iter().enumerate() {
        parts.push(Said::Code(format!("{}. {}", text + 1, citation.handle)));
        let places = citation.occurrences.iter().enumerate();
        parts.extend(places.map(|(at, it)| Said::Cited(Lead::Cited(text, at), place_of(it))));
    }
    if parts.is_empty() {
        parts.push(Said::Text(NO_CITATIONS.to_owned()));
    }
    let what = "Citations";
    Row { what, parts }
}

impl<F: Feed> Screen<F> {
    /// Whether the item that shows has an origin, whether or not this client can read it.
    pub(super) fn has_origin(&self) -> bool {
        let item = self.item();
        item.is_some_and(|it| it.origin().is_some() || it.has_unreadable_origin())
    }

    fn rows_of_origin(&self) -> Vec<Row> {
        let Some(origin) = self.item().and_then(|it| it.origin()) else {
            return Vec::new();
        };
        let kind = match &origin.making {
            Making::Answer { .. } => "Saved answer",
            Making::Extraction { .. } => "Extraction",
            Making::Bound { .. } => "Bound analysis",
            Making::Unreadable => UNREADABLE,
        };
        let mut rows = vec![
            row("Kind", Said::Text(kind.to_owned())),
            row("Context", Said::Lead(Lead::Context)),
        ];
        if matches!(origin.making, Making::Bound { .. }) {
            rows.push(row("Target context", Said::Lead(Lead::Target)));
        }
        rows.push(row("Session", Said::Lead(Lead::Session)));
        if let Making::Answer { turn, .. } = &origin.making {
            rows.push(row("Turn", Said::Text(turn.to_string())));
        }
        let subagent = match &origin.making {
            Making::Bound { subagent, .. } => subagent.as_ref(),
            _ => None,
        };
        if subagent.is_some() {
            rows.push(row("Sub-agent session", Said::Lead(Lead::Subagent)));
        }
        rows.push(row("Model", Said::Code(origin.model.clone())));
        rows.extend(self.rows_of_making(origin));
        if subagent.is_some_and(|it| it.continues.is_some()) {
            rows.push(row("Continues", Said::Lead(Lead::Continues)));
        }
        rows.push(cited(&origin.citations));
        rows
    }

    /// What it was made from: what a person asked, what the model was told, and who let it run.
    fn rows_of_making(&self, origin: &Origin) -> Vec<Row> {
        let instruction = |it: &str| row("Instruction", Said::Text(text(it, IN_SESSION)));
        let prompt = |it: &str| {
            let mut parts = vec![Said::Prompt];
            if self.item().is_some_and(|it| it.shows_prompt()) {
                parts.push(Said::Text(text(it, NOWHERE)));
            }
            let what = "System prompt";
            Row { what, parts }
        };
        match &origin.making {
            Making::Answer {
                messages,
                system_prompt,
                ..
            } => {
                let messages = (1..).zip(messages);
                let messages = messages.map(|(at, it)| {
                    Said::Text(format!("{at}. {}", text(it.trim_end(), IN_SESSION)))
                });
                let messages = Row {
                    what: "Messages",
                    parts: messages.collect(),
                };
                vec![messages, prompt(system_prompt)]
            }
            Making::Extraction {
                instruction: asked,
                schema: json,
            } => vec![instruction(asked), row("Schema", Said::Code(schema(json)))],
            Making::Bound {
                instruction: asked,
                system_prompt,
                approval,
                ..
            } => {
                let approval = match approval {
                    Some(approval) => self.approved(approval),
                    None => NO_APPROVAL.to_owned(),
                };
                vec![
                    instruction(asked),
                    prompt(system_prompt),
                    row("Approval", Said::Text(approval)),
                ]
            }
            Making::Unreadable => Vec::new(),
        }
    }

    fn approved(&self, approval: &Approval) -> String {
        let at = approval.decided_at.local(self.feed.state().zone());
        let request = approval.request_id.as_ref();
        let request = request.map_or(String::new(), |it| format!(", request {it}"));
        format!(
            "Approved {}, decision {}{request}",
            at.in_words(),
            approval.decision
        )
    }

    /// What a tool is told of a row's part, with the row's name before the first.
    pub(super) fn origin_told(&self, row: usize, at: usize) -> String {
        if self.item().is_some_and(|it| it.has_unreadable_origin()) {
            return UNREADABLE.to_owned();
        }
        let Some(row) = self.rows_of_origin().into_iter().nth(row) else {
            return String::new();
        };
        let said = row.parts.into_iter().nth(at).and_then(|it| match it {
            Said::Text(text) | Said::Code(text) | Said::Cited(_, text) => Some(text),
            Said::Lead(_) | Said::Prompt => None,
        });
        match (at, said) {
            (0, Some(said)) => format!("{}: {said}", row.what),
            (0, None) => row.what.to_owned(),
            (_, said) => said.unwrap_or_default(),
        }
    }

    pub(super) fn declare_origin(&self, page: &mut Page<'_, Id, Command>, leave: Leave<'_>) {
        if !self.has_origin() {
            return;
        }
        self.declare_said(page, [(Region::Origin, true)]);
        let rows = self.rows_of_origin();
        if rows.is_empty() {
            self.declare_said(page, [(Region::OriginRow(0, 0), true)]);
        }
        for (number, row) in rows.into_iter().enumerate() {
            for (at, said) in row.parts.into_iter().enumerate() {
                let own = Region::OriginRow(number, at);
                let control = match said {
                    Said::Text(_) | Said::Code(_) => None,
                    Said::Lead(lead) | Said::Cited(lead, _) => Some(InView::Origin(lead)),
                    Said::Prompt => Some(InView::Prompt),
                };
                let is_cited = matches!(control, Some(InView::Origin(Lead::Cited(..))));
                // A row begins with its name, and where an item is cited is said after the item.
                self.declare_said(page, [(own, control.is_none() || at == 0)]);
                if let Some(control) = control {
                    self.declare_control(page, &Focus::View(control), leave);
                }
                self.declare_said(page, [(own, is_cited && at > 0)]);
            }
        }
    }

    /// Finds the place of all of it, from this far down, and returns its bottom.
    pub(super) fn arrange_origin(
        &self,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        (top, left, right): (f32, f32, f32),
        own: &mut Placed,
    ) -> f32 {
        let space = theme.space;
        let head = ui.words(ORIGIN, theme.title(theme.size.xl2));
        let mut top = top + space.xs;
        let next = top + head.height + space.xs2;
        own.says(ui, Region::Origin, Point::new(left, top), head);
        top = next;
        let rows = self.rows_of_origin();
        if rows.is_empty() {
            let mut job = Job::new(UNREADABLE, theme.reading(theme.muted));
            job.width = right - left;
            let words = ui.backend.lay(job);
            let bottom = top + words.height;
            own.says(ui, Region::OriginRow(0, 0), Point::new(left, top), words);
            return bottom;
        }
        let name = theme.reading(theme.muted).weighing(theme.strong);
        let names = rows.iter().map(|row| ui.words(row.what, name.clone()));
        let names: Vec<_> = names.collect();
        let widest = names.iter().map(|it| it.width).fold(0.0, f32::max).ceil();
        let is_beside = right - left >= theme.em(BESIDE);
        let from = if is_beside {
            left + widest + space.s
        } else {
            left
        };
        for (number, (row, name)) in rows.into_iter().zip(names).enumerate() {
            let bottom = top + name.height;
            let named = Rect::sized(Point::new(left, top), name.width.ceil(), name.height);
            own.said.push((named.corner(), name));
            let start = if is_beside { top } else { bottom };
            let mut at = start;
            for (part, said) in row.parts.into_iter().enumerate() {
                let from = Point::new(from, at);
                let is_control = matches!(said, Said::Lead(_) | Said::Prompt);
                let words;
                (at, words) = self.lay_said(ui, theme, (from.y, from.x, right), said, own);
                // The first is told with the row's name, and a control says itself.
                let place = match (part, is_control) {
                    (0, true) => named,
                    (0, false) => named.join(words),
                    _ => words,
                };
                own.stands(ui, Region::OriginRow(number, part), place);
            }
            top = at.max(bottom) + space.xs2;
        }
        top
    }

    /// Finds the place of one part of a row, and returns its bottom, and where what is said in it stands.
    fn lay_said(
        &self,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        (top, left, right): (f32, f32, f32),
        said: Said,
        own: &mut Placed,
    ) -> (f32, Rect) {
        let across = (right - left).max(1.0);
        let corner = Point::new(left, top);
        match said {
            Said::Text(text) => {
                let place = say(ui, own, (corner, across), text, theme.reading(theme.ink));
                (place.bottom, place)
            }
            Said::Code(text) => {
                let place = say(ui, own, (corner, across), text, theme.code(theme.ink));
                (place.bottom, place)
            }
            Said::Lead(lead) => {
                let id = Id::View(InView::Origin(lead));
                let (wide, high) = link_size(ui, theme, &id, across);
                let place = Rect::sized(corner, wide, high);
                own.links.push((id, place));
                (top + high, place)
            }
            Said::Cited(lead, place) => {
                let id = Id::View(InView::Origin(lead));
                let inset = theme.space.s;
                let corner = corner.moved(inset, 0.0);
                let across = (across - inset).max(1.0);
                let (wide, high) = link_size(ui, theme, &id, across);
                own.links.push((id, Rect::sized(corner, wide, high)));
                let under = corner.moved(0.0, high);
                let place = say(ui, own, (under, across), place, theme.small(theme.muted));
                (place.bottom + theme.space.xs3, place)
            }
            Said::Prompt => {
                let id = Id::View(InView::Prompt);
                let (wide, high) = self.size(ui, &id, across);
                let place = Rect::sized(corner, wide, high);
                own.controls.push((id, place));
                (top + high + theme.space.xs3, place)
            }
        }
    }
}

/// Finds the place of words, from this corner and this wide, and returns it.
fn say(
    ui: &mut Ui<'_, Id>,
    own: &mut Placed,
    (at, width): (Point, f32),
    text: String,
    style: Style,
) -> Rect {
    let mut job = Job::new(text, style);
    job.width = width;
    let words = ui.backend.lay(job);
    let place = Rect::sized(at, words.width.ceil(), words.height);
    own.said.push((at, words));
    place
}
