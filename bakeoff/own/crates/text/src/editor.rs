//! Text a person edits: a caret, a selection, and text under composition.

use crate::{Fonts, Ink, Line, Style, draw, paragraph};
use imaging::{PaintSink, Painter};
use kurbo::{Point, Rect};
use parley::{PlainEditor, PlainEditorDriver};
use peniko::Color;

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
    editor: PlainEditor<Ink>,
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

    fn drive<'a>(&'a mut self, fonts: &'a mut Fonts) -> PlainEditorDriver<'a, Ink> {
        self.editor.driver(&mut fonts.fonts, &mut fonts.layouts)
    }

    /// Breaks the text into lines no wider than this.
    pub fn wrap(&mut self, fonts: &mut Fonts, width: f64) {
        let width = width.max(1.0) as f32;
        if self.width != Some(width) {
            self.width = Some(width);
            self.editor.set_width(self.width);
        }
        self.drive(fonts).refresh_layout();
    }

    /// The height it takes up.
    pub fn height(&self) -> f64 {
        self.editor
            .try_layout()
            .map_or(0.0, |layout| f64::from(layout.height()))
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

    /// Replaces everything, and puts the caret at the end.
    pub fn set_text(&mut self, fonts: &mut Fonts, text: &str) {
        self.editor.set_text(text);
        self.drive(fonts).move_to_text_end();
    }

    /// Types text in place of the selection.
    pub fn insert(&mut self, fonts: &mut Fonts, text: &str) {
        self.drive(fonts).insert_or_replace_selection(text);
    }

    /// Deletes the selection, or else the letter or word before or after the caret.
    pub fn erase(&mut self, fonts: &mut Fonts, backward: bool, word: bool) {
        let mut driver = self.drive(fonts);
        match (backward, word) {
            (true, false) => driver.backdelete(),
            (true, true) => driver.backdelete_word(),
            (false, false) => driver.delete(),
            (false, true) => driver.delete_word(),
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
    pub fn press(&mut self, fonts: &mut Fonts, point: Point, presses: u8, extend: bool) {
        let (x, y) = (point.x as f32, point.y as f32);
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
            .extend_selection_to_point(point.x as f32, point.y as f32);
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
        let caret = self.editor.cursor_geometry(1.5)?;
        Some(Rect::new(caret.x0, caret.y0, caret.x1, caret.y1))
    }

    /// The rectangles that show what is selected.
    pub fn highlight(&self) -> Vec<Rect> {
        self.editor.try_layout().map_or_else(Vec::new, |layout| {
            draw::selection_rects(layout, self.editor.raw_selection())
        })
    }

    /// Its lines, from the top.
    pub fn lines(&self) -> Vec<Line> {
        self.editor.try_layout().map_or_else(Vec::new, |layout| {
            paragraph::lines(layout, self.shown().len())
        })
    }

    /// Paints the text with its top left corner at `origin`.
    pub fn paint<S: PaintSink + ?Sized>(
        &self,
        painter: &mut Painter<'_, S>,
        origin: Point,
        color: &dyn Fn(Ink) -> Color,
    ) {
        if let Some(layout) = self.editor.try_layout() {
            draw::paint(layout, painter, origin, color, &self.tabs());
        }
    }

    /// Where its tabs are. The shaper gives a tab a glyph, the one that stands for a missing letter.
    fn tabs(&self) -> Vec<Rect> {
        if !self.shown().contains('\t') {
            return Vec::new();
        }
        let lines = self.lines().into_iter();
        lines
            .flat_map(|line| line.clusters)
            .filter(|(range, _)| self.shown().get(range.clone()) == Some("\t"))
            .map(|(_, rect)| rect)
            .collect()
    }
}
