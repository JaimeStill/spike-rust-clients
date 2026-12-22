//! What a backend promises of its own, kept with a form of a field and a button.

use super::{Driver, Ink, Keys, Open, Watched, fields_take_text, settle};
use crate::{
    App, Backend, Color, Control, Family, Field, FillRule, Generic, Job, Laid, Page, Paint, Path,
    Point, Rect, Segment, Shape, Stroke, Style, Ui, Weight,
};
use native_controls::{Key, Kind, Modifiers};
use std::rc::Rc;
use std::time::Duration;

/// A field and a button, to keep [`keep_backend`] with.
#[derive(Default)]
pub struct Form {
    /// What is in the field.
    pub draft: String,
    /// What was sent, each time.
    pub sent: Vec<String>,
    /// Whether the field isn't there now.
    hides: bool,
    /// What is said to the backend in each frame.
    say: Option<fn(&mut dyn Backend)>,
    /// What is laid out twice in each frame, and what came of it each time.
    long: Option<Job>,
    laid: Vec<Rc<Laid>>,
}

const DRAFT: u8 = 0;
const SEND: u8 = 1;
const FIELD: Rect = Rect::new(10.0, 60.0, 300.0, 160.0);
const INK: Style = Style {
    size: 15.0,
    line: 22.0,
    color: Color::new(0, 0, 0),
    family: Family::Generic(Generic::SansSerif),
    weight: Weight::NORMAL,
    italic: false,
    underline: false,
    strikethrough: false,
};

/// What a person can do in a [`Form`].
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    /// The field says this now.
    Write(String),
    /// Send it.
    Send,
}

impl App for Form {
    type Id = u8;
    type Command = Act;

    fn page(&self) -> Page<'_, u8, Act> {
        let mut page = Page::default();
        let (submit, urgent) = (Act::Send, Act::Send);
        if !self.hides {
            page.add(DRAFT, Control::new("Draft", Kind::Area { submit, urgent }));
        }
        page.add(SEND, Control::button("Send", Act::Send));
        page.write = Some(|_, text| Some(Act::Write(text)));
        page
    }

    fn run(&mut self, act: Act, _backend: &mut dyn Backend) {
        match act {
            Act::Write(text) => self.draft = text,
            Act::Send => self.sent.push(std::mem::take(&mut self.draft)),
        }
    }

    fn show(&mut self, ui: &mut Ui<'_, u8>) {
        let window = ui.window();
        ui.backend.fill(window, 0.0, Color::new(255, 255, 255));
        ui.place(&SEND, Rect::new(10.0, 10.0, 90.0, 40.0));
        let field = Field {
            name: "Draft",
            text: &mut self.draft.clone(),
            rect: FIELD,
            style: INK,
            marks: (Color::new(200, 200, 255), INK.color),
            lines: true,
        };
        if !self.hides {
            ui.edit(&DRAFT, field);
        }
        if let Some(say) = self.say {
            say(ui.backend);
        }
        if let Some(job) = &self.long {
            for _ in 0..2 {
                self.laid.push(ui.backend.lay(job.clone()));
            }
        }
    }
}

/// Keeps every rule that a backend has to fill and [`keep`](super::keep) doesn't see, or panics. The two together are all
/// that a backend promises.
///
/// # Panics
///
/// At the first rule that is broken.
pub fn keep_backend<D: Driver<Form>>() {
    let app = |_| Form::default();
    let width = 400.0;
    fields_take_text::<D, _>(&Open { app: &app, width });
    text_comes_in_order::<D>();
    the_same_text_is_laid_out_once::<D>();
    keys_work_in_a_field::<D>();
    a_field_that_opens_anew_starts_at_its_end::<D>();
    a_field_shows_its_text::<D>();
    what_is_asked_for_comes_out::<D>();
    lines_break_between_words::<D>();
    styles_come_out::<D>();
    paths_come_out::<D>();
}

/// Opens the form with the focus on the field.
fn form<D: Driver<Form>>(long: Option<Job>) -> D {
    let form = Form {
        long,
        ..Form::default()
    };
    let mut window = D::open((400.0, 300.0), Watched::new(form));
    settle(&mut window);
    window
}

/// Everything that was typed before a key is in the field when it's heard, and nothing after it, however much
/// comes at once.
fn text_comes_in_order<D: Driver<Form>>() {
    let shift = Modifiers {
        shift: true,
        ..Modifiers::NONE
    };
    let check = |window: &D, sent: &[&str], draft: &str, what: &str| {
        let form = &window.app().app;
        assert!(
            form.sent == sent && form.draft == draft,
            "text: {what} sent {:?} and left {:?}, not {sent:?} and {draft:?}",
            form.sent,
            form.draft
        );
    };
    let mut window = form::<D>(None);
    window.text("one");
    window.text(" two");
    window.key(Key::Enter, Modifiers::NONE, true);
    window.key(Key::Enter, Modifiers::NONE, false);
    window.text("three");
    settle(&mut window);
    check(&window, &["one two"], "three", "letters around Enter");

    let mut window = form::<D>(None);
    window.compose("\u{6771}\u{4eac}");
    settle(&mut window);
    check(&window, &[], "\u{6771}\u{4eac}", "composed text");

    let mut window = form::<D>(None);
    window.text("one");
    window.key(Key::Enter, shift, true);
    window.key(Key::Enter, shift, false);
    window.text("two");
    settle(&mut window);
    check(&window, &[], "one\ntwo", "Shift and Enter");

    let mut window = form::<D>(None);
    window.text("one");
    window.tab(false);
    window.text("two");
    window.tab(true);
    window.text("three");
    settle(&mut window);
    settle(&mut window);
    check(&window, &[], "onethree", "letters around Tab");
}

/// A component asks for its texts in every frame, and each is laid out once, within a frame and from one to the next.
fn the_same_text_is_laid_out_once<D: Driver<Form>>() {
    let mut job = Job::new("a word or so ".repeat(40), INK);
    job.width = 300.0;
    let mut window = form::<D>(Some(job));
    // What was laid out while the fonts were still to come may be another.
    window.app_mut().app.laid.clear();
    for _ in 0..3 {
        window.frame();
    }
    let laid = &window.app().app.laid;
    let again = laid.windows(2).filter(|two| !D::is_kept(&two[0], &two[1]));
    let (count, again) = (laid.len(), again.count());
    assert!(
        (count, again) == (6, 0),
        "text: asked for {count} times, it was laid out again {again} times"
    );
}

const SHIFT: Modifiers = Modifiers {
    shift: true,
    ..Modifiers::NONE
};

/// Each key that moves the caret or selects does what it says.
fn keys_work_in_a_field<D: Driver<Form>>() {
    use Key::{Char, Down, End, Home, Left, Right, Up};
    const NONE: Modifiers = Modifiers::NONE;
    let Keys {
        word,
        command,
        start,
        end,
        line,
    } = Keys::of(D::MAC);
    // The bar is typed after the keys, and stands where the caret was.
    let cases: [(&[(Key, Modifiers)], &str); 14] = [
        (&[], "one two\none two\none two|"),
        (&[(Left, NONE)], "one two\none two\none tw|o"),
        (
            &[(Left, NONE), (Left, NONE), (Right, NONE)],
            "one two\none two\none tw|o",
        ),
        (&[(Home, NONE)], "one two\none two\n|one two"),
        (&[(Home, NONE), (End, NONE)], "one two\none two\none two|"),
        (&[(Up, NONE)], "one two\none two|\none two"),
        (
            &[(Up, NONE), (Up, NONE), (Down, NONE)],
            "one two\none two|\none two",
        ),
        (&[line], "one two\none two\n|one two"),
        (&[(Left, word)], "one two\none two\none |two"),
        (&[(Home, NONE), (Right, word)], "one two\none two\none| two"),
        (&[start], "|one two\none two\none two"),
        (&[start, end], "one two\none two\none two|"),
        (&[(Home, SHIFT)], "one two\none two\n|"),
        (&[(Char('a'), command)], "|"),
    ];
    for (keys, due) in cases {
        let mut window = form::<D>(None);
        window.text("one two\none two\none two");
        settle(&mut window);
        for (key, modifiers) in keys {
            window.press(*key, *modifiers);
        }
        window.text("|");
        settle(&mut window);
        let draft = &window.app().app.draft;
        assert!(draft == due, "keys: {keys:?} left {draft:?}, not {due:?}");
    }
    for (back, word, due) in [
        (true, false, "one tw"),
        (true, true, "one "),
        (false, false, "ne two"),
        // Systems differ in whether the space after it goes too.
        (false, true, "two"),
    ] {
        let mut window = form::<D>(None);
        window.text("one two");
        settle(&mut window);
        if !back {
            window.press(Home, NONE);
        }
        window.erase(back, word);
        settle(&mut window);
        let draft = window.app().app.draft.trim_start();
        let what = if back { "Backspace" } else { "Delete" };
        assert!(
            draft == due,
            "keys: {what}, by the word: {word}, left {draft:?}, not {due:?}"
        );
    }
    for (letter, left) in [('c', "one two"), ('x', "")] {
        let mut window = form::<D>(None);
        window.text("one two");
        settle(&mut window);
        window.press(Char('a'), command);
        window.press(Char(letter), command);
        let (copied, draft) = (window.copied(), &window.app().app.draft);
        assert!(
            copied.as_deref() == Some("one two") && draft == left,
            "keys: {letter} copied {copied:?} and left {draft:?}"
        );
    }
}

/// What is shown under the name of a field that was there before is another field.
fn a_field_that_opens_anew_starts_at_its_end<D: Driver<Form>>() {
    // It may hold the very same text.
    for text in ["another", "one two"] {
        let mut window = form::<D>(None);
        window.text("one two");
        settle(&mut window);
        window.press(Key::Home, Modifiers::NONE);
        window.press(Key::Right, SHIFT);
        window.app_mut().app.hides = true;
        settle(&mut window);
        let form = &mut window.app_mut().app;
        (form.hides, form.draft) = (false, text.to_owned());
        settle(&mut window);
        window.app_mut().goes = Some(DRAFT);
        settle(&mut window);
        window.text("|");
        settle(&mut window);
        let (draft, due) = (&window.app().app.draft, format!("{text}|"));
        assert!(*draft == due, "keys: it left {draft:?}, not {due:?}");
    }
}

/// What is typed is painted inside the field, with the caret after it.
fn a_field_shows_its_text<D: Driver<Form>>() {
    let mut window = form::<D>(None);
    window.text("typed");
    settle(&mut window);
    let screen = window.screen();
    let mut letters: Vec<Point> = Vec::new();
    for out in &screen {
        if let Ink::Letters(some) = &out.what
            && out.clip.cut(&FIELD) == out.clip
        {
            letters.extend(some.all.iter().map(|(_, at)| at));
        }
    }
    letters.sort_by(|a, b| a.x.total_cmp(&b.x));
    let are_in = letters.iter().all(|at| FIELD.contains(*at));
    assert!(
        letters.len() == 5 && are_in,
        "screen: five letters in the field came out at {letters:?}"
    );
    let caret = |window: &D| {
        let screen = window.screen();
        let mut fills = screen.iter().filter_map(|out| match out.what {
            Ink::Fill(rect, color) if color == INK.color && rect.width() < 4.0 => Some(rect),
            _ => None,
        });
        fills.find(|rect| FIELD.contains(rect.center()))
    };
    let after = caret(&window);
    let is_after = after.is_some_and(|it| it.left > letters[4].x && it.left < letters[4].x + 16.0);
    assert!(
        is_after,
        "screen: the caret after {letters:?} is at {after:?}"
    );
    window.press(Key::Home, Modifiers::NONE);
    let before = caret(&window);
    let is_before = before.is_some_and(|it| (it.center().x - letters[0].x).abs() < 3.0);
    assert!(
        is_before,
        "screen: the caret before {letters:?} is at {before:?}"
    );
}

/// The clipboard, the next frame, the pointer's shape, and the window's end are asked of the system.
fn what_is_asked_for_comes_out<D: Driver<Form>>() {
    let said = |say: fn(&mut dyn Backend)| {
        let mut window = form::<D>(None);
        window.rest();
        window.copied();
        window.app_mut().app.say = Some(say);
        window.frame();
        window
    };
    let mut window = said(|backend| backend.copy("a word".to_owned()));
    let copied = window.copied();
    assert!(
        copied.as_deref() == Some("a word"),
        "clipboard: it has {copied:?}"
    );
    assert!(!window.is_closed(), "close: nothing asked for it");
    let wakes = window.wakes();
    assert!(
        wakes.is_none(),
        "wake: nothing asked for one after {wakes:?}"
    );
    let wakes = said(|backend| backend.wake()).wakes();
    assert!(wakes == Some(Duration::ZERO), "wake: at once is {wakes:?}");
    let wakes = said(|backend| {
        backend.wake_after(Duration::from_secs(2));
        backend.wake_after(Duration::from_secs(9));
    });
    let wakes = wakes.wakes();
    let around = Duration::from_secs(1)..=Duration::from_secs(2);
    assert!(
        wakes.is_some_and(|wakes| around.contains(&wakes)),
        "wake: the first of 2 and 9 seconds is {wakes:?}"
    );
    let shape = said(|backend| backend.point(Shape::Hand)).shape();
    assert!(shape == Some(Shape::Hand), "pointer: a hand is {shape:?}");
    assert!(
        said(|backend| backend.close()).is_closed(),
        "close: it goes on"
    );
}

/// A line breaks between two words, where the next has no room, as CSS breaks it: the space between them hangs, whether
/// it has room or not. A word breaks only where it alone is wider than its line.
fn lines_break_between_words<D: Driver<Form>>() {
    const TEXT: &str = "Text size of the keyboard shortcuts, one by one";
    let mut window = form::<D>(None);
    window.app_mut().app.say = Some(|backend| {
        let mut wide = |text: &str| backend.lay(Job::new(text, INK)).width;
        let ends = |from: usize| {
            let after = TEXT.get(from..).unwrap_or_default();
            after.find(' ').map_or(TEXT.len(), |it| from + it)
        };
        // As wide as each word, and as each run of words from the first: where a space has no room.
        let words = TEXT.split(' ').map(&mut wide).collect::<Vec<_>>();
        let runs = TEXT.match_indices(' ').map(|(at, _)| wide(&TEXT[..at]));
        let widths = words.iter().copied().chain(runs.collect::<Vec<_>>());
        for width in widths.map(|it| it.ceil() + 1.0) {
            let mut job = Job::new(TEXT, INK);
            job.width = width;
            let laid = backend.lay(job);
            let starts = laid.lines().iter().filter_map(|it| it.stops.first());
            let starts: Vec<usize> = starts.map(|it| it.0).collect();
            // The space that hangs keeps its width, so that a selection that ends before it isn't one that ends after it.
            for line in laid.lines() {
                let is_apart = |pair: &[(usize, f32)]| pair[1].1 > pair[0].1;
                let stops = &line.stops;
                assert!(
                    stops.windows(2).all(is_apart),
                    "text: a letter of no width in {stops:?}"
                );
            }
            let mut wide = |text: &str| backend.lay(Job::new(text, INK)).width;
            for pair in starts.windows(2) {
                let (from, to) = (pair[0], pair[1]);
                let begins = TEXT[..to].rfind(' ').map_or(0, |it| it + 1);
                let word = &TEXT[begins..ends(begins)];
                let is_whole = begins == to && !word.is_empty();
                assert!(
                    is_whole || wide(word) > width,
                    "text: {word:?} is broken at {to} in {width}, where it has room"
                );
                let more = &TEXT[from..ends(to)];
                assert!(
                    !is_whole || wide(more) > width - 1.0,
                    "text: {more:?} is broken before {word:?} in {width}, where it has room"
                );
            }
        }
    });
    window.frame();
}

/// Letters come out as large, heavy, and slanted as they were asked for, where the backend says they are, also
/// over several lines; boxes and edges too, and no more of any than the clip lets through.
fn styles_come_out<D: Driver<Form>>() {
    let mut window = form::<D>(None);
    window.app_mut().app.say = Some(|backend| {
        let mut job = Job::new("Plain words, ", INK);
        for style in [
            Style {
                weight: Weight::BOLD,
                ..INK
            },
            Style {
                italic: true,
                ..INK
            },
            Style {
                family: Family::Generic(Generic::Monospace),
                ..INK
            },
            // A family the system lacks falls back along the stack.
            Style {
                family: Family::stack(["No Such Family", "monospace"]),
                ..INK
            },
            Style {
                size: 24.0,
                line: 34.0,
                ..INK
            },
            Style {
                color: Color::new(160, 0, 0),
                ..INK
            },
        ] {
            job.push("and some more of them, ", style);
        }
        job.width = 170.0;
        let laid = backend.lay(job);
        let at = Point::new(210.0, 10.0);
        let around = Rect::sized(at, laid.width, laid.height).inset(-4.0, -4.0);
        backend.fill(around, 4.0, Color::new(240, 240, 240));
        backend.edge(around, 4.0, 2.0, INK.color);
        backend.text(at, &laid, None);
        backend.clip(Rect::new(200.0, 20.0, 300.0, 60.0));
        backend.fill(around, 0.0, Color::new(200, 220, 240));
        backend.text(at, &laid, Some(Color::new(0, 0, 160)));
    });
    window.frame();
    super::look(&window, "with every style");
    // A stack is drawn in the first family it names that the backend has: each has the shipped faces.
    window.app_mut().app.say = Some(|backend| {
        let style = Style {
            family: Family::stack(["No Such Family", "Inter", "monospace"]),
            ..INK
        };
        let laid = backend.lay(Job::new("Inter, and not monospace", style));
        backend.text(Point::new(210.0, 10.0), &laid, None);
    });
    window.frame();
    super::look(&window, "with a stack");
    let screen = window.screen();
    let families = screen.iter().filter_map(|out| match &out.what {
        Ink::Letters(letters) if letters.all.iter().any(|(it, _)| *it == Some('I')) => {
            Some(letters.family.clone())
        }
        _ => None,
    });
    let families: Vec<String> = families.collect();
    assert!(
        families.iter().any(|it| it == "Inter"),
        "styles: a stack that names Inter is drawn in {families:?}"
    );
}

/// A square with a square inside it, both wound the same way: a hole by the even-odd rule, filled by the non-zero
/// one.
fn squares(left: f32, top: f32) -> Path {
    let p = |x: f32, y: f32| Point::new(left + x, top + y);
    Path::new()
        .move_to(p(0.0, 0.0))
        .line_to(p(60.0, 0.0))
        .line_to(p(60.0, 60.0))
        .line_to(p(0.0, 60.0))
        .close()
        .move_to(p(15.0, 15.0))
        .line_to(p(45.0, 15.0))
        .line_to(p(45.0, 45.0))
        .line_to(p(15.0, 45.0))
        .close()
}

/// A circle of four cubic curves, as SVG draws one.
fn circle(middle: Point, radius: f32) -> Path {
    let k = radius * 0.552_284_8;
    let (x, y) = (middle.x, middle.y);
    let p = Point::new;
    Path::new()
        .move_to(p(x + radius, y))
        .cubic_to(p(x + radius, y + k), p(x + k, y + radius), p(x, y + radius))
        .cubic_to(p(x - k, y + radius), p(x - radius, y + k), p(x - radius, y))
        .cubic_to(p(x - radius, y - k), p(x - k, y - radius), p(x, y - radius))
        .cubic_to(p(x + k, y - radius), p(x + radius, y - k), p(x + radius, y))
        .close()
}

/// A path is filled by the rule it names, its curves followed, and stroked along its outline, inside the clip: what
/// comes out covers each pixel by as much as the path does. A line is as wide as it says and goes back to its start
/// only where the outline is closed, a hole is as large, and an edge between two pixels shows as half of one.
fn paths_come_out<D: Driver<Form>>() {
    let mut window = form::<D>(None);
    window.app_mut().app.say = Some(|backend| {
        let red = Color::new(170, 20, 20);
        backend.path(&squares(110.0, 180.0), Paint::fill(red, FillRule::NonZero));
        let green = Color::new(20, 120, 40);
        backend.path(
            &squares(180.0, 180.0),
            Paint::fill(green, FillRule::EvenOdd),
        );
        let blue = Color::new(20, 40, 170);
        backend.path(
            &circle(Point::new(285.0, 210.0), 28.0),
            Paint::fill(blue, FillRule::NonZero),
        );
        let triangle = Path::new()
            .move_to(Point::new(330.0, 250.0))
            .line_to(Point::new(390.0, 250.0))
            .line_to(Point::new(360.0, 190.0))
            .close();
        backend.path(&triangle, Paint::stroke(3.0, INK.color));
        // An icon's size: a ring with a line's width between its edges, and a box between pixels.
        let ring = circle(Point::new(120.5, 290.0), 7.5);
        let ring = circle(Point::new(120.5, 290.0), 6.0)
            .segments()
            .iter()
            .fold(ring, |ring, segment| match *segment {
                Segment::Move(at) => ring.move_to(at),
                Segment::Line(at) => ring.line_to(at),
                Segment::Cubic(one, two, to) => ring.cubic_to(one, two, to),
                Segment::Close => ring.close(),
            });
        backend.path(&ring, Paint::fill(red, FillRule::EvenOdd));
        let p = Point::new;
        let between = Path::new()
            .move_to(p(140.5, 280.5))
            .line_to(p(150.5, 280.5))
            .line_to(p(150.5, 290.5))
            .line_to(p(140.5, 290.5))
            .close();
        backend.path(&between, Paint::fill(blue, FillRule::NonZero));
        // Open: a chevron, a line of two places, level and so without a height, and a fill, which closes it.
        let chevron = Path::new()
            .move_to(p(170.0, 280.0))
            .line_to(p(180.0, 292.0))
            .line_to(p(190.0, 280.0));
        backend.path(&chevron, Paint::stroke(3.0, INK.color));
        let level = Path::new()
            .move_to(p(200.0, 285.0))
            .line_to(p(225.0, 285.0));
        backend.path(&level, Paint::stroke(2.0, INK.color));
        backend.path(
            &chevron.placed(1.0, p(65.0, 0.0)),
            Paint::fill(green, FillRule::NonZero),
        );
        // Closed, its line goes on from where it started. The line lies over the fill, and both let through what is
        // behind.
        let closed = chevron.placed(1.0, p(100.0, 0.0)).close();
        let both = Paint {
            stroke: Some(Stroke {
                width: 4.0,
                color: Color::rgba(20, 40, 170, 120),
            }),
            ..Paint::fill(Color::rgba(170, 20, 20, 120), FillRule::NonZero)
        };
        backend.path(&closed.line_to(p(262.0, 292.0)), both);
        // Half of a filled circle is clipped away.
        backend.clip(Rect::new(0.0, 0.0, 400.0, 270.0));
        backend.path(
            &circle(Point::new(40.0, 270.0), 25.0),
            Paint::fill(red, FillRule::EvenOdd),
        );
    });
    window.frame();
    super::look(&window, "with paths");
}
