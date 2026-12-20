//! The parser: `pulldown-cmark`.

use crate::Align;
use crate::builder::{Builder, Rooted};
use crate::highlight::{Cache, Highlighter};
use crate::text::{Link, Look};
use pulldown_cmark::{Alignment, CodeBlockKind, Event, Options, Parser, Tag, TagEnd};
use std::ops::Range;

/// Parses Markdown that starts at `base` in its document.
pub fn parse(
    source: &str,
    base: usize,
    highlighter: &Highlighter,
    cache: &mut Cache,
) -> Vec<Rooted> {
    let options =
        Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS;
    let mut walk = Walk {
        source,
        base,
        build: Builder::new(source, base, highlighter, cache),
        depth: 0,
        looks: Vec::new(),
        language: String::new(),
        columns: Vec::new(),
    };
    for (event, range) in Parser::new_ext(source, options).into_offset_iter() {
        walk.event(event, range);
    }
    walk.build.close_paragraph();
    walk.build.finish()
}

struct Walk<'a> {
    source: &'a str,
    base: usize,
    build: Builder<'a>,
    depth: usize,
    looks: Vec<Look>,
    language: String,
    columns: Vec<Align>,
}

impl Walk<'_> {
    fn event(&mut self, event: Event<'_>, range: Range<usize>) {
        let at = self.base + range.start;
        if self.depth == 0 {
            self.build.root(at);
        }
        match event {
            Event::Start(tag) => {
                self.depth += 1;
                self.start(tag, at);
            }
            Event::End(tag) => {
                self.depth -= 1;
                self.end(tag, self.base + range.end);
            }
            Event::Text(text) | Event::Html(text) | Event::InlineHtml(text) => {
                self.letters(&text, range);
            }
            Event::Code(text) => {
                let look = self.build.look.clone();
                self.build.look.code = true;
                self.letters(&text, range);
                self.build.look = look;
            }
            Event::SoftBreak => self.build.letters(" ", at, false),
            Event::HardBreak => self.build.letters("\n", at, false),
            Event::TaskListMarker(ticked) => self.build.tick(ticked, at),
            Event::Rule => self.build.rule(),
            // None of these comes without its option.
            Event::InlineMath(_) | Event::DisplayMath(_) | Event::FootnoteReference(_) => {}
        }
    }

    /// Adds letters found somewhere in a range of the source: inline code has its quotes around it.
    fn letters(&mut self, letters: &str, range: Range<usize>) {
        let found = self.source[range.clone()].find(letters);
        let at = self.base + range.start + found.unwrap_or(0);
        self.build.letters(letters, at, found.is_some());
    }

    fn start(&mut self, tag: Tag<'_>, at: usize) {
        match tag {
            Tag::Paragraph | Tag::Heading { .. } | Tag::TableCell | Tag::HtmlBlock => {
                self.build.open_text(at);
            }
            Tag::CodeBlock(kind) => {
                self.language = match kind {
                    CodeBlockKind::Fenced(info) => info
                        .split_whitespace()
                        .next()
                        .unwrap_or_default()
                        .to_owned(),
                    CodeBlockKind::Indented => String::new(),
                };
                self.build.open_text(at);
            }
            Tag::BlockQuote(_) => self.build.open_quote(),
            Tag::List(first) => self.build.open_list(first),
            Tag::Item => self.build.open_item(at),
            Tag::Table(columns) => {
                self.columns = columns.into_iter().map(align).collect();
            }
            Tag::TableHead | Tag::TableRow => self.build.open_row(),
            Tag::Emphasis => self.mark(|look| look.emphasis = true),
            Tag::Strong => self.mark(|look| look.strong = true),
            Tag::Strikethrough => self.mark(|look| look.strike = true),
            Tag::Link { dest_url, .. } => self.mark(|look| {
                look.link = Some(Link {
                    target: dest_url.as_ref().into(),
                    source: at,
                });
            }),
            _ => self.mark(|_| {}),
        }
    }

    fn end(&mut self, tag: TagEnd, end: usize) {
        match tag {
            TagEnd::Paragraph | TagEnd::HtmlBlock => self.build.close_paragraph(),
            TagEnd::Heading(level) => self.build.close_heading(level as u8),
            TagEnd::TableCell => self.build.close_cell(),
            TagEnd::CodeBlock => self.build.close_code(&self.language),
            TagEnd::BlockQuote(_) => self.build.close_quote(),
            TagEnd::List(_) => self.build.close_list(),
            TagEnd::Item => self.build.close_item(end),
            TagEnd::Table => self.build.close_table(std::mem::take(&mut self.columns)),
            TagEnd::TableHead | TagEnd::TableRow => {}
            _ => self.build.look = self.looks.pop().unwrap_or_default(),
        }
    }

    fn mark(&mut self, change: impl FnOnce(&mut Look)) {
        self.looks.push(self.build.look.clone());
        change(&mut self.build.look);
    }
}

fn align(alignment: Alignment) -> Align {
    match alignment {
        Alignment::None | Alignment::Left => Align::Left,
        Alignment::Center => Align::Center,
        Alignment::Right => Align::Right,
    }
}
