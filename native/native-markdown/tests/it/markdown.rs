//! What any Markdown parser must do for the answer.
#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use native_markdown::{Align, Block, Document, Kind, Look, Text};

const ANSWER: &str = include_str!("../../../../bakeoff/fixture/answer.md");

/// What the fixture leaves out.
const REST: &str = "Title\n=====\n\nOne \\* two &amp; three  \nbroken, ~~struck~~ and \
    **bold *both* bold**.\n\n- loose\n\n  second paragraph\n\n- [x] done\n- [ ] not yet\n\n\
    > quoted `code`\n> over lines\n>\n> - a list in it\n\n    indented code\n\n***\n\n\
    | a | b |\n|:-:|--:|\n| `x` | |\n\n<b>raw</b> html\n\n```rust\nfn main() {\n    // note\n\
    }\n```\n\nlast [words](to:here)";

fn whole(source: &str) -> Document {
    let mut document = Document::default();
    document.push(source);
    document
}

fn blocks(source: &str) -> Vec<Block> {
    whole(source).blocks().to_vec()
}

fn look<'a>(text: &'a Text, letters: &str) -> &'a Look {
    let at = text.as_str().find(letters).unwrap();
    let found = text.spans().iter().find(|(range, _)| range.contains(&at));
    &found.unwrap_or_else(|| panic!("'{letters}' is plain")).1
}

#[test]
fn the_fixture_has_every_block() {
    let blocks = blocks(ANSWER);
    let kinds: Vec<_> = blocks
        .iter()
        .map(|block| match &block.kind {
            Kind::Heading(level, _) => format!("h{level}"),
            Kind::Paragraph(_) => format!("p{}{}", block.depth, block.quotes),
            Kind::Code { language, lines } => format!("{language} {}", lines.len()),
            Kind::Table { rows, columns, .. } => format!("table {}x{}", rows.len(), columns.len()),
            Kind::Image { .. } => "image".to_owned(),
            Kind::Lines(lines) => format!("lines {}", lines.len()),
            Kind::Title(_) | Kind::Rule => "rule".to_owned(),
        })
        .collect();
    let expected = [
        "h1",
        "p00",
        "h2",
        "p10",
        "p10",
        "p20",
        "p20",
        "p10",
        "table 4x3",
        "p01",
        "p00",
        "sql 4",
        "p00",
    ];
    assert_eq!(kinds, expected);
    let markers: Vec<_> = blocks
        .iter()
        .filter_map(|block| block.marker.as_ref().map(Text::as_str))
        .collect();
    assert_eq!(markers, ["1.", "2.", "•", "•", "3."]);
    let close: Vec<_> = blocks.iter().map(|block| block.close).collect();
    assert_eq!(&close[3..8], [false, true, true, true, true]);
}

#[test]
fn letters_keep_their_looks() {
    let blocks = blocks(ANSWER);
    let Kind::Paragraph(first) = &blocks[1].kind else {
        panic!()
    };
    assert!(look(first, "minimum").strong);
    assert!(look(first, "when it").emphasis);
    let Kind::Paragraph(returns) = &blocks[6].kind else {
        panic!()
    };
    assert!(look(returns, "section 4.2").code);
    let Kind::Paragraph(last) = &blocks[12].kind else {
        panic!()
    };
    let link = look(last, "the carrier agreement").link.as_ref().unwrap();
    assert_eq!(link.target.as_ref(), "/doc/carrier");
}

#[test]
fn the_rest_of_markdown_is_read() {
    let blocks = blocks(REST);
    let texts: Vec<&str> = blocks
        .iter()
        .flat_map(Block::texts)
        .map(Text::as_str)
        .collect();
    let expected = [
        "Title",
        "One * two & three\nbroken, struck and bold both bold.",
        "•",
        "loose",
        "second paragraph",
        "☑",
        "done",
        "☐",
        "not yet",
        "quoted code over lines",
        "•",
        "a list in it",
        "indented code",
        "a",
        "b",
        "x",
        "",
        "<b>raw</b> html",
        "fn main() {",
        "    // note",
        "}",
        "last words",
    ];
    assert_eq!(texts, expected);
    let Kind::Table { columns, .. } = &blocks[10].kind else {
        panic!("{:?}", blocks[10].kind)
    };
    assert_eq!(columns, &[Align::Center, Align::Right]);
}

#[test]
fn a_block_of_html_ends_with_its_last_letter() {
    let source = "<div>\n<b>raw</b>\n</div>\n\nafter";
    let blocks = blocks(source);
    let texts: Vec<_> = blocks
        .iter()
        .flat_map(Block::texts)
        .map(Text::as_str)
        .collect();
    assert_eq!(texts, ["<div>\n<b>raw</b>\n</div>", "after"]);
}

#[test]
fn text_that_arrives_in_pieces_reads_as_it_does_whole() {
    let links = "See [one] and [two].\n\npast\n\n[one]: to:one\n\nmore\n\n[two]: to:two\n\nend";
    let twice = "[one] here\n\n[one]: to:first\n\nmore [One][]\n\n[one]: to:second\n\n[a][ ONE ]\n";
    let code =
        "```py\nrow[1]: int\n```\n\n[row[1]: x\n\n![a *b*](pic) and ![c](pic)\n\n![d](pic)\n\nend";
    for source in [ANSWER, REST, links, twice, code] {
        for size in [1, 3, 12, 50] {
            let mut document = Document::default();
            let mut arrived = String::new();
            let letters: Vec<char> = source.chars().collect();
            for piece in letters.chunks(size) {
                let before = document.blocks().to_vec();
                let piece: String = piece.iter().collect();
                arrived.push_str(&piece);
                let changed = document.push(&piece).from;
                assert_eq!(document.blocks(), whole(&arrived).blocks(), "{arrived}");
                assert_eq!(before[..changed], document.blocks()[..changed]);
                let (old, new) = (before.get(changed), document.blocks().get(changed));
                assert!(old.is_none() || old != new, "{arrived}");
            }
        }
    }
}

#[test]
fn every_offset_has_a_place_that_leads_back() {
    for source in [ANSWER, REST] {
        let document = whole(source);
        let mut last = None;
        for text in document.blocks().iter().flat_map(Block::texts) {
            for (offset, _) in text
                .as_str()
                .char_indices()
                .chain([(text.as_str().len(), ' ')])
            {
                let place = text.place(offset);
                assert_eq!(text.offset(place), offset, "{offset} in {text:?}");
                assert!(last <= Some(place), "{offset} in {text:?}");
                last = Some(place);
            }
        }
    }
}

#[test]
fn a_place_names_the_same_letter_after_more_arrives() {
    let cases = [
        ("the **min", "min", "imum period** differs"),
        (
            "| Contract | Period",
            "Period",
            " |\n|---|---|\n| Carrier | 7 |",
        ),
        ("see [the car", "car", "rier](/doc/carrier)"),
        ("a `SEL", "SEL", "ECT` b"),
        ("Words\n-", "ords", "--\n\nmore"),
    ];
    for (start, letters, rest) in cases {
        let mut document = Document::default();
        let find = |document: &Document, letters: &str| {
            let texts = document.blocks().iter().flat_map(Block::texts);
            let found = texts
                .filter_map(|text| text.as_str().find(letters).map(|at| text.place(at)))
                .next();
            found.unwrap_or_else(|| panic!("no '{letters}'"))
        };
        document.push(start);
        let before = find(&document, letters);
        document.push(rest);
        let text = document
            .blocks()
            .iter()
            .flat_map(Block::texts)
            .find(|text| text.as_str().contains(letters))
            .unwrap();
        let offset = text.offset(before);
        assert!(
            text.as_str()[offset..].starts_with(letters),
            "{start}{rest}"
        );
    }
}

#[test]
fn an_image_that_stands_alone_is_a_block_of_its_own() {
    let blocks = blocks("![a *red* door](pic.png)\n\nsee ![it](pic.png)\n\n- ![](pic.png)");
    let Kind::Image { target, words } = &blocks[0].kind else {
        panic!("{:?}", blocks[0].kind)
    };
    assert_eq!((target.as_ref(), words.as_str()), ("pic.png", "a red door"));
    assert!(matches!(&blocks[1].kind, Kind::Paragraph(text) if text.as_str() == "see it"));
    assert!(matches!(&blocks[2].kind, Kind::Image { .. }));
}

/// Pieces of Markdown put together at random, each as likely to be cut short by the next.
#[test]
fn random_markdown_reads_the_same_in_pieces() {
    const PARTS: [&str; 24] = [
        "# ",
        "\n",
        "\n\n",
        "- ",
        "1. ",
        "> ",
        "    ",
        "```\n",
        "~~~py\n",
        "| a | b |\n",
        "|---|---|\n",
        "*",
        "**",
        "`",
        "[one]",
        "[one]: to:one\n",
        "[Two]: <x> \"t\"\n",
        "[words](to:it)",
        "![p](q)",
        "word ",
        "<b>",
        "---\n",
        "&amp;",
        "東京 ",
    ];
    let mut state = 0x5eed_u64;
    let mut below = |limit: usize| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state % limit as u64) as usize
    };
    for _ in 0..4000 {
        let mut document = Document::default();
        let mut arrived = String::new();
        for _ in 0..below(40) {
            let part = PARTS[below(PARTS.len())];
            arrived.push_str(part);
            document.push(part);
            assert_eq!(document.blocks(), whole(&arrived).blocks(), "{arrived:?}");
        }
    }
}
