//! Markdown parsed into the blocks the answer shows.

use std::ops::Range;

use pulldown_cmark::{CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd};

/// How a run of text looks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Style {
    /// Heavier.
    pub strong: bool,
    /// Slanted.
    pub emphasis: bool,
    /// Monospaced.
    pub code: bool,
    /// Struck through.
    pub struck: bool,
}

/// Text with the runs that style it, and the links in it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Text {
    /// The words, without any markup.
    pub plain: String,
    /// Styled runs, which cover all of it in order.
    pub runs: Vec<(Range<usize>, Style)>,
    /// Links, as byte ranges with their targets.
    pub links: Vec<(Range<usize>, String)>,
}

impl Text {
    fn push(&mut self, words: &str, style: Style) {
        let start = self.plain.len();
        self.plain.push_str(words);
        self.runs.push((start..self.plain.len(), style));
    }
}

/// One block of an answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Block {
    /// A heading, and its level from 1.
    Heading(u8, Text),
    /// A paragraph.
    Paragraph(Text),
    /// A list item: how deep it is, its marker, and its text.
    Item(usize, String, Text),
    /// A quoted paragraph.
    Quote(Text),
    /// Code, unstyled.
    Code(String),
    /// A table: its rows, the header first.
    Table(Vec<Vec<Text>>),
    /// A line across.
    Rule,
}

/// Parses Markdown that may stop anywhere, as it does while an answer arrives.
pub fn parse(source: &str) -> Vec<Block> {
    let mut reader = Reader::default();
    let options = Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH;
    for event in Parser::new_ext(source, options) {
        reader.read(event);
    }
    reader.blocks
}

#[derive(Default)]
struct Reader {
    blocks: Vec<Block>,
    text: Text,
    style: Style,
    link: Option<(usize, String)>,
    lists: Vec<Option<u64>>,
    marker: Option<String>,
    quotes: usize,
    table: Vec<Vec<Text>>,
    code: Option<String>,
}

impl Reader {
    fn read(&mut self, event: Event<'_>) {
        match event {
            Event::Start(tag) => self.start(tag),
            Event::End(tag) => self.end(tag),
            Event::Text(words) => match &mut self.code {
                Some(code) => code.push_str(&words),
                None => self.text.push(&words, self.style),
            },
            Event::Code(words) => self.text.push(
                &words,
                Style {
                    code: true,
                    ..self.style
                },
            ),
            Event::Html(words) | Event::InlineHtml(words) => self.text.push(&words, self.style),
            Event::SoftBreak => self.text.push(" ", self.style),
            Event::HardBreak => self.text.push("\n", self.style),
            Event::Rule => self.blocks.push(Block::Rule),
            _ => {}
        }
    }

    fn start(&mut self, tag: Tag<'_>) {
        match tag {
            Tag::Strong => self.style.strong = true,
            Tag::Emphasis => self.style.emphasis = true,
            Tag::Strikethrough => self.style.struck = true,
            Tag::Link { dest_url, .. } => {
                self.link = Some((self.text.plain.len(), dest_url.into_string()));
            }
            Tag::BlockQuote(_) => self.quotes += 1,
            Tag::List(first) => {
                self.flush();
                self.lists.push(first);
            }
            Tag::Item => {
                self.marker = Some(match self.lists.last_mut() {
                    Some(Some(number)) => {
                        *number += 1;
                        format!("{}.", *number - 1)
                    }
                    _ => "•".to_owned(),
                });
            }
            Tag::CodeBlock(CodeBlockKind::Fenced(_) | CodeBlockKind::Indented) => {
                self.flush();
                self.code = Some(String::new());
            }
            Tag::TableHead | Tag::TableRow => self.table.push(Vec::new()),
            _ => {}
        }
    }

    fn end(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Strong => self.style.strong = false,
            TagEnd::Emphasis => self.style.emphasis = false,
            TagEnd::Strikethrough => self.style.struck = false,
            TagEnd::Link => {
                if let Some((start, target)) = self.link.take() {
                    self.text.links.push((start..self.text.plain.len(), target));
                }
            }
            TagEnd::Heading(level) => {
                let text = std::mem::take(&mut self.text);
                self.blocks.push(Block::Heading(rank(level), text));
            }
            TagEnd::BlockQuote(_) => {
                self.flush();
                self.quotes -= 1;
            }
            TagEnd::List(_) => {
                self.lists.pop();
            }
            TagEnd::Paragraph | TagEnd::Item | TagEnd::HtmlBlock => self.flush(),
            TagEnd::CodeBlock => {
                let code = self.code.take().unwrap_or_default();
                self.blocks.push(Block::Code(code.trim_end().to_owned()));
            }
            TagEnd::TableCell => {
                let text = std::mem::take(&mut self.text);
                if let Some(row) = self.table.last_mut() {
                    row.push(text);
                }
            }
            TagEnd::Table => {
                let rows = std::mem::take(&mut self.table);
                self.blocks.push(Block::Table(rows));
            }
            _ => {}
        }
    }

    fn flush(&mut self) {
        let marker = self.marker.take();
        if self.text.plain.is_empty() && marker.is_none() {
            return;
        }
        let text = std::mem::take(&mut self.text);
        self.blocks.push(if let Some(marker) = marker {
            Block::Item(self.lists.len().saturating_sub(1), marker, text)
        } else if self.quotes > 0 {
            Block::Quote(text)
        } else {
            Block::Paragraph(text)
        });
    }
}

const fn rank(level: HeadingLevel) -> u8 {
    match level {
        HeadingLevel::H1 => 1,
        HeadingLevel::H2 => 2,
        HeadingLevel::H3 => 3,
        HeadingLevel::H4 => 4,
        HeadingLevel::H5 => 5,
        HeadingLevel::H6 => 6,
    }
}
