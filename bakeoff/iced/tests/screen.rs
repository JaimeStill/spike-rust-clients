//! The screen, driven by keys and the mouse through Iced's simulator, without a display.
use bakeoff_iced::model::fixture::ANSWER;
use bakeoff_iced::ui::app::{App, Message, Screen, Setup};
use bakeoff_iced::ui::prose::Leaf;
use bakeoff_iced::ui::transcript::Copy;
use iced::advanced::input_method::Event as Input;
use iced::advanced::widget::operation::{Focusable, Scrollable};
use iced::advanced::widget::{Id, Operation};
use iced::keyboard::{self, Key, Modifiers, key::Named};
use iced::{Event, Point, Rectangle, Size, Theme, Vector, mouse};
use iced_test::Simulator;
use iced_test::simulator::{press_key, release_key};
use std::any::Any;

/// An app and its window. Each step rebuilds the view, as Iced's runtime does.
struct Window {
    setup: Setup,
    sent: Vec<Message>,
    app: App,
    ui: Option<Simulator<'static, Message>>,
}

impl Window {
    fn open(screen: Screen) -> Self {
        Self::sized(screen, 1280.0)
    }

    fn sized(screen: Screen, width: f32) -> Self {
        let setup = Setup::new(screen);
        let view = Self::app(setup, &[]);
        let mut window = Self {
            setup,
            sent: Vec::new(),
            app: App::new(setup).0,
            ui: Some(Simulator::with_size(
                iced::Settings::default(),
                Size::new(width, 720.0),
                view.view(),
            )),
        };
        window.draw();
        window
    }

    /// The simulator can't let go of a view to change the app, so each view borrows a leaked app
    /// that went through the same messages.
    fn app(setup: Setup, sent: &[Message]) -> &'static App {
        let mut app = App::new(setup).0;
        for message in sent {
            drop(app.update(message.clone()));
        }
        Box::leak(Box::new(app))
    }

    fn draw(&mut self) {
        let ui = self.ui.as_mut().unwrap();
        ui.draw(&Theme::Light);
        self.settle();
    }

    fn settle(&mut self) {
        let mut ui = self.ui.take().unwrap();
        let messages: Vec<_> = ui.drain().collect();
        if !messages.is_empty() {
            for message in messages {
                drop(self.app.update(message.clone()));
                self.sent.push(message);
            }
            ui = ui.rebuild(Self::app(self.setup, &self.sent).view());
        }
        self.ui = Some(ui);
    }

    fn send(&mut self, event: Event) {
        self.ui.as_mut().unwrap().simulate([event]);
        self.settle();
        self.draw();
    }

    fn message(&mut self, message: Message) {
        drop(self.app.update(message.clone()));
        self.sent.push(message);
        let ui = self.ui.take().unwrap();
        self.ui = Some(ui.rebuild(Self::app(self.setup, &self.sent).view()));
        self.draw();
    }

    fn press(&mut self, keys: &[Named]) {
        for key in keys {
            self.press_with(*key, Modifiers::empty(), false);
            self.send(release_key(Key::Named(*key)));
        }
    }

    fn press_with(&mut self, key: Named, with: Modifiers, repeats: bool) {
        let mut event = press_key(Key::Named(key), None);
        if let Event::Keyboard(keyboard::Event::KeyPressed {
            modifiers, repeat, ..
        }) = &mut event
        {
            *modifiers = with;
            *repeat = repeats;
        }
        self.send(event);
    }

    fn text(&mut self, text: &str) {
        for event in iced_test::simulator::typewrite(text) {
            self.send(event);
        }
    }

    fn drag(&mut self, from: Point, to: Point) {
        self.ui.as_mut().unwrap().point_at(from);
        self.send(Event::Mouse(mouse::Event::ButtonPressed(
            mouse::Button::Left,
        )));
        self.ui.as_mut().unwrap().point_at(to);
        self.send(Event::Mouse(mouse::Event::CursorMoved { position: to }));
        self.send(Event::Mouse(mouse::Event::ButtonReleased(
            mouse::Button::Left,
        )));
    }

    fn click(&mut self, at: Point) {
        self.drag(at, at);
    }

    fn selection(&mut self) -> String {
        let mut copy = Copy::default();
        self.ui.as_mut().unwrap().operate(&mut copy);
        copy.text
    }
}

use Named::{ArrowDown, ArrowRight, Enter, Escape, Space, Tab};

#[test]
fn each_button_in_the_dialog_does_its_own_work_on_enter_and_space() {
    let mut window = Window::open(Screen::Main);
    window.press(&[Tab, Tab]);
    for key in [Enter, Space] {
        window.press(&[key]);
        window.text("ab");
        window.press(&[Tab, key]);
        assert_eq!(window.app.last, "dialog: cancelled");
        window.press(&[key]);
        assert_eq!(window.app.name, "", "a draft isn't kept");
        window.text("cd");
        window.press(&[Tab, Tab, key]);
        assert_eq!(window.app.last, "dialog: created \"cd\"");
        assert!(!window.app.open);
    }
}

#[test]
fn a_held_key_acts_once() {
    let mut window = Window::open(Screen::Main);
    window.press(&[Tab, Tab]);
    window.press_with(Enter, Modifiers::empty(), false);
    for _ in 0..3 {
        window.press_with(Enter, Modifiers::empty(), true);
    }
    assert!(window.app.open);
    window.send(release_key(Key::Named(Enter)));
    window.text("a");
    window.press_with(Enter, Modifiers::empty(), false);
    for _ in 0..3 {
        window.press_with(Enter, Modifiers::empty(), true);
    }
    assert_eq!(window.app.last, "dialog: created \"a\"");
    assert!(!window.app.open);
}

#[test]
fn the_dialog_keeps_focus_and_gives_it_back() {
    let mut window = Window::open(Screen::Main);
    window.press(&[Tab, Tab, Enter]);
    window.text("a");
    window.press(&[Tab, Tab, Tab]);
    window.text("b");
    assert_eq!(window.app.name, "ab");
    window.press(&[Escape, Space]);
    assert!(window.app.open, "focus returned to the button");
}

#[test]
fn enter_sends_and_keeps_focus_and_shift_enter_breaks_the_line() {
    let mut window = Window::open(Screen::Main);
    window.press(&[Tab; 7]);
    window.text("a");
    window.press_with(Enter, Modifiers::SHIFT, false);
    window.text("b");
    window.press(&[Enter]);
    assert_eq!(window.app.last, "sent: \"a\\nb\"");
    window.text("c");
    window.press(&[Tab, Space]);
    assert_eq!(window.app.last, "sent: \"c\"");
    window.press_with(Tab, Modifiers::SHIFT, false);
    window.text("d");
    assert_eq!(window.app.draft.text().trim(), "d");
}

#[test]
fn the_link_takes_tab_and_enter() {
    let mut window = Window::open(Screen::Main);
    window.press(&[Tab; 6]);
    window.press(&[Enter]);
    assert_eq!(window.app.last, "item:carrier");
}

#[test]
fn the_selection_passes_from_the_loading_row_to_the_first_child() {
    let mut window = Window::open(Screen::Main);
    window.press(&[Tab, Tab, Tab, ArrowDown, ArrowRight, ArrowRight]);
    assert_eq!(window.app.tree.selected(), Some(2));
    window.message(Message::Loaded(vec![1]));
    let rows = window.app.tree.rows();
    assert_eq!(
        rows[window.app.tree.selected().unwrap()].name,
        "Context 1.1"
    );
}

#[test]
fn a_selection_made_while_streaming_stays_as_it_was() {
    let mut window = Window::open(Screen::Live);
    for _ in 0..12 {
        window.message(Message::Tick);
    }
    window.drag(Point::new(760.0, 100.0), Point::new(1200.0, 400.0));
    let selected = window.selection();
    assert!(selected.contains("The three contracts"), "{selected:?}");
    while window.app.is_streaming() {
        window.message(Message::Tick);
        assert_eq!(window.selection(), selected);
    }
}

#[test]
fn the_whole_answer_is_copied_as_plain_text() {
    let mut window = Window::open(Screen::Main);
    window.press(&[Tab; 5]);
    let mut event = press_key(Key::Character("a".into()), None);
    if let Event::Keyboard(keyboard::Event::KeyPressed { modifiers, .. }) = &mut event {
        *modifiers = Modifiers::COMMAND;
    }
    window.send(event);
    let plain = ANSWER
        .replace("# Ret", "Ret")
        .replace("## ", "")
        .replace("**", "")
        .replace('*', "")
        .replace("`section 4.2`", "section 4.2")
        .replace("   - ", "\u{2022} ")
        .replace("|---|---|---|\n", "")
        .replace(" | ", "\t")
        .replace("| ", "")
        .replace(" |", "")
        .replace("> ", "")
        .replace("```sql\n", "")
        .replace("```\n", "")
        .replace(
            "[the carrier agreement](item:carrier)",
            "the carrier agreement",
        );
    let lines: Vec<_> = plain.lines().filter(|line| !line.is_empty()).collect();
    assert_eq!(window.selection(), lines.join("\n"));
}

#[test]
fn nothing_is_lost_when_a_narrow_window_shows_one_region() {
    let mut window = Window::sized(Screen::Answer, 390.0);
    // The theme, the dialog, three regions, the answer, its link, the message.
    window.press(&[Tab; 8]);
    window.text("a");
    assert_eq!(window.app.draft.text().trim(), "a");
}

#[test]
fn a_double_click_selects_a_word_and_a_triple_click_the_block() {
    let mut window = Window::open(Screen::Main);
    let at = Point::new(980.0, 133.0);
    window.drag(at, at);
    assert_eq!(window.selection(), "");
    window.drag(at, at);
    assert_eq!(window.selection(), "minimum");
    window.drag(at, at);
    assert!(window.selection().starts_with("The three contracts"));
    assert!(window.selection().ends_with("date of delivery."));
}

#[test]
fn a_drag_ends_where_its_highlight_does() {
    let mut window = Window::open(Screen::Main);
    let word = Point::new(760.0, 133.0);
    window.drag(word, Point::new(690.0, 221.0));
    assert!(window.selection().ends_with("date of delivery."));
    let down = window.selection();
    window.drag(Point::new(690.0, 221.0), word);
    assert_eq!(window.selection(), down, "upward is the same");
}

fn preedit(text: &str) -> Event {
    Event::InputMethod(Input::Preedit(text.into(), None))
}

/// What an input method sends when it accepts text, as one batch, and what follows at once.
fn accept(window: &mut Window, text: &str, next: &[Event]) {
    let accepted = [
        preedit(""),
        Event::InputMethod(Input::Commit(text.into())),
        preedit(""),
    ];
    let events = accepted.into_iter().chain(next.iter().cloned());
    window.ui.as_mut().unwrap().simulate(events);
    window.settle();
    window.draw();
}

#[test]
fn enter_does_nothing_while_composing_or_in_the_press_that_accepts() {
    let mut window = Window::open(Screen::Main);
    window.press(&[Tab; 7]);
    window.send(preedit("\u{ae00}"));
    window.press_with(Enter, Modifiers::SHIFT, false);
    let enter = press_key(Key::Named(Enter), None);
    accept(&mut window, "\u{ae00}", &[enter]);
    assert_eq!(window.app.draft.text().trim_end_matches('\n'), "\u{ae00}");
    assert_eq!(window.app.last, "");
    window.press(&[Enter]);
    assert_eq!(window.app.last, "sent: \"\u{ae00}\"");
}

#[test]
fn a_quick_enter_after_accepted_text_sends() {
    let enter = press_key(Key::Named(Enter), None);
    // Pinyin: another text than the one composed.
    let mut window = Window::open(Screen::Main);
    window.press(&[Tab; 7]);
    window.send(preedit("ni hao"));
    accept(
        &mut window,
        "\u{4f60}\u{597d}",
        std::slice::from_ref(&enter),
    );
    assert_eq!(window.app.last, "sent: \"\u{4f60}\u{597d}\"");
    // Hangul, accepted by another key, and Mozc, whose own Enter was let go.
    for before in [
        press_key(Key::Named(Named::ArrowRight), None),
        release_key(Key::Named(Enter)),
    ] {
        window.send(preedit("\u{ae00}"));
        accept(&mut window, "\u{ae00}", &[before, enter.clone()]);
        assert_eq!(window.app.last, "sent: \"\u{ae00}\"");
        window.app.last.clear();
    }
}

#[test]
fn a_click_elsewhere_keeps_the_text_being_composed() {
    for place in ["send", "list", "answer"] {
        let mut window = Window::open(Screen::Main);
        window.click(Point::new(900.0, 670.0));
        window.text("a");
        window.send(preedit("\u{ae00}"));
        window.click_on(place);
        // The input method's own text comes too late, and must not come twice.
        accept(&mut window, "\u{ae00}", &[]);
        if place == "send" {
            assert_eq!(window.app.last, "sent: \"a\u{ae00}\"");
        } else {
            assert_eq!(window.app.draft.text().trim(), "a\u{ae00}", "{place:?}");
        }
    }
    // The dialog's field is Iced's other one.
    let mut window = Window::open(Screen::Dialog);
    window.send(preedit("\u{ae00}"));
    window.click_on("create");
    assert_eq!(window.app.last, "dialog: created \"\u{ae00}\"");
}

#[test]
fn enter_elsewhere_leaves_the_draft_alone() {
    let mut window = Window::open(Screen::Main);
    window.press(&[Tab; 7]);
    window.text("a");
    window.click(Point::new(100.0, 110.0));
    window.press(&[Enter]);
    assert_eq!(window.app.last, "");
    assert_eq!(window.app.draft.text().trim(), "a");
}

/// What has focus, and where the conversation is.
#[derive(Default)]
struct Look {
    focused: Vec<Id>,
    places: Vec<(Id, Rectangle)>,
    answer: bool,
    offset: f32,
    end: f32,
}

impl Operation for Look {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }

    fn focusable(&mut self, id: Option<&Id>, bounds: Rectangle, state: &mut dyn Focusable) {
        self.places.extend(id.map(|id| (id.clone(), bounds)));
        self.answer = id == Some(&Id::new("answer"));
        if state.is_focused() {
            self.focused.push(id.cloned().unwrap_or_else(Id::unique));
        }
    }

    fn scrollable(
        &mut self,
        _id: Option<&Id>,
        bounds: Rectangle,
        content: Size,
        translation: Vector,
        _state: &mut dyn Scrollable,
    ) {
        if std::mem::take(&mut self.answer) {
            self.offset = translation.y;
            self.end = content.height - bounds.height;
        }
    }
}

impl Window {
    fn look(&mut self) -> Look {
        let mut look = Look::default();
        self.ui.as_mut().unwrap().operate(&mut look);
        look
    }

    fn click_on(&mut self, id: &'static str) {
        let look = self.look();
        let place = look.places.iter().find(|(of, _)| *of == Id::new(id));
        self.click(place.expect("a control with this id").1.center());
    }

    /// Lets the answer grow for this many frames, at about the pace of a real stream.
    fn stream(&mut self, frames: usize) {
        for _ in 0..frames {
            std::thread::sleep(std::time::Duration::from_millis(4));
            self.message(Message::Tick);
        }
    }

    fn wheel(&mut self, y: f32) {
        self.ui.as_mut().unwrap().point_at(Point::new(900.0, 300.0));
        let delta = mouse::ScrollDelta::Lines { x: 0.0, y };
        self.send(Event::Mouse(mouse::Event::WheelScrolled { delta }));
    }

    fn is_at_end(&mut self) -> bool {
        let look = self.look();
        assert!(look.end > 200.0, "it must have room to scroll");
        look.offset >= look.end - 1.0
    }
}

#[test]
fn the_view_follows_the_end_until_the_reader_scrolls_up() {
    let mut window = Window::open(Screen::Live);
    window.stream(130);
    assert!(window.is_at_end());
    window.wheel(-1.0);
    window.stream(100);
    assert!(
        window.is_at_end(),
        "a notch down at the end changes nothing"
    );
    window.wheel(1.0);
    window.stream(100);
    let up = window.look();
    assert!(up.offset < up.end - 100.0, "a notch up stops it");
    window.stream(20);
    let offset = window.look().offset;
    assert!((offset - up.offset).abs() < 1.0, "and it stays there");
    for _ in 0..20 {
        window.wheel(-1.0);
    }
    window.stream(100);
    assert!(window.is_at_end(), "back past the end, it follows again");
}

#[test]
fn a_drag_in_a_question_keeps_its_start_while_the_answer_above_grows() {
    let mut window = Window::open(Screen::Live);
    window.stream(30);
    window.press(&[Tab; 6]);
    let question = "first second third";
    window.text(question);
    window.press(&[Enter]);
    window.stream(1);
    let place = |window: &mut Window| {
        let mut texts = Texts::default();
        window.ui.as_mut().unwrap().operate(&mut texts);
        texts.last.expect("the question")
    };
    let start = place(&mut window);
    let from = Point::new(start.x + 1.0, start.y + 8.0);
    window.ui.as_mut().unwrap().point_at(from);
    window.send(Event::Mouse(mouse::Event::ButtonPressed(
        mouse::Button::Left,
    )));
    window.stream(60);
    let now = place(&mut window);
    let to = Point::new(now.x + now.width + 20.0, now.y + 8.0);
    window.ui.as_mut().unwrap().point_at(to);
    window.send(Event::Mouse(mouse::Event::CursorMoved { position: to }));
    assert_eq!(window.selection(), question);
}

/// Where the last text of the conversation shows.
#[derive(Default)]
struct Texts {
    last: Option<Rectangle>,
    offset: Vector,
    entering: Vector,
}

impl Operation for Texts {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        let outside = self.offset;
        self.offset = outside + std::mem::take(&mut self.entering);
        operate(self);
        self.offset = outside;
    }

    fn scrollable(
        &mut self,
        _id: Option<&Id>,
        _bounds: Rectangle,
        _content: Size,
        translation: Vector,
        _state: &mut dyn Scrollable,
    ) {
        self.entering = translation;
    }

    fn custom(&mut self, _id: Option<&Id>, bounds: Rectangle, state: &mut dyn Any) {
        if state.is::<Leaf>() {
            self.last = Some(bounds - self.offset);
        }
    }
}

#[test]
fn one_control_has_focus_after_the_window_narrows_and_widens() {
    let mut window = Window::open(Screen::Main);
    window.click(Point::new(900.0, 670.0));
    for width in [390.0, 1280.0, 390.0, 1280.0] {
        let ui = window.ui.take().unwrap();
        window.ui = Some(ui.resize(Size::new(width, 720.0)));
        window.draw();
        assert_eq!(window.look().focused.len(), 1, "resized to {width}");
        window.press(&[Tab]);
        assert_eq!(window.look().focused.len(), 1, "then Tab at {width}");
    }
}

#[test]
fn a_press_on_nothing_leaves_focus_in_the_dialog() {
    let mut window = Window::open(Screen::Dialog);
    // The backdrop, the dialog's own title, and a tree row behind the backdrop.
    for (i, at) in [(640.0, 60.0), (520.0, 290.0), (100.0, 110.0)]
        .into_iter()
        .enumerate()
    {
        window.click(Point::new(at.0, at.1));
        assert_eq!(window.look().focused, [Id::new("name")], "{at:?}");
        window.text("a");
        assert_eq!(window.app.name, "a".repeat(i + 1));
    }
    assert!(window.app.open);
    assert_eq!(window.app.tree.selected(), Some(0));
}

/// Counts the texts whose highlight and copy disagree on whether anything is selected.
#[derive(Default)]
struct Disagree {
    selected: usize,
    wrong: usize,
}

impl Operation for Disagree {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }

    fn custom(&mut self, _id: Option<&Id>, _bounds: Rectangle, state: &mut dyn Any) {
        if let Some(leaf) = state.downcast_mut::<Leaf>() {
            self.selected += usize::from(leaf.copy().is_some());
            self.wrong += usize::from(leaf.copy().is_some() == leaf.highlights().is_empty());
        }
    }
}

#[test]
fn any_drag_copies_the_texts_it_highlights_in_either_direction() {
    let mut window = Window::open(Screen::Main);
    let mut seed = 7_u32;
    let mut place = |from: f32, length: f32| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        from + (seed >> 16) as f32 / 65_536.0 * length
    };
    let mut selected = 0;
    for _ in 0..300 {
        let a = Point::new(place(690.0, 560.0), place(82.0, 510.0));
        let b = Point::new(place(690.0, 560.0), place(82.0, 510.0));
        // A click far away first, so that a press near the last one isn't a double click.
        let away = Point::new(if a.x < 970.0 { 1240.0 } else { 692.0 }, 100.0);
        window.drag(away, away);
        window.drag(a, b);
        let copied = window.selection();
        let mut check = Disagree::default();
        window.ui.as_mut().unwrap().operate(&mut check);
        assert_eq!(check.wrong, 0, "{a:?} to {b:?}");
        selected += check.selected;
        window.drag(b, a);
        assert_eq!(window.selection(), copied, "{b:?} to {a:?}");
    }
    assert!(selected > 300, "the drags select something: {selected}");
}

/// `cargo test --release -- --ignored --nocapture`, for README.md.
#[test]
#[ignore = "it only prints a time"]
fn the_time_to_lay_out_a_long_conversation_again() {
    for copies in [5, 50, 200] {
        let setup = Setup {
            copies,
            ..Setup::new(Screen::Main)
        };
        let view = Window::app(setup, &[]).view();
        let size = Size::new(1280.0, 720.0);
        let ui = Simulator::<Message>::with_size(iced::Settings::default(), size, view);
        let start = std::time::Instant::now();
        let ui = ui.resize(Size::new(1200.0, 720.0));
        println!(
            "{copies} copies: {:.1?} to change the width",
            start.elapsed()
        );
        let view = Window::app(setup, &[Message::Theme]).view();
        let start = std::time::Instant::now();
        drop(ui.rebuild(view));
        println!(
            "{copies} copies: {:.1?} to change the theme",
            start.elapsed()
        );
    }
}
