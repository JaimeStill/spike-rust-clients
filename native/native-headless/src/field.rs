//! A field to type in, from one frame to the next.

use crate::editor::{Editor, Step};
use crate::text::Fonts;
use accesskit::{Node, NodeId, Role, TextPosition, TextSelection as Selected};
use native_toolkit::adapter::{accesskit_id, describe};
use native_toolkit::controls::{Key, Press, aria};
use native_toolkit::{Drag, Edited, Event, Field, Line, Point, Rect, Style, node_id, text_place};

/// AccessKit's box for a rectangle.
fn bounds(rect: Rect) -> accesskit::Rect {
    let edge = f64::from;
    accesskit::Rect::new(
        edge(rect.left),
        edge(rect.top),
        edge(rect.right),
        edge(rect.bottom),
    )
}

/// What the toolkit's events have no word for.
#[derive(Clone, Debug)]
pub enum Edit {
    /// An input method shows this text while it is being composed. Nothing ends it.
    Compose(String),
    /// Backspace, or Delete, and with the key that means a whole word.
    Erase { back: bool, word: bool },
    /// The system's key for selecting everything, copying, or cutting, by its letter.
    Command(char),
}

/// What is kept of a field.
pub struct Kept {
    editor: Editor,
    style: Style,
    /// What the program has been given.
    text: String,
    scroll: f32,
    rect: Rect,
    /// Where the text shows.
    inner: Rect,
}

impl Kept {
    pub fn new(fonts: &mut Fonts, field: &Field<'_>) -> Self {
        Self {
            editor: Editor::new(fonts, field.text, &field.style),
            style: field.style.clone(),
            text: field.text.clone(),
            scroll: 0.0,
            rect: field.rect,
            inner: text_place(field.rect, field.style.line, field.lines),
        }
    }

    /// Takes over what the program has changed, then what the person did. Returns whether that changed the text.
    /// What is copied goes to `copy`.
    pub fn follow(
        &mut self,
        fonts: &mut Fonts,
        field: &mut Field<'_>,
        (typed, drags, (is_whole, is_held)): (Option<&[Event]>, &[Drag], (bool, bool)),
        (copy, is_mac): (&mut dyn FnMut(String), bool),
    ) -> Edited {
        if self.style != field.style {
            let text = std::mem::take(&mut self.text);
            self.editor = Editor::new(fonts, &text, &field.style);
            (self.style, self.text) = (field.style.clone(), text);
        }
        if self.text != *field.text {
            self.editor.set_text(fonts, field.text);
        }
        self.rect = field.rect;
        self.inner = text_place(field.rect, field.style.line, field.lines);
        self.editor.wrap(fonts, self.inner().width());
        self.center(field);
        for drag in drags {
            self.drag(fonts, *drag);
        }
        if is_whole {
            self.editor.select_all(fonts);
        }
        let stood = self.editor.selection().1;
        let mut is_refused = false;
        for event in typed.unwrap_or_default() {
            match event {
                _ if is_held && Self::writes(event, field.lines) => {
                    // An input method also says that its state is another, by no text, and nobody typed that.
                    is_refused |= !Self::is_empty(event);
                }
                Event::Text(text) => {
                    let text = fit(text, field.lines);
                    self.editor.insert(fonts, &text);
                }
                Event::Key(press) if !press.composed && !self.editor.is_composing() => {
                    self.key(fonts, press, field.lines, is_mac);
                }
                Event::Own(own) => match own.get() {
                    Some(Edit::Compose(text)) => self.editor.compose(fonts, text, None),
                    Some(Edit::Erase { back, word }) => self.editor.erase(fonts, *back, *word),
                    Some(Edit::Command(_)) if self.editor.is_composing() => {}
                    Some(Edit::Command('x')) if is_held => {
                        is_refused = true;
                        self.command(fonts, 'c', copy);
                    }
                    Some(Edit::Command(letter)) => self.command(fonts, *letter, copy),
                    None => {}
                },
                _ => {}
            }
        }
        let has_caret_moved = self.editor.selection().1 != stood;
        if typed.is_none() && self.editor.is_composing() {
            // The keyboard has left. What was typed stays, as it looks.
            self.editor.accept(fonts);
        }
        self.inner = text_place(field.rect, field.style.line, field.lines);
        self.editor.wrap(fonts, self.inner().width());
        self.center(field);
        self.show_caret(field.lines.then_some(field.style.line));
        self.text = self.editor.text();
        let is_changed = is_refused || self.text != *field.text;
        field.text.clone_from(&self.text);
        Edited {
            is_changed,
            has_caret_moved,
        }
    }

    /// Whether an event would change the text, a cut apart, which copies as well.
    fn writes(event: &Event, has_lines: bool) -> bool {
        match event {
            Event::Text(_) => true,
            Event::Key(press) => has_lines && press.key == Key::Enter && press.modifiers.shift,
            Event::Own(own) => matches!(own.get(), Some(Edit::Compose(_) | Edit::Erase { .. })),
            _ => false,
        }
    }

    /// Whether an event types no text at all.
    fn is_empty(event: &Event) -> bool {
        match event {
            Event::Text(text) => text.is_empty(),
            Event::Own(own) => matches!(own.get(), Some(Edit::Compose(text)) if text.is_empty()),
            _ => false,
        }
    }

    /// Moves where the text shows to the middle of its field, where it is to stand there and has room.
    fn center(&mut self, field: &Field<'_>) {
        if field.is_centered && !field.lines {
            let lines = self.editor.lines();
            let ends = lines.iter().filter_map(|it| it.stops.last());
            let wide = ends.map(|(_, x)| *x).fold(0.0, f32::max);
            self.inner.left += ((self.inner.width() - wide) / 2.0).max(0.0);
        }
    }

    /// Where the text shows.
    pub fn inner(&self) -> Rect {
        self.inner
    }

    /// Where the text's top left corner is in the window.
    pub fn origin(&self) -> Point {
        self.inner().corner().moved(0.0, -self.scroll)
    }

    pub fn editor(&self) -> &Editor {
        &self.editor
    }

    /// Scrolls as little as shows the caret, and by whole lines this high where there are several.
    fn show_caret(&mut self, line: Option<f32>) {
        let Some(caret) = self.editor.caret() else {
            return;
        };
        let lowest = caret.bottom - self.inner().height();
        let lowest = match line {
            Some(line) => (lowest / line - 0.01).ceil() * line,
            None => lowest,
        };
        // A field that has grown since has room for what it scrolled past.
        let end = self.editor.lines().last().map_or(0.0, |line| line.bottom);
        let most = (end - self.inner().height()).max(lowest).max(0.0);
        self.scroll = self.scroll.max(lowest).min(caret.top).min(most).max(0.0);
    }

    fn drag(&mut self, fonts: &mut Fonts, drag: Drag) {
        let origin = self.origin();
        let from_text = |at: Point| at.moved(-origin.x, -origin.y);
        match drag {
            // The text under composition is the input method's to change.
            _ if self.editor.is_composing() => {}
            Drag::Began {
                at, shift, count, ..
            } => {
                self.editor.press(fonts, from_text(at), count, shift);
            }
            Drag::Moved(at) => self.editor.drag(fonts, from_text(at)),
            Drag::Ended(_) => {}
        }
    }

    /// Selects everything, or puts what is selected on the clipboard, and with a cut takes it out.
    fn command(&mut self, fonts: &mut Fonts, letter: char, copy: &mut dyn FnMut(String)) {
        if letter == 'a' {
            self.editor.select_all(fonts);
        } else if let Some(text) = self.editor.selected() {
            copy(text.to_owned());
            if letter == 'x' {
                self.editor.erase(fonts, true, false);
            }
        }
    }

    /// Does what a key asks.
    fn key(&mut self, fonts: &mut Fonts, press: &Press, has_lines: bool, is_mac: bool) {
        let held = press.modifiers;
        let by_word = if is_mac { held.alt } else { held.control };
        let to_end = is_mac && held.control;
        let step = match press.key {
            Key::Enter => {
                if held.shift && !held.control && !held.alt && !held.meta && has_lines {
                    self.editor.insert(fonts, "\n");
                }
                return;
            }
            Key::Left if to_end => Step::LineStart,
            Key::Right if to_end => Step::LineEnd,
            Key::Up if to_end => Step::Start,
            Key::Down if to_end => Step::End,
            Key::Left if by_word => Step::WordLeft,
            Key::Right if by_word => Step::WordRight,
            Key::Home if by_word => Step::Start,
            Key::End if by_word => Step::End,
            Key::Left => Step::Left,
            Key::Right => Step::Right,
            Key::Up => Step::Up,
            Key::Down => Step::Down,
            Key::Home => Step::LineStart,
            Key::End => Step::LineEnd,
            _ => return,
        };
        self.editor.step(fonts, step, held.shift);
    }

    /// Tells of the field, and of each line in it.
    pub fn tell(&self, node: NodeId, told: &aria::Node, nodes: &mut Vec<(NodeId, Node)>) {
        let mut own = Node::default();
        describe(&mut own, told);
        let (text, lines) = (self.editor.shown(), self.editor.lines());
        own.set_value(text);
        own.set_bounds(bounds(self.rect));
        let line_id = |line: usize| accesskit_id(node_id(&(node.0, "line", line)));
        own.set_children((0..lines.len()).map(line_id).collect::<Vec<_>>());
        let position = |offset: usize| {
            let starts = |line: &Line| line.stops.first().is_some_and(|stop| stop.0 <= offset);
            let line = lines.iter().rposition(starts).unwrap_or(0);
            let before = |stop: &&(usize, f32)| stop.0 < offset;
            let stops = lines.get(line)?.stops.iter();
            Some(TextPosition {
                node: line_id(line),
                character_index: stops.filter(before).count(),
            })
        };
        let (anchor, focus) = self.editor.selection();
        if let (Some(anchor), Some(focus)) = (position(anchor), position(focus)) {
            own.set_text_selection(Selected { anchor, focus });
        }
        nodes.push((node, own));
        for (index, line) in lines.iter().enumerate() {
            nodes.push((line_id(index), run(text, line, self.origin())));
        }
    }
}

/// A line of text as accessibility tools read it.
fn run(text: &str, line: &Line, origin: Point) -> Node {
    let mut run = Node::new(Role::TextRun);
    let start = line.stops.first().map_or((0, 0.0), |stop| *stop);
    let end = line.stops.last().map_or(start, |stop| *stop);
    let to = end.0 + usize::from(line.hard);
    run.set_value(text.get(start.0..to).unwrap_or_default());
    let rect = Rect::new(start.1, line.top, end.1, line.bottom);
    run.set_bounds(bounds(rect.moved(origin.x, origin.y)));
    let mut letters: Vec<(usize, f32, f32)> = line
        .stops
        .windows(2)
        .map(|ends| {
            (
                ends[1].0 - ends[0].0,
                ends[0].1 - start.1,
                ends[1].1 - ends[0].1,
            )
        })
        .collect();
    if line.hard {
        letters.push((1, end.1 - start.1, 0.0));
    }
    // A letter may be no longer than a byte counts.
    let length = |it: &(usize, f32, f32)| u8::try_from(it.0).unwrap_or(u8::MAX);
    run.set_character_lengths(letters.iter().map(length).collect::<Vec<_>>());
    run.set_character_positions(letters.iter().map(|it| it.1).collect::<Vec<_>>());
    run.set_character_widths(letters.iter().map(|it| it.2).collect::<Vec<_>>());
    run
}

/// Text as a field takes it.
fn fit(text: &str, has_lines: bool) -> String {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    if has_lines {
        text
    } else {
        text.trim_end_matches('\n').replace('\n', " ")
    }
}
