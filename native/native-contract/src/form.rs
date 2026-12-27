//! What a backend promises of its own, kept with a form of a field and a button.

use super::{Driver, Ink, Keys, Open, Watched, fields_take_text, settle};
use native_frame::App;
use native_interface::{Control, Key, Kind, Modifiers, node_id};
use native_surface::{
    Backend, Color, Colors, Dialog, Family, Field, FileList, Files, FillRule, Film, Generic, Job,
    Laid, Level, NoFiles, Paint, Path, Picture, Point, Rect, Segment, Shape, Stroke, Style,
    TextAlign, Turn, WebAddress, Weight,
};
use native_view::{Page, Ui};
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;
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
    /// Whether nothing is sent from the field, so that Enter begins a line there.
    sends_nothing: bool,
    /// Why what is in the field was refused.
    fault: Option<&'static str>,
    /// Why the field can't be used.
    refused: Option<&'static str>,
    /// How often the program was told what the field says.
    written: usize,
    /// What of the window the field shows in, where that isn't all of it, and whether it has one line.
    cut: Option<(Rect, bool)>,
    /// What is said to the backend in each frame.
    say: Option<fn(&mut dyn Backend)>,
    picture: Option<Picture>,
    /// What came of files from outside, each time, with the controls they were on.
    came: Vec<(Files, Option<Vec<u8>>)>,
    /// Whether an ask for files waited, as the last frame saw it.
    is_picking: bool,
    is_placing: bool,
    /// Whether a dialog covers the button.
    is_covered: bool,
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
    /// Files came from outside, over these controls.
    Take(Files, Option<Vec<u8>>),
}

impl App for Form {
    type Id = u8;
    type Command = Act;

    fn page(&self) -> Page<'_, u8, Act> {
        let mut page = Page::default();
        let (submit, urgent) = (Act::Send, Act::Send);
        let kind = match self.sends_nothing {
            true => Kind::Lines,
            false => Kind::Area { submit, urgent },
        };
        if !self.hides {
            page.add(
                DRAFT,
                Control {
                    about: self.fault.map(str::to_owned),
                    is_invalid: self.fault.is_some(),
                    refused: self.refused.map(str::to_owned),
                    ..Control::new("Draft", kind)
                },
            );
        }
        if self.is_covered {
            page.cover(Some("Something is asked first".to_owned()));
        }
        page.add(SEND, Control::button("Send", Act::Send));
        page.write = Some(|_, text| Some(Act::Write(text)));
        page.files = Some(|files, on| Some(Act::Take(files.clone(), on.map(<[u8]>::to_vec))));
        page
    }

    fn run(&mut self, act: Act, _backend: &mut dyn Backend) {
        match act {
            Act::Write(text) => {
                self.written += 1;
                self.draft = text;
            }
            Act::Send => self.sent.push(std::mem::take(&mut self.draft)),
            Act::Take(files, on) => self.came.push((files, on)),
        }
    }

    fn show(&mut self, ui: &mut Ui<'_, u8>) {
        let window = ui.window();
        ui.backend.fill(window, 0.0, Color::new(255, 255, 255));
        ui.place(&SEND, Rect::new(10.0, 10.0, 90.0, 40.0));
        let field = Field {
            text: &mut self.draft.clone(),
            rect: FIELD,
            style: INK,
            marks: (Color::new(200, 200, 255), INK.color),
            lines: self.cut.is_none_or(|(_, is_line)| !is_line),
            is_short: false,
        };
        if !self.hides {
            let all = self.cut.map_or(window, |(rect, _)| rect);
            ui.within(all, |ui| ui.edit(&DRAFT, field));
        }
        if let Some(say) = self.say {
            say(ui.backend);
        }
        self.is_picking = ui.backend.is_picking();
        self.is_placing = ui.backend.is_placing();
        if let Some(picture) = &self.picture {
            ui.backend
                .picture(Rect::new(110.0, 180.0, 210.0, 230.0), picture);
            ui.within(Rect::new(0.0, 0.0, 400.0, 270.0), |ui| {
                ui.backend
                    .picture(Rect::new(220.0, 240.0, 320.0, 290.0), picture);
            });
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
    enter_begins_a_line_where_nothing_is_sent::<D>();
    a_field_that_opens_anew_starts_at_its_end::<D>();
    a_text_the_program_changes_leaves_a_person_where_they_type::<D>();
    a_field_shows_its_text::<D>();
    a_field_is_told_as_its_control_says::<D>();
    a_field_that_is_refused_keeps_its_text::<D>();
    what_is_typed_shows_as_it_was_typed::<D>();
    a_field_shows_only_where_what_is_around_it_does::<D>();
    what_is_out_of_view_is_not_on_the_screen::<D>();
    a_field_s_lines_break_between_words::<D>();
    a_caret_goes_by_whole_letters::<D>();
    a_key_takes_what_a_person_means_of_a_letter::<D>();
    what_is_asked_for_comes_out::<D>();
    files_come_in::<D>();
    files_are_asked_for_once::<D>();
    a_place_is_asked_for_by_the_same_dialog::<D>();
    lines_break_between_words::<D>();
    lines_stand_in_the_middle::<D>();
    styles_come_out::<D>();
    paths_come_out::<D>();
    pictures_come_out::<D>();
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

/// The screen has what a person can see and no more: what lies out of its clip or of the window isn't there, whatever a backend
/// hands on, so that no change of it counts as one that a person was left without.
fn what_is_out_of_view_is_not_on_the_screen<D: Driver<Form>>() {
    const OWN: Color = Color::new(1, 2, 3);
    const ALL: Rect = Rect::new(0.0, 0.0, 400.0, 300.0);
    const CUT: Rect = Rect::new(0.0, 170.0, 400.0, 220.0);
    fn three(backend: &mut dyn Backend, clip: Rect, top: f32) {
        backend.clip(clip);
        let place = Rect::sized(Point::new(120.0, top), 60.0, 20.0);
        backend.fill(place, 0.0, OWN);
        backend.edge(place, 0.0, 1.0, OWN);
        let word = backend.lay(Job::new("word".to_owned(), INK));
        backend.text(Point::new(120.0, top), &word, Some(OWN));
    }
    let count = |say: fn(&mut dyn Backend)| {
        let mut window = form::<D>(None);
        window.app_mut().app.say = Some(say);
        settle(&mut window);
        let screen = window.screen().into_iter();
        let own = screen.filter(|it| match &it.what {
            Ink::Fill(_, color) | Ink::Edge(_, _, color) => *color == OWN,
            Ink::Letters(letters) => letters.color == OWN,
            _ => false,
        });
        own.count()
    };
    type Case = (&'static str, usize, fn(&mut dyn Backend));
    let cases: [Case; 4] = [
        ("in view", 3, |it| three(it, ALL, 200.0)),
        ("part of it in view", 3, |it| three(it, CUT, 210.0)),
        ("out of its clip", 0, |it| three(it, CUT, 250.0)),
        ("out of the window", 0, |it| three(it, ALL, 400.0)),
    ];
    for (case, due, say) in cases {
        let shows = count(say);
        assert!(shows == due, "screen: {shows} of 3 are on it, {case}");
    }
}

/// A field that is scrolled part out of view is cut there like all else, its text, caret and marks too.
fn a_field_shows_only_where_what_is_around_it_does<D: Driver<Form>>() {
    for is_line in [false, true] {
        let shown = Rect::new(0.0, 50.0, 400.0, 108.0);
        let mut window = form::<D>(None);
        let app = &mut window.app_mut().app;
        app.draft = "Words that are cut".to_owned();
        app.cut = Some((shown, is_line));
        settle(&mut window);
        // The button has no words here, so all letters are the field's.
        let screen = window.screen().into_iter();
        let letters = screen.filter(|it| matches!(it.what, Ink::Letters(_)));
        let clips: Vec<Rect> = letters.map(|it| it.clip).collect();
        assert!(!clips.is_empty(), "field: its text isn't drawn");
        for clip in clips {
            assert!(
                clip.top >= shown.top && clip.bottom <= shown.bottom,
                "field: its text shows in {clip:?}, and what is around it in {shown:?}"
            );
        }
    }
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

/// Enter is text in a field of several lines from which nothing is sent, also held down, and what was selected goes. The one
/// that an input method used is that method's.
fn enter_begins_a_line_where_nothing_is_sent<D: Driver<Form>>() {
    let due = "one\ntwo\n\nthree";
    for sends_nothing in [true, false] {
        let mut window = form::<D>(None);
        window.app_mut().app.sends_nothing = sends_nothing;
        window.frame();
        window.text("one");
        window.press(Key::Enter, Modifiers::NONE);
        window.text("two");
        for _ in 0..2 {
            window.key(Key::Enter, Modifiers::NONE, true);
        }
        window.key(Key::Enter, Modifiers::NONE, false);
        window.text("three");
        settle(&mut window);
        let app = &window.app().app;
        if sends_nothing {
            assert!(app.draft == due, "lines: Enter left {:?}", app.draft);
            assert!(app.sent.is_empty(), "lines: Enter sent {:?}", app.sent);
            window.select_all();
            window.press(Key::Enter, Modifiers::NONE);
            settle(&mut window);
            let draft = &window.app().app.draft;
            assert!(draft == "\n", "lines: over all of it, {draft:?}");
        } else {
            assert!(
                app.sent.first().is_some_and(|it| it == "one"),
                "{:?}",
                app.sent
            );
        }
    }
}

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

/// What the program gives back is followed by what is typed next. Where it puts it before what a person has typed, or takes
/// it from there again, they go on where they were.
fn a_text_the_program_changes_leaves_a_person_where_they_type<D: Driver<Form>>() {
    // What was typed, how often Left was pressed then, what the program makes of it, and where the bar goes.
    let cases = [
        ("", 0, "hello", "hello|"),
        ("ab", 0, "one\n\nab", "one\n\nab|"),
        ("ab", 1, "\u{65e5}\n\nab", "\u{65e5}\n\na|b"),
        ("ab", 1, "other", "other|"),
        ("one ab", 1, "ab", "a|b"),
        ("ab", 2, "", "|"),
    ];
    for (typed, left, given, due) in cases {
        let mut window = form::<D>(None);
        window.text(typed);
        settle(&mut window);
        for _ in 0..left {
            window.press(Key::Left, Modifiers::NONE);
        }
        settle(&mut window);
        window.app_mut().app.draft = given.to_owned();
        settle(&mut window);
        window.text("|");
        settle(&mut window);
        let draft = &window.app().app.draft;
        assert!(draft == due, "keys: it left {draft:?}, not {due:?}");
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

/// A tool hears of a field all that its control says, as of any other control: its name and what it is, why what is in it
/// was refused, and why it can't be used. The letters in it are the backend's to add.
fn a_field_is_told_as_its_control_says<D: Driver<Form>>() {
    let mut window = form::<D>(None);
    for (fault, refused) in [
        (None, None),
        (Some("Too long"), None),
        (None, Some("Nothing is read yet")),
        (Some("Too long"), Some("Nothing is read yet")),
        (None, None),
    ] {
        let app = &mut window.app_mut().app;
        (app.fault, app.refused) = (fault, refused);
        window.text("a");
        settle(&mut window);
        let page = window.app().app.page();
        let control = page.find(&DRAFT).unwrap_or_else(|| panic!("no field"));
        let said = control.node();
        window.told(|heard| {
            let node = heard.nodes.get(&node_id(&DRAFT));
            let node = node.unwrap_or_else(|| panic!("a tool isn't told of the field"));
            assert_eq!(node.description, said.description, "its description");
            assert_eq!((node.role, &node.label), (said.role, &said.label));
            let how = (node.disabled, node.invalid);
            assert_eq!(how, (said.disabled, said.invalid), "{fault:?} {refused:?}");
        });
    }
}

/// Whatever a person types in a field that can't be used, it is never in it, not for one frame: a letter, a paste, what is
/// taken out or composed, a new line, and a cut, which only copies. The program is asked each time, to say why not. What
/// was selected stays so.
fn a_field_that_is_refused_keeps_its_text<D: Driver<Form>>() {
    let mut window = form::<D>(None);
    window.text("kept");
    settle(&mut window);
    let letters = |window: &D| {
        let shown = window.screen().into_iter().map(|it| it.what);
        let shown = shown.filter(|it| matches!(it, Ink::Letters(_)));
        shown.collect::<Vec<_>>()
    };
    let before = letters(&window);
    let app = &mut window.app_mut().app;
    app.refused = Some("It is being sent");
    app.written = 0;
    settle(&mut window);
    window.select_all();
    window.frame();
    window.copied();
    type Try<D> = (&'static str, fn(&mut D));
    let tries: [Try<D>; 7] = [
        ("a letter", |window| window.text("a")),
        ("a paste", |window| window.text("two words")),
        ("Backspace", |window| window.erase(true, false)),
        ("Delete", |window| window.erase(false, true)),
        ("a cut", |window| {
            window.key(Key::Char('x'), D::COMMAND, true);
            window.key(Key::Char('x'), D::COMMAND, false);
        }),
        ("composing", |window| window.compose("\u{6771}")),
        ("a new line", |window| {
            let shift = Modifiers {
                shift: true,
                ..Modifiers::NONE
            };
            window.key(Key::Enter, shift, true);
            window.key(Key::Enter, shift, false);
        }),
    ];
    for (number, (what, tried)) in tries.into_iter().enumerate() {
        tried(&mut window);
        for _ in 0..3 {
            window.frame();
            assert!(letters(&window) == before, "field: {what} shows in it");
            assert_eq!(window.app().app.draft, "kept", "field: {what}");
        }
        let asked = window.app().app.written;
        assert_eq!(asked, number + 1, "field: asked of {what}");
        let copied = (what == "a cut").then_some("kept");
        assert_eq!(window.copied().as_deref(), copied, "field: {what}");
    }
    // An input method that only says its state is another has typed nothing.
    let asked = window.app().app.written;
    window.compose("");
    settle(&mut window);
    assert_eq!(window.app().app.written, asked, "field: asked of no text");
    assert_eq!(window.copy().as_deref(), Some("kept"), "field: to copy");
    window.app_mut().app.refused = None;
    settle(&mut window);
    window.text("!");
    settle(&mut window);
    assert_eq!(window.app().app.draft, "!", "field: it stays selected");
}

/// A field of several lines breaks them as any text's: none starts with the spaces between two words, whatever
/// letters are in it, and the caret stays in the field after spaces that have no room.
fn a_field_s_lines_break_between_words<D: Driver<Form>>() {
    // Moved on by a little each time, so that each letter and each space comes to a line's end.
    let mut last = None;
    for more in 0..14 {
        let mut window = form::<D>(None);
        let words = "mmmmm  \u{1F600}  mmmmm  mmmmm  mmmmm  mmmmm  mmmmm  mmmmm  mmmmm";
        window.text(&format!("{}{words}", "i".repeat(more)));
        settle(&mut window);
        let mut lines: BTreeMap<i32, f32> = BTreeMap::new();
        for out in window.screen() {
            if let Ink::Letters(some) = &out.what
                && out.clip.cut(&FIELD) == out.clip
            {
                let seen = some.all.iter().filter(|(letter, _)| *letter != Some(' '));
                for (_, at) in seen {
                    let left = lines.entry(at.y as i32).or_insert(at.x);
                    *left = left.min(at.x);
                }
            }
        }
        let lefts: Vec<f32> = lines.into_values().collect();
        let are_same = lefts.iter().all(|it| (it - lefts[0]).abs() < 2.0);
        assert!(
            lefts.len() > 1 && are_same,
            "text: a field's lines start at {lefts:?}"
        );
        last = Some(window);
    }
    let Some(mut window) = last else {
        return;
    };
    window.text(&" ".repeat(90));
    settle(&mut window);
    let screen = window.screen();
    let mut fills = screen.iter().filter_map(|out| match out.what {
        Ink::Fill(rect, color) if color == INK.color && rect.width() < 4.0 => Some(rect),
        _ => None,
    });
    let has_caret = fills.any(|it| FIELD.contains(it.center()));
    assert!(has_caret, "screen: the caret left the field after spaces");
}

/// The arrows go over a letter as a person counts them, however many code points it has, and with Shift take all of it.
fn a_caret_goes_by_whole_letters<D: Driver<Form>>() {
    const NONE: Modifiers = Modifiers::NONE;
    let Keys { command, .. } = Keys::of(D::MAC);
    for own in CLUSTERS {
        // The bar is typed after the keys, and stands where the caret was.
        let cases: [(&[(Key, usize)], String); 4] = [
            (&[(Key::Left, 2)], format!("ab{own}|cd")),
            (&[(Key::Left, 3)], format!("ab|{own}cd")),
            (&[(Key::Home, 1), (Key::Right, 3)], format!("ab{own}|cd")),
            (&[(Key::Left, 3), (Key::Right, 1)], format!("ab{own}|cd")),
        ];
        for (keys, due) in cases {
            let mut window = form::<D>(None);
            window.text(&format!("ab{own}cd"));
            settle(&mut window);
            for (key, count) in keys {
                for _ in 0..*count {
                    window.press(*key, NONE);
                }
            }
            window.text("|");
            settle(&mut window);
            let draft = &window.app().app.draft;
            assert!(*draft == due, "keys: {keys:?} left {draft:?}, not {due:?}");
        }
        // A click puts it before a letter or after one, wherever in the letter it is.
        let text = format!("ab{own}cd");
        for x in 0_u8..30 {
            // Several clicks in one window would take a word, or all of it.
            let mut window = form::<D>(None);
            window.text(&text);
            settle(&mut window);
            window.click(Point::new(
                2.0_f32.mul_add(f32::from(x), FIELD.left),
                FIELD.top + 18.0,
            ));
            window.text("|");
            settle(&mut window);
            let draft = &window.app().app.draft;
            let at = draft.find('|');
            assert!(
                at.is_some_and(|at| !is_within(&text, at)) && draft.len() == text.len() + 1,
                "pointer: a click {x} steps across left {draft:?}"
            );
        }
        for (first, count) in [(Key::Left, 2), (Key::Left, 3)] {
            let mut window = form::<D>(None);
            window.text(&format!("ab{own}cd"));
            settle(&mut window);
            for _ in 0..count {
                window.press(first, NONE);
                settle(&mut window);
            }
            let back = if count == 2 { Key::Left } else { Key::Right };
            window.press(back, SHIFT);
            settle(&mut window);
            window.press(Key::Char('c'), command);
            let copied = window.copied();
            assert!(
                copied.as_deref() == Some(own),
                "clipboard: a letter taken with Shift is {copied:?}, not {own:?}"
            );
        }
    }
}

/// Backspace takes a whole emoji, and of any other letter only what was typed last; Delete takes all of any letter. So
/// does Chrome, as measured on 2026-12-22. It is the same whatever else is typed in the frame.
fn a_key_takes_what_a_person_means_of_a_letter<D: Driver<Form>>() {
    let cases = [
        // What a letter is, and what Backspace leaves of it.
        ("e\u{301}", "e"),
        ("a\u{308}\u{323}", "a\u{308}"),
        ("\u{E01}\u{E31}\u{E48}", "\u{E01}\u{E31}"),
        ("\u{915}\u{93F}", "\u{915}"),
        ("\u{1112}\u{1161}\u{11AB}", "\u{1112}\u{1161}"),
        ("\u{1F600}", ""),
        ("\u{1F44D}\u{1F3FD}", ""),
        ("\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}", ""),
        ("\u{1F1F3}\u{1F1F1}", ""),
        ("\u{2764}\u{FE0F}", ""),
        ("1\u{FE0F}\u{20E3}", ""),
        (
            "\u{1F3F4}\u{E0067}\u{E0062}\u{E0065}\u{E006E}\u{E0067}\u{E007F}",
            "",
        ),
    ];
    let left = |window: &mut D, count: usize, settles: bool| {
        for _ in 0..count {
            window.key(Key::Left, Modifiers::NONE, true);
            window.key(Key::Left, Modifiers::NONE, false);
            if settles {
                settle(window);
            }
        }
    };
    // Alone in the field, where letters that go from right to left have the same ends.
    let arabic = ("\u{628}\u{64E}", "\u{628}");
    for (own, rest) in cases.into_iter().chain([arabic]) {
        for (back, due) in [(true, rest), (false, "")] {
            let mut window = form::<D>(None);
            window.text(own);
            settle(&mut window);
            if !back {
                window.press(Key::Home, Modifiers::NONE);
            }
            window.erase(back, false);
            settle(&mut window);
            let draft = &window.app().app.draft;
            let what = if back { "Backspace" } else { "Delete" };
            assert!(
                draft == due,
                "keys: {what} on {own:?} left {draft:?}, not {due:?}"
            );
        }
    }
    for (own, rest) in cases {
        for settles in [true, false] {
            for (back, count, due) in [
                (true, 2, format!("ab{rest}|cd")),
                (false, 3, "ab|cd".to_owned()),
            ] {
                let mut window = form::<D>(None);
                window.text(&format!("ab{own}cd"));
                if settles {
                    settle(&mut window);
                }
                left(&mut window, count, settles);
                window.erase(back, false);
                window.text("|");
                settle(&mut window);
                let draft = &window.app().app.draft;
                let what = if back { "Backspace" } else { "Delete" };
                let when = if settles { "alone" } else { "in one frame" };
                assert!(
                    *draft == due,
                    "keys: {what} beside {own:?}, {when}, left {draft:?}, not {due:?}"
                );
            }
        }
    }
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
    // A backend opens the address as it was read and shown, not as the link had it.
    const LINK: &str = "HTTPS://例え.jp:443/a b?c=d#e";
    const PAGE: &str = "https://xn--r8jz45g.jp/a%20b?c=d#e";
    let mut window = said(|backend| {
        if let Some(page) = WebAddress::read(LINK) {
            backend.visit(&page);
        }
    });
    let visited = window.visited();
    assert!(
        visited.as_deref() == Some(PAGE),
        "browser: it opened {visited:?}"
    );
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

/// A list of one file, by the name of a path that every system has.
fn list() -> FileList {
    let path = std::env::temp_dir().join("one file");
    FileList::new([Ok(path)]).unwrap_or_else(|why| panic!("files: {why}"))
}

/// What files from outside do is told as it was, in order, each once, with what they are on where the system tells a place.
fn files_come_in<D: Driver<Form>>() {
    let button = Some(Point::new(50.0, 25.0));
    let beside = Some(Point::new(200.0, 25.0));
    let came = |at| Files::Dropped {
        files: Ok(list()),
        at,
    };
    let too_many = |at| Files::Dropped {
        files: Err(NoFiles::TooMany),
        at,
    };
    let (on, off) = (Some(vec![SEND]), Some(Vec::new()));
    let told = |cover: bool, does: &[Files]| {
        let mut window = form::<D>(None);
        window.app_mut().app.is_covered = cover;
        settle(&mut window);
        for files in does {
            window.files(files.clone());
            window.frame();
        }
        settle(&mut window);
        std::mem::take(&mut window.app_mut().app.came)
    };
    for (cover, does, due) in [
        (
            false,
            vec![
                (Files::Over(button), &on),
                (Files::Over(beside), &off),
                (Files::Left, &None),
            ],
            "a drag that leaves",
        ),
        (
            false,
            vec![(Files::Over(button), &on), (came(button), &on)],
            "a drop on a button",
        ),
        (
            true,
            vec![(Files::Over(button), &off), (came(button), &off)],
            "a drop on what is covered",
        ),
        (
            false,
            vec![(Files::Over(None), &None), (came(None), &None)],
            "a drop with no place",
        ),
        (
            false,
            vec![(too_many(None), &None), (too_many(button), &on)],
            "drops of too many",
        ),
    ] {
        let files: Vec<Files> = does.iter().map(|(files, _)| files.clone()).collect();
        let does: Vec<_> = does
            .into_iter()
            .map(|(files, on)| (files, on.clone()))
            .collect();
        assert_eq!(told(cover, &files), does, "files: {due}");
    }
    // What is typed before them is in the field by the time they come.
    let mut window = form::<D>(None);
    window.text("a word");
    window.files(came(None));
    settle(&mut window);
    let form = &window.app().app;
    assert_eq!(
        (form.draft.as_str(), form.came.len()),
        ("a word", 1),
        "files: beside letters"
    );
}

/// One dialog is open at a time. Each ask that opens one has one answer, and the next opens another.
fn files_are_asked_for_once<D: Driver<Form>>() {
    let ask = |window: &mut D, say: fn(&mut dyn Backend)| {
        window.app_mut().app.say = Some(say);
        window.frame();
        window.app_mut().app.say = None;
        settle(window);
        window.picks()
    };
    let came = |window: &mut D| {
        settle(window);
        let came = std::mem::take(&mut window.app_mut().app.came);
        came.into_iter().map(|(files, _)| files).collect::<Vec<_>>()
    };
    let picks = |titles: &[Option<&str>]| -> Vec<Option<Dialog>> {
        titles.iter().map(|it| it.map(Dialog::files)).collect()
    };
    let is_picking = |window: &D| window.app().app.is_picking;
    let mut window = form::<D>(None);
    let none = ask(&mut window, |it| it.pick(None));
    assert_eq!(none, [], "files: none is open");
    assert!(!is_picking(&window), "files: nothing was asked");
    let opened = ask(&mut window, |it| it.pick(Some(Dialog::files("Add files"))));
    assert_eq!(opened, picks(&[Some("Add files")]), "files: the first ask");
    let opened = ask(&mut window, |it| it.pick(Some(Dialog::files("Again"))));
    assert_eq!(opened, [], "files: a second ask while one is open");
    assert_eq!(came(&mut window), [], "files: nothing answered yet");
    // A drop meanwhile is no answer, and says so.
    let drop = Files::Dropped {
        files: Err(NoFiles::Empty),
        at: None,
    };
    window.files(drop.clone());
    assert_eq!(
        came(&mut window),
        [drop],
        "files: a drop while a dialog is open"
    );
    assert!(is_picking(&window), "files: the ask waits after a drop");
    let opened = ask(&mut window, |it| it.pick(Some(Dialog::files("Again"))));
    assert_eq!(opened, [], "files: it is still open");
    window.answer(0, Ok(list()));
    assert_eq!(
        came(&mut window),
        [Files::Picked(Ok(list()))],
        "files: the answer"
    );
    assert!(!is_picking(&window), "files: the ask has its answer");
    let opened = ask(&mut window, |it| it.pick(Some(Dialog::files("Again"))));
    assert_eq!(
        opened,
        picks(&[Some("Again")]),
        "files: an ask after the answer"
    );
    let closed = ask(&mut window, |it| it.pick(None));
    assert_eq!(closed, [None], "files: taken back");
    let taken_back = Files::Picked(Err(NoFiles::TakenBack));
    assert_eq!(
        came(&mut window),
        [taken_back],
        "files: the answer to what is taken back"
    );
    assert!(
        !is_picking(&window),
        "files: what is taken back waits no more"
    );
    let opened = ask(&mut window, |it| it.pick(Some(Dialog::files("Third"))));
    assert_eq!(
        opened,
        picks(&[Some("Third")]),
        "files: an ask after one was taken back"
    );
    // The system may not have closed the second's dialog.
    window.answer(1, Ok(list()));
    assert_eq!(
        came(&mut window),
        [],
        "files: a late answer to what was taken back"
    );
    assert!(is_picking(&window), "files: the third waits after it");
}

/// A dialog for a place is one of the same, so that never two are open. Its answer is a place, and not files to take.
fn a_place_is_asked_for_by_the_same_dialog<D: Driver<Form>>() {
    let place = || Dialog::place("Save it", "plan.pdf");
    let ask = |window: &mut D, dialog: Dialog| {
        window.app_mut().app.say = Some(if dialog.place.is_some() {
            |it| it.pick(Some(Dialog::place("Save it", "plan.pdf")))
        } else {
            |it| it.pick(Some(Dialog::files("Add files")))
        });
        window.frame();
        window.app_mut().app.say = None;
        settle(window);
        window.picks()
    };
    let came = |window: &mut D| {
        settle(window);
        let came = std::mem::take(&mut window.app_mut().app.came);
        came.into_iter().map(|(files, _)| files).collect::<Vec<_>>()
    };
    let is_placing = |window: &D| window.app().app.is_placing;
    let mut window = form::<D>(None);
    let files = Dialog::files("Add files");
    assert_eq!(ask(&mut window, files.clone()), [Some(files.clone())]);
    assert_eq!(
        ask(&mut window, place()),
        [],
        "files: a place while one is open"
    );
    assert!(!is_placing(&window), "files: it is for files");
    window.answer(0, Err(NoFiles::Cancelled));
    assert_eq!(came(&mut window), [Files::Picked(Err(NoFiles::Cancelled))]);
    assert_eq!(ask(&mut window, place()), [Some(place())]);
    assert_eq!(
        ask(&mut window, files),
        [],
        "files: files while one is open"
    );
    assert!(is_placing(&window), "files: it is for a place");
    window.answer(1, Ok(list()));
    let first = list().paths()[0].clone();
    assert_eq!(came(&mut window), [Files::Placed(Ok(first))]);
    assert!(!is_placing(&window), "files: the place has come");
    ask(&mut window, place());
    window.answer(2, Err(NoFiles::Cancelled));
    assert_eq!(came(&mut window), [Files::Placed(Err(NoFiles::Cancelled))]);
}

/// Letters of several code points, each one letter to a person: a mark that a font composes with its letter, one that
/// none does, three marks that a font may draw in more parts than the letter has code points, a thumb with a tone of
/// skin, a family that is joined, and a flag.
const CLUSTERS: [&str; 6] = [
    "e\u{301}",
    "x\u{301}",
    "\u{1D6}\u{301}\u{323}",
    "\u{1F44D}\u{1F3FD}",
    "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}",
    "\u{1F1EB}\u{1F1F7}",
];

/// Whether an offset is within one of those letters of a text.
fn is_within(text: &str, at: usize) -> bool {
    CLUSTERS.iter().any(|own| {
        let mut all = text.match_indices(own);
        all.any(|(start, _)| start < at && at < start + own.len())
    })
}

/// Texts in the parts that no line breaks within (UAX #14), each with the spaces after it.
const PARTS: [&[&str]; 14] = [
    &[
        "Some ",
        "l\u{1D6}\u{301}\u{323} ",
        "and ",
        "n\u{1D6}\u{301}\u{323} ",
        "are ",
        "words ",
        "that ",
        "break ",
        "as ",
        "others ",
        "do",
    ],
    &[
        "Text ",
        "size ",
        "of ",
        "the ",
        "keyboard ",
        "shortcuts, ",
        "one ",
        "by ",
        "one",
    ],
    &[
        "Text ",
        "size ",
        "\u{1F600} ",
        "of ",
        "the ",
        "keyboard ",
        "shortcuts",
    ],
    &[
        "Text ",
        "size.  ",
        "Of ",
        "the ",
        "keyboard  ",
        "shortcuts,   ",
        "one  ",
        "by  ",
        "one",
    ],
    &[
        "Text ",
        "10\u{a0}px ",
        "wide ",
        "or ",
        "20\u{a0}px ",
        "wide",
    ],
    &[
        "A ", "well-", "known ", "and ", "up-", "to-", "date ", "list",
    ],
    &["Name\t", "size\t", "kind\t", "of\t", "it"],
    &[
        "\u{65e5}",
        "\u{672c}",
        "\u{8a9e}",
        "\u{306e}",
        "\u{6587}",
        "\u{7ae0}\u{3002}",
        "\u{77ed}",
        "\u{3044}\u{3002}",
    ],
    &[
        "See ",
        "\u{6771}",
        "\u{4eac} ",
        "and ",
        "\u{d55c}",
        "\u{ad6d} ",
        "\u{1F600} ",
        "on ",
        "it",
    ],
    &[
        "A ",
        "Donaudampfschifffahrtsgesellschaft ",
        "is ",
        "in ",
        "it",
    ],
    &[
        "The ",
        "cafe\u{301} ",
        "with ",
        "one ",
        "re\u{301}sume\u{301} ",
        "or ",
        "two",
    ],
    &[
        "The ",
        "keybox\u{301}rd ",
        "and ",
        "its ",
        "long ",
        "shortcuts, ",
        "x\u{301} ",
        "x\u{301} ",
        "too",
    ],
    &[
        "A ",
        "\u{1F44D}\u{1F3FD} ",
        "for ",
        "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467} ",
        "in ",
        "\u{1F1EB}\u{1F1F7} ",
        "and ",
        "elsewhere",
    ],
    &["Text ", "size  \n", "of ", "the  \n", "\n", "keyboard"],
];

/// A line breaks where the next part has no room, as CSS breaks it: the spaces between them hang, whether they have
/// room or not. A part breaks only where it alone is wider than its line, between any two letters.
fn lines_break_between_words<D: Driver<Form>>() {
    let mut window = form::<D>(None);
    window.app_mut().app.say = Some(|backend| {
        let seen = |text: &str| text.trim_end_matches([' ', '\t', '\n']).to_owned();
        for parts in PARTS {
            let text = parts.concat();
            let mut wide = |text: &str| backend.lay(Job::new(seen(text), INK)).width;
            // Where each part starts, and the text's end.
            let mut starts = vec![0];
            for part in parts {
                starts.push(starts[starts.len() - 1] + part.len());
            }
            // As wide as each part, and as each run of parts from the first: where the spaces have no room.
            let runs = starts.iter().skip(1).map(|it| &text[..*it]);
            let runs = runs.filter(|it| !it.trim_end().contains('\n'));
            let widths = parts.iter().copied().chain(runs).map(&mut wide);
            let widths: Vec<f32> = widths.map(|it| it.ceil() + 1.0).collect();
            for width in widths.into_iter().filter(|it| *it > 10.0) {
                let mut job = Job::new(text.as_str(), INK);
                job.width = width;
                let laid = backend.lay(job);
                let lines = laid.lines();
                let told = |at: usize| format!("text: {text:?} is broken at {at} in {width}");
                let mut from = 0;
                for (index, line) in lines.iter().enumerate() {
                    let (first, last) = (line.stops[0].0, line.stops[line.stops.len() - 1].0);
                    assert_eq!(
                        first, from,
                        "text: a line of {text:?} starts elsewhere in {width}"
                    );
                    from = last + usize::from(line.hard);
                    let within = line.stops.iter().find(|(at, _)| is_within(&text, *at));
                    assert!(
                        within.is_none(),
                        "{}, within a letter: {within:?}",
                        told(from)
                    );
                    // What hangs keeps its width, so that a selection that ends before it isn't one that ends after it.
                    let is_apart = |pair: &[(usize, f32)]| pair[1].1 > pair[0].1;
                    let is_apart = line.stops.windows(2).all(is_apart);
                    assert!(is_apart, "{}, with a letter of no width", told(from));
                    let mut wide = |text: &str| backend.lay(Job::new(seen(text), INK)).width;
                    let own = &text[first..last];
                    let is_one = own.chars().count() == 1 || CLUSTERS.contains(&seen(own).as_str());
                    assert!(
                        is_one || wide(own) <= width + 1.0,
                        "{}, too late",
                        told(from)
                    );
                    if index + 1 == lines.len() {
                        assert_eq!(from, text.len(), "text: the end of {text:?} is lost");
                    } else if line.hard {
                        assert_eq!(&text[last..from], "\n");
                    } else {
                        let next = starts.partition_point(|it| *it <= from);
                        let part = &text[starts[next - 1]..starts[next]];
                        let is_between = starts[next - 1] == from;
                        assert!(
                            is_between || wide(part) > width - 1.0,
                            "{}, in {part:?}",
                            told(from)
                        );
                        let more = &text[first..starts[next]];
                        assert!(
                            !is_between || wide(more) > width - 1.0,
                            "{}, too early",
                            told(from)
                        );
                    }
                }
            }
        }
    });
    window.frame();
}

/// A text whose lines stand in the middle is broken as any other and is as wide, and each of its lines has as much room
/// before it as after it, without the spaces that hang. Its letters, its links' rules and what is marked are where its
/// stops are.
fn lines_stand_in_the_middle<D: Driver<Form>>() {
    let mut window = form::<D>(None);
    window.app_mut().app.say = Some(|backend| {
        let mut farthest = 0.0_f32;
        for parts in PARTS {
            for width in [60.0, 110.0, 170.0, f32::INFINITY] {
                let mut job = Job::new(parts.concat(), INK);
                job.width = width;
                let start = backend.lay(job.clone());
                job.align = TextAlign::Center;
                let text = job.text.clone();
                let laid = backend.lay(job);
                let told = format!("text: in the middle, {text:?} in {width}");
                let wide = (start.width, laid.width);
                assert!((wide.0 - wide.1).abs() < 0.1, "{told} is {wide:?} wide");
                assert_eq!(start.count, laid.count, "{told} breaks elsewhere");
                for (own, line) in start.lines().iter().zip(laid.lines()) {
                    let from = line.stops[0].1;
                    farthest = farthest.max(from);
                    let is_like = |(a, b): (&(usize, f32), &(usize, f32))| {
                        a.0 == b.0 && (b.1 - from - a.1).abs() < 0.1
                    };
                    let mut pairs = own.stops.iter().zip(&line.stops);
                    assert!(
                        own.stops.len() == line.stops.len() && pairs.all(is_like),
                        "{told} has other letters in a line"
                    );
                    let (first, last) = (line.stops[0].0, line.stops[line.stops.len() - 1].0);
                    // Spaces before a line break of the text's own have room, and don't hang.
                    let own = &text[first..last];
                    let is_soft = !line.hard && last < text.len();
                    let seen = if is_soft { own.trim_end() } else { own };
                    let Some((left, right)) = line.spread(&(first..first + seen.len())) else {
                        continue;
                    };
                    // A line is put on a whole pixel, and what is too wide starts where the text does.
                    let off = left - (laid.width - right).max(0.0);
                    assert!(off.abs() <= 1.1, "{told}: {seen:?} is {off} off the middle");
                }
            }
        }
        assert!(farthest > 20.0, "text: no line stands in the middle");
        let link = Style {
            underline: true,
            ..INK
        };
        let mut job = Job::new("The words of a heading, then ", INK);
        job.push("a link that breaks", link);
        job.push(" too", INK);
        (job.width, job.align) = (120.0, TextAlign::Center);
        let laid = backend.lay(job);
        backend.text(Point::new(210.0, 10.0), &laid, None);
    });
    window.frame();
    super::look(&window, "with lines in the middle");
}

/// Nothing that a person writes is drawn as another character, as fonts for programming and some others would: an arrow for
/// `->`, or the sign of multiplication for the x of a picture's size. Each letter is as wide there as it is alone.
fn what_is_typed_shows_as_it_was_typed<D: Driver<Form>>() {
    let mut window = form::<D>(None);
    window.app_mut().app.say = Some(|backend| {
        let mono = Style {
            family: Family::Generic(Generic::Monospace),
            ..INK
        };
        for (style, name) in [(INK, "sans"), (mono, "mono")] {
            for text in ["->", "<-", "=>", "-->", "<->", "1x2", "!=", "a->b"] {
                let laid = backend.lay(Job::new(text, style.clone()));
                let stops = &laid.lines()[0].stops;
                assert_eq!(stops.len(), text.len() + 1, "text: {text:?} in {name}");
                for (letter, pair) in text.chars().zip(stops.windows(2)) {
                    let alone = backend.lay(Job::new(letter.to_string(), style.clone()));
                    let wide = pair[1].1 - pair[0].1;
                    assert!(
                        (wide - alone.width).abs() < 1.0,
                        "text: the {letter} of {text:?} is {wide} wide in {name}, and {} alone",
                        alone.width
                    );
                }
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

/// A picture comes out in its box, inside the clip and over what was painted before it, frame after frame: a still one,
/// and a video's, each of which is another.
fn pictures_come_out<D: Driver<Form>>() {
    let mut window = form::<D>(None);
    let level = Level {
        size: (2, 1),
        pixels: [255, 0, 0, 255, 0, 0, 255, 255].into(),
    };
    let still = Picture::new((2, 1), [level]);
    let film = |light: u8| {
        Picture::of_film(Film {
            size: (2, 1),
            turn: Turn::default(),
            colors: Colors {
                red: 0.2126,
                blue: 0.0722,
                is_full: false,
            },
            pixels: Arc::new([light, light, 128, 128]),
        })
    };
    for picture in [still.clone(), still, film(40), film(80), film(120)] {
        assert!(picture.is_some());
        window.app_mut().app.picture = picture;
        window.frame();
        super::look(&window, "with pictures");
    }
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
