//! The parser: `comrak`.

use crate::Align;
use crate::builder::{Builder, Rooted};
use crate::highlight::{Cache, Highlighter};
use crate::text::{Link, Look};
use comrak::nodes::{LineColumn, ListType, Node, NodeValue, TableAlignment};
use comrak::{Arena, Options, parse_document};

/// Parses Markdown that starts at `base` in its document.
pub fn parse(
    source: &str,
    base: usize,
    highlighter: &Highlighter,
    cache: &mut Cache,
) -> Vec<Rooted> {
    let mut options = Options::default();
    options.extension.table = true;
    options.extension.strikethrough = true;
    options.extension.tasklist = true;
    let starts = source.match_indices('\n').map(|(index, _)| index + 1);
    let mut walk = Walk {
        source,
        base,
        lines: std::iter::once(0).chain(starts).collect(),
        build: Builder::new(source, base, highlighter, cache),
    };
    let arena = Arena::new();
    for block in parse_document(&arena, source, &options).children() {
        let start = walk.offset(block.data().sourcepos.start);
        walk.build.root(base + start);
        walk.visit(block);
    }
    walk.build.close_paragraph();
    walk.build.finish()
}

struct Walk<'a> {
    source: &'a str,
    base: usize,
    /// Where each line starts.
    lines: Vec<usize>,
    build: Builder<'a>,
}

impl Walk<'_> {
    /// Turns a line and a column, both from 1, into an offset.
    fn offset(&self, at: LineColumn) -> usize {
        let line = self.lines.get(at.line.saturating_sub(1));
        let line = line.copied().unwrap_or(self.source.len());
        (line + at.column.saturating_sub(1)).min(self.source.len())
    }

    fn visit<'n>(&mut self, node: Node<'n>) {
        let data = node.data();
        let start = self.offset(data.sourcepos.start);
        let at = self.base + start;
        match &data.value {
            NodeValue::Paragraph => {
                if !in_tight_item(node) {
                    self.build.open_text(at);
                }
                self.inside(node);
                self.build.close_paragraph();
            }
            NodeValue::Heading(heading) => {
                self.build.open_text(at);
                self.inside(node);
                self.build.close_heading(heading.level);
            }
            NodeValue::CodeBlock(code) => {
                let first = data.sourcepos.start.line + usize::from(code.fenced);
                self.build.open_text(at);
                self.lines_of(&code.literal, first);
                let language = code.info.split_whitespace().next();
                self.build.close_code(language.unwrap_or_default());
            }
            NodeValue::HtmlBlock(html) => {
                self.build.open_text(at);
                self.lines_of(&html.literal, data.sourcepos.start.line);
                self.build.close_paragraph();
            }
            NodeValue::BlockQuote => {
                self.build.open_quote();
                self.inside(node);
                self.build.close_quote();
            }
            NodeValue::List(list) => {
                let first = (list.list_type == ListType::Ordered).then_some(list.start as u64);
                self.build.open_list(first);
                self.inside(node);
                self.build.close_list();
            }
            NodeValue::Item(_) | NodeValue::TaskItem(_) => {
                self.build.open_item(at);
                if let NodeValue::TaskItem(task) = &data.value {
                    let mark = self.offset(task.symbol_sourcepos.start).saturating_sub(1);
                    self.build.tick(task.symbol.is_some(), self.base + mark);
                }
                self.inside(node);
                let end = self.offset(data.sourcepos.end);
                self.build.close_item(self.base + end);
            }
            NodeValue::Table(table) => {
                self.inside(node);
                let columns = table.alignments.iter().copied().map(align);
                self.build.close_table(columns.collect());
            }
            NodeValue::TableRow(_) => {
                self.build.open_row();
                self.inside(node);
            }
            NodeValue::TableCell => {
                self.build.open_text(at);
                self.inside(node);
                self.build.close_cell();
            }
            NodeValue::ThematicBreak(_) => self.build.rule(),
            NodeValue::Text(text) => {
                let end = self.offset(data.sourcepos.end) + 1;
                self.letters(text, start, end);
            }
            NodeValue::HtmlInline(text) => self.letters(text, start, start + text.len()),
            NodeValue::Code(code) => {
                let before = self.source[start..].find(&code.literal).unwrap_or(0);
                let look = self.build.look.clone();
                self.build.look.code = true;
                let from = start + before;
                self.letters(&code.literal, from, from + code.literal.len());
                self.build.look = look;
            }
            NodeValue::SoftBreak => self.build.letters(" ", at, false),
            NodeValue::LineBreak => self.build.letters("\n", at, false),
            NodeValue::Emph(_) => self.marked(node, |look| look.emphasis = true),
            NodeValue::Strong(_) => self.marked(node, |look| look.strong = true),
            NodeValue::Strikethrough(_) => self.marked(node, |look| look.strike = true),
            NodeValue::Link(link) => {
                let link = Link {
                    target: link.url.as_str().into(),
                    source: at,
                };
                self.marked(node, |look| look.link = Some(link));
            }
            _ => self.inside(node),
        }
    }

    fn inside<'n>(&mut self, node: Node<'n>) {
        for child in node.children() {
            self.visit(child);
        }
    }

    fn marked<'n>(&mut self, node: Node<'n>, change: impl FnOnce(&mut Look)) {
        let before = self.build.look.clone();
        change(&mut self.build.look);
        self.inside(node);
        self.build.look = before;
    }

    /// Adds whole lines of the source, without the indent that the parser took off.
    fn lines_of(&mut self, text: &str, first: usize) {
        for (index, line) in text.split_inclusive('\n').enumerate() {
            let start = self.offset(LineColumn::from((first + index, 1)));
            let end = self.source[start..]
                .find('\n')
                .map_or(self.source.len(), |length| start + length + 1);
            let found = self.source[start..end].rfind(line.trim_end_matches('\n'));
            let at = self.base + start + found.unwrap_or(0);
            self.build.letters(line, at, found.is_some());
        }
    }

    /// Adds text that the source holds between two offsets, where an escape or an entity may stand
    /// for a letter.
    fn letters(&mut self, text: &str, start: usize, end: usize) {
        let source = &self.source[start..end.clamp(start, self.source.len())];
        if source.starts_with(text) {
            self.build.letters(text, self.base + start, true);
            return;
        }
        let mut at = 0;
        for letter in text.chars() {
            let rest = &source[at..];
            let escaped = rest.starts_with('\\') && rest[1..].starts_with(letter);
            at += usize::from(escaped);
            let place = self.base + start + at;
            let mut buffer = [0; 4];
            let letters = letter.encode_utf8(&mut buffer);
            if source[at..].starts_with(letter) && !is_entity(&source[at..], letter) {
                self.build.letters(letters, place, true);
                at += letter.len_utf8();
            } else {
                self.build.letters(letters, place, false);
                at += source[at..].find(';').map_or(0, |length| length + 1);
            }
        }
    }
}

/// Whether what looks like an ampersand begins an entity that stands for one.
fn is_entity(source: &str, letter: char) -> bool {
    letter == '&' && source.starts_with("&amp;")
}

fn in_tight_item(node: Node<'_>) -> bool {
    let item = node.parent().filter(|item| {
        let value = &item.data().value;
        matches!(value, NodeValue::Item(_) | NodeValue::TaskItem(_))
    });
    let list = item.and_then(|item| item.parent());
    list.is_some_and(|list| matches!(&list.data().value, NodeValue::List(list) if list.tight))
}

fn align(alignment: TableAlignment) -> Align {
    match alignment {
        TableAlignment::None | TableAlignment::Left => Align::Left,
        TableAlignment::Center => Align::Center,
        TableAlignment::Right => Align::Right,
    }
}
