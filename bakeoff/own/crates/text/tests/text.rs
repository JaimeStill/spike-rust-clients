//! What any text engine must do for the components.

use imaging::Painter;
use imaging::record::{Command, Draw, Scene};
use kurbo::Point;
use own_text::{Editor, Fonts, Ink, Paragraph, Step, Style};

const STYLE: Style = Style::new(16.0, Ink(0));

fn fonts() -> Fonts {
    Fonts::new(
        include_bytes!("../../../app/fonts/inter/Inter.ttf"),
        include_bytes!("../../../app/fonts/jetbrains-mono/JetBrainsMono.ttf"),
    )
}

fn paragraph(text: &str) -> Paragraph {
    Paragraph::new(&mut fonts(), text, &STYLE, &[])
}

#[test]
fn wrapping_fits_the_width_and_keeps_every_letter() {
    let text = "Records shall be retained in a form that permits their reproduction.";
    let mut paragraph = paragraph(text);
    assert_eq!(paragraph.lines().len(), 1);
    paragraph.wrap(200.0);
    let lines = paragraph.lines();
    assert!(lines.len() > 2);
    assert!(paragraph.size().width <= 200.0);
    let joined: String = lines.iter().map(|line| &text[line.range.clone()]).collect();
    assert_eq!(joined, text);
    paragraph.wrap(10_000.0);
    assert_eq!(paragraph.lines().len(), 1);
}

#[test]
fn a_word_longer_than_the_width_is_broken() {
    let mut paragraph = paragraph(&"long".repeat(40));
    paragraph.wrap(100.0);
    assert!(paragraph.size().width <= 100.0);
    assert!(paragraph.narrowest() > 100.0);
}

#[test]
fn a_point_finds_the_nearest_place_between_letters() {
    let text = "Müller, 東京倉庫";
    let paragraph = paragraph(text);
    let line = &paragraph.lines()[0];
    for (range, rect) in &line.clusters {
        let middle = rect.center();
        let near = |dx| paragraph.offset_at(Point::new(middle.x + dx, middle.y));
        assert_eq!(near(-1.0), range.start);
        assert_eq!(near(1.0), range.end);
    }
    assert_eq!(paragraph.offset_at(Point::new(-50.0, -50.0)), 0);
    assert_eq!(paragraph.offset_at(Point::new(9000.0, 9000.0)), text.len());
}

#[test]
fn a_highlight_covers_the_letters_of_its_range_alone() {
    let text = "counted from the date of delivery, and not from the date of invoice";
    let mut paragraph = paragraph(text);
    paragraph.wrap(150.0);
    let range = 8..text.len() - 8;
    let rects = paragraph.highlight(range.clone());
    for (letters, rect) in paragraph.lines().iter().flat_map(|line| &line.clusters) {
        let covered = rects.iter().any(|found| found.contains(rect.center()));
        assert_eq!(covered, range.contains(&letters.start), "{letters:?}");
    }
    assert!(paragraph.highlight(5..5).is_empty());
}

#[test]
fn empty_text_takes_up_one_line() {
    assert_eq!(paragraph("").size().height, paragraph("x").size().height);
}

#[test]
fn a_span_changes_the_letters_it_covers() {
    let mut fonts = fonts();
    let bold = Style {
        weight: 700.0,
        ..STYLE
    };
    let plain = Paragraph::new(&mut fonts, "the minimum period", &STYLE, &[]);
    let spanned = Paragraph::new(&mut fonts, "the minimum period", &STYLE, &[(4..11, bold)]);
    assert!(spanned.widest() > plain.widest());
    assert_eq!(spanned.size().height, plain.size().height);
}

#[test]
fn typing_replaces_the_selection() {
    let mut fonts = fonts();
    let mut editor = Editor::new(&mut fonts, "one two", &STYLE);
    editor.step(&mut fonts, Step::WordLeft, true);
    assert_eq!(editor.selected(), Some("two"));
    editor.insert(&mut fonts, "three\nfour");
    assert_eq!(editor.text(), "one three\nfour");
    assert_eq!(editor.lines().len(), 2);
    editor.erase(&mut fonts, true, true);
    assert_eq!(editor.text(), "one three\n");
}

#[test]
fn composed_text_shows_and_is_not_yet_text() {
    let mut fonts = fonts();
    let mut editor = Editor::new(&mut fonts, "ab", &STYLE);
    editor.step(&mut fonts, Step::Left, false);
    editor.compose(&mut fonts, "ni hao", Some((6, 6)));
    assert!(editor.is_composing());
    assert_eq!((editor.text().as_str(), editor.shown()), ("ab", "ani haob"));
    editor.compose(&mut fonts, "", None);
    assert_eq!((editor.is_composing(), editor.shown()), (false, "ab"));
    editor.insert(&mut fonts, "你好");
    assert_eq!(editor.text(), "a你好b");
}

#[test]
fn the_caret_follows_steps_between_lines() {
    let mut fonts = fonts();
    let mut editor = Editor::new(&mut fonts, "first\nsecond", &STYLE);
    let below = editor.caret().unwrap();
    editor.step(&mut fonts, Step::Up, false);
    assert!(editor.caret().unwrap().y0 < below.y0);
    editor.step(&mut fonts, Step::Start, true);
    assert_eq!(editor.selected(), Some("first"));
}

#[test]
fn presses_select_a_letter_s_place_a_word_and_a_line() {
    let mut fonts = fonts();
    let mut editor = Editor::new(&mut fonts, "one two\nthree", &STYLE);
    let point = editor.lines()[0].clusters[5].1.center();
    editor.press(&mut fonts, point, 1, false);
    assert_eq!(editor.selected(), None);
    editor.press(&mut fonts, point, 2, false);
    assert_eq!(editor.selected().map(str::trim), Some("two"));
    editor.press(&mut fonts, point, 3, false);
    assert_eq!(editor.selected().map(str::trim), Some("one two"));
}

/// How many of the painted glyphs stand for a letter that the font lacks.
fn missing(paint: impl FnOnce(&mut Painter<'_, Scene>)) -> usize {
    let mut scene = Scene::new();
    paint(&mut Painter::new(&mut scene));
    let mut missing = 0;
    for command in scene.commands() {
        if let Command::Draw(id) = command
            && let Draw::GlyphRun(run) = scene.draw_op(*id)
        {
            missing += run.glyphs.iter().filter(|glyph| glyph.id == 0).count();
        }
    }
    missing
}

#[test]
fn a_tab_is_a_wide_gap_and_never_a_box() {
    let text = "Carrier\t7 years\n\tindented";
    let color = |_| peniko::Color::BLACK;
    let read = paragraph(text);
    let line = &read.lines()[0];
    let gap = line.clusters.iter().find(|(range, _)| range.start == 7);
    assert!(gap.is_some_and(|(_, rect)| rect.width() > 12.0));
    assert_eq!(
        missing(|painter| read.paint(painter, Point::ZERO, &color)),
        0
    );

    let mut fonts = fonts();
    let mut editor = Editor::new(&mut fonts, text, &STYLE);
    editor.wrap(&mut fonts, 400.0);
    assert_eq!(
        missing(|painter| editor.paint(painter, Point::ZERO, &color)),
        0
    );
    assert_eq!(editor.text(), text);
}
