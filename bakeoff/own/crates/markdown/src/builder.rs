//! Puts blocks together from what a parser reports, whichever parser that is.

use crate::highlight::{Cache, Highlighter};
use crate::text::{Look, Text};
use crate::{Align, Block, Kind};

/// A block, and where the outermost list, quote, or block around it starts in the source.
pub type Rooted = (usize, Block);

/// The blocks so far, and what is open.
pub struct Builder<'a> {
    source: &'a str,
    base: usize,
    highlighter: &'a Highlighter,
    cache: &'a mut Cache,
    blocks: Vec<Rooted>,
    root: usize,
    lists: Vec<List>,
    quotes: usize,
    marker: Option<Text>,
    text: Option<Text>,
    /// How the letters that follow look.
    pub look: Look,
    rows: Vec<Vec<Text>>,
}

struct List {
    next: Option<u64>,
    tight: bool,
    items: usize,
}

impl<'a> Builder<'a> {
    /// Starts on a source that itself starts at `base` in its document.
    pub fn new(
        source: &'a str,
        base: usize,
        highlighter: &'a Highlighter,
        cache: &'a mut Cache,
    ) -> Self {
        Self {
            source,
            base,
            highlighter,
            cache,
            blocks: Vec::new(),
            root: 0,
            lists: Vec::new(),
            quotes: 0,
            marker: None,
            text: None,
            look: Look::default(),
            rows: Vec::new(),
        }
    }

    pub fn finish(self) -> Vec<Rooted> {
        self.blocks
    }

    /// Says where an outermost block starts.
    pub fn root(&mut self, source: usize) {
        self.root = source;
    }

    pub fn open_list(&mut self, first: Option<u64>) {
        self.close_paragraph();
        self.lists.push(List {
            next: first,
            tight: false,
            items: 0,
        });
    }

    pub fn close_list(&mut self) {
        self.lists.pop();
    }

    pub fn open_item(&mut self, source: usize) {
        let mut marker = Text::at(source);
        if let Some(list) = self.lists.last_mut() {
            list.items += 1;
            let look = Look::default();
            if let Some(number) = &mut list.next {
                let text = format!("{number}.");
                let exact = self.source[source - self.base..].starts_with(&text);
                marker.push(&text, source, exact, &look);
                *number += 1;
            } else {
                marker.push("•", source, false, &look);
            }
        }
        self.marker = Some(marker);
    }

    /// Turns the item's bullet into a box, ticked or not.
    pub fn tick(&mut self, ticked: bool, source: usize) {
        let mut marker = Text::at(source);
        marker.push(
            if ticked { "☑" } else { "☐" },
            source,
            false,
            &Look::default(),
        );
        self.marker = Some(marker);
    }

    pub fn close_item(&mut self, source: usize) {
        self.close_paragraph();
        if self.marker.is_some() {
            self.add(Kind::Paragraph(Text::at(source)), true);
        }
    }

    pub fn open_quote(&mut self) {
        self.close_paragraph();
        self.quotes += 1;
    }

    pub fn close_quote(&mut self) {
        self.close_paragraph();
        self.quotes -= 1;
    }

    /// Starts text of any kind. The close that follows says which.
    pub fn open_text(&mut self, source: usize) {
        self.close_paragraph();
        self.text = Some(Text::at(source));
    }

    /// Adds letters. Outside any text, as in a tight list, they start a paragraph.
    pub fn letters(&mut self, letters: &str, source: usize, exact: bool) {
        let look = self.look.clone();
        if self.text.is_none()
            && let Some(list) = self.lists.last_mut()
        {
            list.tight = true;
        }
        self.text
            .get_or_insert_with(|| Text::at(source))
            .push(letters, source, exact, &look);
    }

    pub fn close_paragraph(&mut self) {
        if let Some(text) = self.text.take() {
            let tight = self.lists.last().is_some_and(|list| list.tight);
            self.add(Kind::Paragraph(text), tight);
        }
    }

    pub fn close_heading(&mut self, level: u8) {
        if let Some(text) = self.text.take() {
            self.add(Kind::Heading(level, text), false);
        }
    }

    pub fn close_code(&mut self, language: &str) {
        if let Some(text) = self.text.take() {
            let spans = self.highlighter.spans(self.cache, language, text.as_str());
            let mut lines = text.into_lines();
            for (line, spans) in lines.iter_mut().zip(spans) {
                for (range, token) in spans {
                    let look = Look {
                        token: Some(token),
                        ..Look::default()
                    };
                    line.mark(range.start..range.end.min(line.as_str().len()), &look);
                }
            }
            let language = language.to_owned();
            self.add(Kind::Code { language, lines }, false);
        }
    }

    pub fn open_row(&mut self) {
        self.close_paragraph();
        self.rows.push(Vec::new());
    }

    pub fn close_cell(&mut self) {
        if let (Some(text), Some(row)) = (self.text.take(), self.rows.last_mut()) {
            row.push(text);
        }
    }

    pub fn close_table(&mut self, columns: Vec<Align>) {
        let rows = std::mem::take(&mut self.rows);
        self.add(Kind::Table { columns, rows }, false);
    }

    pub fn rule(&mut self) {
        self.close_paragraph();
        self.add(Kind::Rule, false);
    }

    fn add(&mut self, kind: Kind, tight: bool) {
        let first = self.lists.len() == 1 && self.lists[0].items == 1 && self.marker.is_some();
        self.blocks.push((
            self.root,
            Block {
                kind,
                marker: self.marker.take(),
                depth: self.lists.len(),
                quotes: self.quotes,
                close: tight && !first,
            },
        ));
    }
}
