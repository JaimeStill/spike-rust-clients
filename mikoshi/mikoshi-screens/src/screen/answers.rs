//! The dialog of a session's answers: how each begins, and under it the name to save it under with the button that does, or
//! what it was saved as.
//!
//! What is said and what is used stand in one list of [lines](Line), which the page is declared from and the body laid out
//! from, so that a tool hears them in the order an eye finds them.

use super::dialog::{Inside, Part};
use super::page::Leave;
use super::{Command, Id, Region, Screen};
use crate::Feed;
use mikoshi_state::command::Refusal;
use mikoshi_state::dialog::Dialog;
use mikoshi_state::focus::{Focus, InDialog};
use native_components::{Row, field_height, label_size, link_size};
use native_surface::{Job, Point, Rect};
use native_view::{Page, Ui};

/// What stands over the field for a name.
pub(super) const ANALYSIS_NAME: &str = "Analysis name";
/// What stands before the link to what an answer was saved as.
pub(super) const SAVED_AS: &str = "Saved as";
/// What the button of an answer says before and after.
const SAVE: &str = "Save as analysis";
const SAVED: &str = "Saved";
/// How many lines of an answer show, and how many letters are looked at for them.
const LINES: usize = 2;
const LETTERS: usize = 240;
/// How wide the field for a name is at least, in em, for the button to stand beside it.
const NAME: f32 = 12.0;
/// How wide it is at most: a name is short.
const NAME_MOST: f32 = 24.0;

/// One thing in the dialog's body, from its top.
enum Line {
    /// How the answer of a turn begins.
    Answer(u32),
    /// What saves it: a name and a button, or in their place what it was saved as.
    Save(u32),
    /// Why it wasn't saved.
    Trouble,
    /// Why it can't be saved now, which its button tells a tool.
    Why(String),
}

impl<F: Feed> Screen<F> {
    /// Whether the open dialog is that of the answers of a session.
    pub(super) fn has_answers(&self) -> bool {
        matches!(self.feed.state().dialog(), Some(Dialog::Answers { .. }))
    }

    fn is_saved(&self, seq: u32) -> bool {
        self.feed.state().saved_answer(seq).is_some()
    }

    /// What the button of an answer says.
    pub(super) fn saves_answer(&self, seq: u32) -> &'static str {
        if self.is_saved(seq) { SAVED } else { SAVE }
    }

    /// How the answer of a turn begins.
    fn answer_begins(&self, seq: u32) -> String {
        let answers = self.feed.state().answers().into_iter();
        let turn = answers.into_iter().find(|turn| turn.seq == seq);
        turn.map(|turn| turn.beginning(LETTERS)).unwrap_or_default()
    }

    pub(super) fn answer_told(&self, seq: u32) -> String {
        format!("Turn {seq}: {}", self.answer_begins(seq))
    }

    fn lines_of_answers(&self) -> Vec<Line> {
        let state = self.feed.state();
        let tried = match state.dialog() {
            Some(Dialog::Answers { tried }) => *tried,
            _ => None,
        };
        let mut has_trouble = state.trouble().is_some();
        let mut lines = Vec::new();
        for turn in state.answers() {
            let seq = turn.seq;
            lines.extend([Line::Answer(seq), Line::Save(seq)]);
            if tried == Some(seq) && std::mem::take(&mut has_trouble) {
                lines.push(Line::Trouble);
            } else if let Some(why) = self.held_back(seq) {
                lines.push(Line::Why(why));
            }
        }
        if has_trouble {
            // The answer it is of isn't there any more.
            lines.push(Line::Trouble);
        }
        lines
    }

    /// Why an answer that isn't saved can't be, where that isn't only for a moment.
    fn held_back(&self, seq: u32) -> Option<String> {
        let button = self
            .feed
            .state()
            .control(&Focus::Dialog(InDialog::Answer(seq)))?;
        match button.kind.click()? {
            Err(Refusal::Busy | Refusal::IsSaved | Refusal::ReadOnly) | Ok(_) => None,
            Err(why) => Some(why.to_string()),
        }
    }

    /// Declares what the body holds.
    pub(super) fn declare_answers(&self, page: &mut Page<'_, Id, Command>, leave: Leave<'_>) {
        for line in self.lines_of_answers() {
            match line {
                Line::Answer(seq) => self.declare_said(page, [(Region::Answer(seq), true)]),
                Line::Save(seq) => {
                    self.declare_said(page, [(Region::SavedAs(seq), self.is_saved(seq))]);
                    for control in [
                        InDialog::AnswerName(seq),
                        InDialog::SavedAs(seq),
                        InDialog::Answer(seq),
                    ] {
                        self.declare_control(page, &Focus::Dialog(control), leave);
                    }
                }
                Line::Trouble => self.declare_said(page, [(Region::Trouble, true)]),
                Line::Why(_) => {}
            }
        }
    }

    /// Lays out the body, in a place this wide.
    pub(super) fn answers(&self, ui: &mut Ui<'_, Id>, width: f32) -> Inside {
        let theme = &self.theme;
        let mut inside = Inside::default();
        let mut has_row = false;
        for line in self.lines_of_answers() {
            match line {
                Line::Answer(seq) => {
                    if std::mem::replace(&mut has_row, true) {
                        inside.end_row(theme, width, theme.space.xs);
                    }
                    let row = Row {
                        more: vec![self.answer_cut(ui, seq, width).into()],
                        ..Row::new(format!("Turn {seq}"))
                    };
                    let id = Id::Region(Region::Answer(seq));
                    inside.put_row(ui, theme, (id, &row, None), width, Vec::new());
                }
                Line::Save(seq) => self.save_row(ui, &mut inside, seq, width),
                Line::Trouble => {
                    let said = self.region(Region::Trouble).name;
                    let words = self.lines(ui, &said, theme.reading(theme.danger.ink), width);
                    inside.say(Region::Trouble, words, theme.space.xs2);
                }
                Line::Why(why) => {
                    let words = self.lines(ui, &why, theme.small(theme.muted), width);
                    let at = Point::new(0.0, inside.next(theme.space.xs2));
                    let place = Rect::sized(at, words.width.ceil(), words.height);
                    inside.add(place, Part::Said(words));
                }
            }
        }
        if has_row {
            inside.end_row(theme, width, theme.space.xs);
        }
        inside
    }

    /// How an answer begins, on as many lines as the web client gives it.
    fn answer_cut(&self, ui: &mut Ui<'_, Id>, seq: u32, width: f32) -> String {
        let style = self.theme.small(self.theme.muted);
        let mut text = self.answer_begins(seq);
        loop {
            let mut job = Job::new(&*text, style.clone());
            job.width = width;
            let laid = ui.backend.lay(job);
            let past = laid.lines().get(LINES).and_then(|line| line.stops.first());
            let Some((past, _)) = past else {
                return text;
            };
            // What is on the lines that show, less a letter each time until its ellipsis has room there.
            let shown = text.get(..*past).unwrap_or_default();
            let mut shown = shown.trim_end_matches('\u{2026}').trim_end().to_owned();
            if shown.pop().is_none() {
                return text;
            }
            text = format!("{}\u{2026}", shown.trim_end());
        }
    }

    /// The name and the button, or what it was saved as with the button where it was, so that a press that comes late lands
    /// on that.
    fn save_row(&self, ui: &mut Ui<'_, Id>, inside: &mut Inside, seq: u32, width: f32) {
        let theme = &self.theme;
        let of = |control| Id::Dialog(control);
        let (name, link, button) = (
            of(InDialog::AnswerName(seq)),
            of(InDialog::SavedAs(seq)),
            of(InDialog::Answer(seq)),
        );
        let gap = theme.space.s;
        // It stands where it did before it was saved.
        let (wide, tall) = label_size(ui, theme, SAVE);
        let is_beside = width - wide - gap >= theme.em(NAME);
        let across = if is_beside { width - wide - gap } else { width };
        let across = across.min(theme.em(NAME_MOST));
        let high = field_height(theme, 1, true);
        let top = inside.next(theme.space.xs3);
        if ui.control(&name).is_some() {
            inside.put(name, Rect::sized(Point::new(0.0, top), across, high));
        } else {
            let said = ui.words(SAVED_AS, theme.reading(theme.ink));
            let indent = said.width.ceil() + theme.space.xs3;
            let (long, deep) = link_size(ui, theme, &link, f32::INFINITY);
            // On one line with its words where it has room there, else under them.
            let (down, at, (long, deep)) = if indent + long <= across {
                let down = high - ((tall + deep) / 2.0).round();
                (down, Point::new(indent, 0.0), (long, deep))
            } else {
                let under = link_size(ui, theme, &link, across);
                (0.0, Point::new(0.0, said.height), under)
            };
            let corner = Point::new(0.0, top + down);
            let place = Rect::sized(corner, said.width.ceil(), said.height);
            inside.add(place, Part::Words(Region::SavedAs(seq), said));
            inside.put(link, Rect::sized(corner.moved(at.x, at.y), long, deep));
        }
        let at = if is_beside {
            Point::new(across + gap, top + high - tall)
        } else {
            let under = inside.next(0.0).max(top + high);
            Point::new(0.0, under + theme.space.xs2)
        };
        inside.put(button, Rect::sized(at, wide.min(width), tall));
    }
}
