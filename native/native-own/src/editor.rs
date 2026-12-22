//! Text a person edits: a caret, a selection, and text under composition.

use crate::text::{self, Fonts};
use native_toolkit::{Color, Line, Point, Rect, Style, caret_after, taken_back};
use parley::{BoundingBox, Layout, PlainEditor, PlainEditorDriver};
use std::num::NonZeroUsize;
use unicode_segmentation::UnicodeSegmentation;

/// Where the caret goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// One letter left.
    Left,
    /// One letter right.
    Right,
    /// One word left.
    WordLeft,
    /// One word right.
    WordRight,
    /// One line up.
    Up,
    /// One line down.
    Down,
    /// The start of the line.
    LineStart,
    /// The end of the line.
    LineEnd,
    /// The start of the text.
    Start,
    /// The end of the text.
    End,
}

/// Editable text in one style, laid out for a width.
pub struct Editor {
    editor: PlainEditor<Color>,
    width: Option<f32>,
}

impl Editor {
    /// Text to edit, with the caret at its end.
    pub fn new(fonts: &mut Fonts, text: &str, style: &Style) -> Self {
        let mut editor = PlainEditor::new(style.size);
        for property in fonts.properties(style) {
            editor.edit_styles().insert(property);
        }
        editor.set_text(text);
        let mut editor = Self {
            editor,
            width: None,
        };
        editor.drive(fonts).move_to_text_end();
        editor
    }

    fn drive<'a>(&'a mut self, fonts: &'a mut Fonts) -> PlainEditorDriver<'a, Color> {
        self.editor.driver(&mut fonts.fonts, &mut fonts.layouts)
    }

    /// Breaks the text into lines no wider than this.
    pub fn wrap(&mut self, fonts: &mut Fonts, width: f32) {
        let width = width.max(1.0);
        if self.width != Some(width) {
            self.width = Some(width);
            self.editor.set_width(self.width);
        }
        self.drive(fonts).refresh_layout();
    }

    /// The text, without what is still being composed.
    pub fn text(&self) -> String {
        self.editor.text().chars().collect()
    }

    /// The text as it looks, with what is still being composed.
    pub fn shown(&self) -> &str {
        self.editor.raw_text()
    }

    /// The selected text, if there is any.
    pub fn selected(&self) -> Option<&str> {
        self.editor.selected_text().filter(|text| !text.is_empty())
    }

    /// The selection as offsets into [`Self::shown`]: where it began, and where the caret is.
    pub fn selection(&self) -> (usize, usize) {
        let selection = self.editor.raw_selection();
        (selection.anchor().index(), selection.focus().index())
    }

    /// Whether an input method has text under composition.
    pub fn is_composing(&self) -> bool {
        self.editor.is_composing()
    }

    /// Replaces everything, and puts the caret [where it goes then](caret_after).
    pub fn set_text(&mut self, fonts: &mut Fonts, text: &str) {
        let (from, at) = self.selection();
        let (from, at) = if self.is_composing() {
            (text.len(), text.len())
        } else {
            let was = self.shown();
            (caret_after(was, text, from), caret_after(was, text, at))
        };
        self.editor.set_text(text);
        self.drive(fonts).select_byte_range(from, at);
    }

    /// Types text in place of the selection.
    pub fn insert(&mut self, fonts: &mut Fonts, text: &str) {
        self.drive(fonts).insert_or_replace_selection(text);
    }

    /// Deletes the selection, or else the letter or word before or after the caret.
    pub fn erase(&mut self, fonts: &mut Fonts, backward: bool, word: bool) {
        let (from, at) = self.selection();
        let (before, after) = self.shown().split_at_checked(at).unwrap_or_default();
        let length = if backward {
            before.graphemes(true).next_back().map_or(0, taken_back)
        } else {
            after.graphemes(true).next().map_or(0, str::len)
        };
        let mut driver = self.drive(fonts);
        match (backward, word) {
            (true, true) => driver.backdelete_word(),
            (false, true) => driver.delete_word(),
            _ if from != at => driver.delete_selection(),
            _ => {
                let Some(length) = NonZeroUsize::new(length) else {
                    return;
                };
                if backward {
                    driver.delete_bytes_before_selection(length);
                } else {
                    driver.delete_bytes_after_selection(length);
                }
            }
        }
    }

    /// Moves the caret, or with `extend` the selection's end.
    pub fn step(&mut self, fonts: &mut Fonts, step: Step, extend: bool) {
        let mut driver = self.drive(fonts);
        match (step, extend) {
            (Step::Left, false) => driver.move_left(),
            (Step::Left, true) => driver.select_left(),
            (Step::Right, false) => driver.move_right(),
            (Step::Right, true) => driver.select_right(),
            (Step::WordLeft, false) => driver.move_word_left(),
            (Step::WordLeft, true) => driver.select_word_left(),
            (Step::WordRight, false) => driver.move_word_right(),
            (Step::WordRight, true) => driver.select_word_right(),
            (Step::Up, false) => driver.move_up(),
            (Step::Up, true) => driver.select_up(),
            (Step::Down, false) => driver.move_down(),
            (Step::Down, true) => driver.select_down(),
            (Step::LineStart, false) => driver.move_to_line_start(),
            (Step::LineStart, true) => driver.select_to_line_start(),
            (Step::LineEnd, false) => driver.move_to_line_end(),
            (Step::LineEnd, true) => driver.select_to_line_end(),
            (Step::Start, false) => driver.move_to_text_start(),
            (Step::Start, true) => driver.select_to_text_start(),
            (Step::End, false) => driver.move_to_text_end(),
            (Step::End, true) => driver.select_to_text_end(),
        }
    }

    /// Selects everything.
    pub fn select_all(&mut self, fonts: &mut Fonts) {
        self.drive(fonts).select_all();
    }

    /// Answers a press of the pointer: the caret goes there, two presses select the word, and three
    /// the line.
    pub fn press(&mut self, fonts: &mut Fonts, point: Point, presses: u32, extend: bool) {
        let Point { x, y } = point;
        let mut driver = self.drive(fonts);
        match presses {
            2 => driver.select_word_at_point(x, y),
            3.. => driver.select_hard_line_at_point(x, y),
            _ if extend => driver.shift_click_extension(x, y),
            _ => driver.move_to_point(x, y),
        }
    }

    /// Takes the selection's end to a point.
    pub fn drag(&mut self, fonts: &mut Fonts, point: Point) {
        self.drive(fonts)
            .extend_selection_to_point(point.x, point.y);
    }

    /// Shows text under composition at the caret, in place of what was there. Empty text ends it.
    pub fn compose(&mut self, fonts: &mut Fonts, text: &str, cursor: Option<(usize, usize)>) {
        let mut driver = self.drive(fonts);
        if text.is_empty() {
            driver.clear_compose();
        } else {
            let cursor = cursor.filter(|(start, end)| {
                text.is_char_boundary(*start) && text.is_char_boundary(*end)
            });
            driver.set_compose(text, cursor);
        }
    }

    /// Keeps the text under composition as typed, with the caret at its end.
    pub fn accept(&mut self, fonts: &mut Fonts) {
        if let Some(range) = self.editor.raw_compose().clone() {
            let mut driver = self.drive(fonts);
            driver.finish_compose();
            driver.move_to_byte(range.end);
        }
    }

    /// Where the caret is, unless the input method hides it.
    pub fn caret(&self) -> Option<Rect> {
        self.editor.cursor_geometry(1.5).map(rect)
    }

    /// The rectangles that show what is selected.
    pub fn highlight(&self) -> Vec<Rect> {
        let mut rects = Vec::new();
        self.editor
            .selection_geometry_with(|found, _| rects.push(rect(found)));
        rects
    }

    /// The text as it's laid out.
    pub fn layout(&self) -> Option<&Layout<Color>> {
        self.editor.try_layout()
    }

    /// Its lines, from the top.
    pub fn lines(&self) -> Vec<Line> {
        self.layout()
            .map_or_else(Vec::new, |layout| text::lines(layout, self.shown()))
    }
}

fn rect(found: BoundingBox) -> Rect {
    Rect::new(
        found.x0 as f32,
        found.y0 as f32,
        found.x1 as f32,
        found.y1 as f32,
    )
}
