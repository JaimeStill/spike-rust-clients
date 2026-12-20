//! Keeps the on-screen keyboard's copy of the text and egui's focused text field the same.
//!
//! An Android input method edits a buffer that GameActivity holds, and says only that it changed.
//! So this compares that buffer with the last state both sides shared. What the keyboard changed
//! becomes egui events, and what egui changed, by a tap or by sending the message, is written back.

use std::ops::Range;

use eframe::egui::accesskit::{Role, TreeUpdate};
use eframe::egui::text::{CCursor, CCursorRange};
use eframe::egui::text_edit::TextEditState;
use eframe::egui::{Context, Event, Id, ImeEvent, Key, Modifiers, RawInput};
use winit::platform::android::activity::AndroidApp;
use winit::platform::android::activity::input::{
    ImeOptions, InputType, TextInputAction, TextInputState, TextSpan,
};

/// Text with its selection and the part being composed, counted in characters.
#[derive(Clone, Debug, Default, PartialEq)]
struct Buffer {
    text: Vec<char>,
    selection: Range<usize>,
    composing: Option<Range<usize>>,
}

/// The connection between the keyboard and the focused field.
pub struct Keyboard {
    app: AndroidApp,
    /// The keyboard's buffer, as last read or written.
    known: Buffer,
    field: Option<Id>,
    /// Whether the last events left the field's cursor to be put where the keyboard has it.
    settle: bool,
    enter: bool,
    /// The field's text in the last frame, to log what it shows.
    shown: Vec<char>,
}

impl Keyboard {
    pub fn new(app: AndroidApp) -> Self {
        app.set_ime_editor_info(
            InputType::TYPE_CLASS_TEXT
                | InputType::TYPE_TEXT_FLAG_MULTI_LINE
                | InputType::TYPE_TEXT_FLAG_AUTO_CORRECT
                | InputType::TYPE_TEXT_FLAG_CAP_SENTENCES,
            TextInputAction::None,
            ImeOptions::IME_FLAG_NO_FULLSCREEN,
        );
        Self {
            app,
            known: Buffer::default(),
            field: None,
            settle: false,
            enter: false,
            shown: Vec::new(),
        }
    }

    /// Turns what the keyboard changed into egui's events. Call it before each frame.
    pub fn read(&mut self, ctx: &Context, input: &mut RawInput) {
        ctx.enable_accesskit();
        let Some(id) = self.field else { return };
        if std::mem::take(&mut self.enter) {
            input.events.extend([true, false].map(enter));
        }
        let new = Buffer::from(self.app.text_input_state());
        if new == self.known {
            return;
        }
        log::info!("keyboard: {:?} -> {new:?}", self.known);
        let old = std::mem::replace(&mut self.known, new);
        let new = &self.known;
        self.settle = true;
        if old.text == new.text && old.composing == new.composing {
            select(ctx, id, &new.selection);
            return;
        }

        let (start, old_end, new_end) = changed(&old, new);
        select(ctx, id, &(old_end..old_end));
        if old_end > start {
            input.events.push(Event::Ime(ImeEvent::DeleteSurrounding {
                before_chars: old_end - start,
                after_chars: 0,
            }));
        }
        // egui keeps its cursor at the composed text, so text after that can't be in one step.
        let composing = new.composing.clone().filter(|range| range.end == new_end);
        let settled = composing.as_ref().map_or(new_end, |range| range.start);
        let mut text: String = new.text[start..settled].iter().collect();
        if text.ends_with('\n') && composing.is_none() {
            text.pop();
            self.enter = true;
            ctx.request_repaint();
        }
        if !text.is_empty() || old.composing.is_some() {
            input.events.push(Event::Ime(ImeEvent::Commit(text)));
        }
        if let Some(range) = composing {
            input.events.push(Event::Ime(ImeEvent::Preedit {
                text: new.text[range.clone()].iter().collect(),
                active_range_chars: (range.start <= new.selection.start
                    && new.selection.end <= range.end)
                    .then(|| new.selection.start - range.start..new.selection.end - range.start),
            }));
        }
    }

    /// Writes the focused field's text and selection to the keyboard, if they differ from what it
    /// has. Call it after each frame, with the tree that holds the field's text.
    pub fn write(&mut self, ctx: &Context, tree: Option<&TreeUpdate>) {
        let Some((id, text)) = focused_field(ctx, tree) else {
            self.field = None;
            return;
        };
        if text != self.shown {
            log::info!("shows {:?}", text.iter().collect::<String>());
            self.shown.clone_from(&text);
        }
        let entered = self.field.replace(id) != Some(id);
        let settle = std::mem::take(&mut self.settle);
        let selection = TextEditState::load(ctx, id)
            .and_then(|state| state.cursor.char_range())
            .map_or(text.len()..text.len(), |range| {
                let range = range.as_sorted_char_range();
                range.start.0..range.end.0
            });
        let same_text = text == self.known.text;
        // egui selects the text being composed.
        let expected = self
            .known
            .composing
            .as_ref()
            .unwrap_or(&self.known.selection);
        if !entered && same_text && selection == *expected {
            return;
        }
        if !entered && same_text && settle {
            select(ctx, id, &self.known.selection);
            ctx.request_repaint();
            return;
        }
        self.known = Buffer {
            text,
            selection,
            composing: None,
        };
        log::info!("field: {:?}", self.known);
        self.app
            .set_text_input_state(TextInputState::from(&self.known));
    }
}

/// The focused text field and its text. egui gives the text of a field only in its accessibility
/// tree.
fn focused_field(ctx: &Context, tree: Option<&TreeUpdate>) -> Option<(Id, Vec<char>)> {
    let id = ctx.memory(|memory| memory.focused())?;
    let (_, node) = tree?
        .nodes
        .iter()
        .find(|(node, _)| *node == id.accesskit_id())?;
    matches!(node.role(), Role::TextInput | Role::MultilineTextInput)
        .then(|| (id, node.value().unwrap_or_default().chars().collect()))
}

/// Where the two differ: the common start, then the end of the change in each. It takes in both
/// composed parts, as egui replaces them whole.
fn changed(old: &Buffer, new: &Buffer) -> (usize, usize, usize) {
    let shared = |mut pairs: Box<dyn Iterator<Item = (&char, &char)> + '_>| {
        let mut count = 0;
        while pairs.next().is_some_and(|(a, b)| a == b) {
            count += 1;
        }
        count
    };
    let mut start = shared(Box::new(old.text.iter().zip(&new.text)));
    let mut tail = shared(Box::new(old.text.iter().rev().zip(new.text.iter().rev())));
    for buffer in [old, new] {
        if let Some(range) = &buffer.composing {
            start = start.min(range.start);
            tail = tail.min(buffer.text.len() - range.end);
        }
    }
    tail = tail.min(old.text.len().min(new.text.len()) - start);
    (start, old.text.len() - tail, new.text.len() - tail)
}

fn select(ctx: &Context, id: Id, range: &Range<usize>) {
    let mut state = TextEditState::load(ctx, id).unwrap_or_default();
    state.cursor.set_char_range(Some(CCursorRange::two(
        CCursor::new(range.start),
        CCursor::new(range.end),
    )));
    state.store(ctx, id);
}

fn enter(pressed: bool) -> Event {
    Event::Key {
        key: Key::Enter,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

/// Java counts text in UTF-16 units.
impl From<TextInputState> for Buffer {
    fn from(state: TextInputState) -> Self {
        let text: Vec<char> = state.text.chars().collect();
        let characters = |units: usize| {
            let mut passed = 0;
            text.iter()
                .take_while(|character| {
                    passed += character.len_utf16();
                    passed <= units
                })
                .count()
        };
        let range = |span: TextSpan| {
            let (a, b) = (characters(span.start), characters(span.end));
            a.min(b)..a.max(b)
        };
        Self {
            selection: range(state.selection),
            composing: state
                .compose_region
                .map(range)
                .filter(|range| !range.is_empty()),
            text,
        }
    }
}

impl From<&Buffer> for TextInputState {
    fn from(buffer: &Buffer) -> Self {
        let units = |characters: usize| {
            buffer.text[..characters.min(buffer.text.len())]
                .iter()
                .map(|character| character.len_utf16())
                .sum()
        };
        let span = |range: &Range<usize>| TextSpan {
            start: units(range.start),
            end: units(range.end),
        };
        Self {
            text: buffer.text.iter().collect(),
            selection: span(&buffer.selection),
            compose_region: buffer.composing.as_ref().map(span),
        }
    }
}
