//! The interface driven without a display, through egui's own harness.

use bakeoff_egui::model::screen::Screen;
use bakeoff_egui::ui::{Options, Sample};
use eframe::egui::{
    self, Event, Key, Modifiers, OutputCommand, PointerButton, Pos2, Theme, pos2, vec2,
};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

fn options(screen: Screen) -> Options {
    Options {
        screen,
        theme: Some(Theme::Light),
        blink: false,
        system_fonts_only: false,
        locale: None,
        hold: None,
        earlier: 0,
        split: false,
        skip: false,
        measure: None,
    }
}

fn open(screen: Screen) -> Harness<'static, Sample> {
    open_at(screen, 1280.0)
}

fn open_at(screen: Screen, width: f32) -> Harness<'static, Sample> {
    open_with(options(screen), width)
}

fn open_with(options: Options, width: f32) -> Harness<'static, Sample> {
    Harness::builder()
        .with_size(vec2(width, 720.0))
        .with_step_dt(0.016)
        .with_theme(Theme::Light)
        .allow_missing_glyphs()
        .build_eframe(|creation| Sample::new(&creation.egui_ctx, options))
}

fn button(harness: &Harness<'_, Sample>, pos: Pos2, pressed: bool) {
    harness.event(Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    });
}

fn copied(harness: &mut Harness<'_, Sample>) -> Option<String> {
    harness.event(Event::Copy);
    harness.step();
    let commands = &harness.output().platform_output.commands;
    commands.iter().find_map(|command| match command {
        OutputCommand::CopyText(text) => Some(text.clone()),
        _ => None,
    })
}

#[test]
fn down_and_end_move_the_selected_document() {
    let mut harness = open(Screen::Main);
    harness
        .get_by_role_and_label(egui::Role::ListBox, "Documents")
        .focus();
    harness.run();
    harness.key_press(Key::ArrowDown);
    harness.run();
    assert_eq!(harness.state().selected_document(), Some(0));
    harness.key_press(Key::End);
    harness.run();
    assert_eq!(harness.state().selected_document(), Some(9_999));
    harness.get_by_label("document-10000.pdf, 0 KB, ready");
}

#[test]
fn a_selection_made_while_the_answer_streams_survives() {
    keeps_a_streaming_selection(false);
}

#[test]
fn a_streaming_selection_survives_while_blocks_are_skipped() {
    keeps_a_streaming_selection(true);
}

fn keeps_a_streaming_selection(skip: bool) {
    let live = Options {
        skip,
        ..options(Screen::Live)
    };
    let mut harness = open_with(live, 1280.0);
    harness.run_steps(40);
    assert!(harness.state().stream().is_live());
    let words = harness.get_by_label("What each contract says").rect();
    let (from, to) = (
        words.left_top() + vec2(1.0, 4.0),
        words.right_bottom() - vec2(1.0, 4.0),
    );
    harness.hover_at(from);
    button(&harness, from, true);
    harness.step();
    harness.hover_at(to);
    harness.step();
    button(&harness, to, false);
    harness.step();
    assert_eq!(
        copied(&mut harness).as_deref(),
        Some("What each contract says")
    );

    harness.run_steps(600);
    assert!(!harness.state().stream().is_live());
    assert_eq!(
        copied(&mut harness).as_deref(),
        Some("What each contract says")
    );
}

#[test]
fn the_view_follows_the_end_unless_scrolled_up() {
    for (scrolls, follows) in [(false, true), (true, false)] {
        let mut harness = open(Screen::Live);
        harness.run_steps(150);
        if scrolls {
            harness.hover_at(pos2(900.0, 300.0));
            harness.event(Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: vec2(0.0, 200.0),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Wheel,
                modifiers: Modifiers::NONE,
            });
        }
        harness.run_steps(700);
        assert!(!harness.state().stream().is_live());
        let last = harness.get_all_by_label("the carrier agreement").last();
        let visible = last.is_some_and(|link| link.rect().bottom() < 616.0);
        assert_eq!(visible, follows, "scrolled up: {scrolls}");
    }
}

#[test]
fn enter_while_composing_does_not_send() {
    let mut harness = open(Screen::Main);
    harness.get_by_label("Message").focus();
    harness.run();
    harness.event(Event::Ime(egui::ImeEvent::Preedit {
        text: "ni hao".to_owned(),
        active_range_chars: None,
    }));
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    assert_eq!(harness.state().sent(), None);
    harness.event(Event::Ime(egui::ImeEvent::Commit("你好".to_owned())));
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    assert_eq!(harness.state().sent(), Some("你好"));
}

#[test]
fn send_keeps_the_focus_it_had() {
    let mut harness = open(Screen::Main);
    for key in [Key::Enter, Key::Space] {
        harness.get_by_label("Message").focus();
        harness.run();
        harness.event(Event::Text("hello".to_owned()));
        harness.run();
        harness.get_by_label("Send").focus();
        harness.run();
        harness.key_press(key);
        harness.run();
        assert_eq!(harness.state().sent(), Some("hello"));
        assert!(harness.get_by_label("Send").is_focused(), "after {key:?}");
    }
}

#[test]
fn enter_in_the_dialog_creates_only_with_a_name() {
    let mut harness = open(Screen::Dialog);
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    let field = harness.get_by_role_and_label(egui::Role::TextInput, "Name");
    assert!(field.is_focused(), "a blank name keeps the field's focus");

    harness.event(Event::Text("Contracts".to_owned()));
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    assert!(
        harness.query_by_label("Create").is_none(),
        "the dialog closed"
    );
    assert!(harness.get_by_label("New context").is_focused());
}

#[test]
fn a_selected_loading_row_passes_its_selection_on() {
    let mut harness = open(Screen::Main);
    harness
        .get_by_role_and_label(egui::Role::Tree, "Contexts")
        .focus();
    harness.run();
    for key in [Key::ArrowDown, Key::ArrowRight, Key::ArrowDown] {
        harness.key_press(key);
        harness.step();
    }
    let chosen = |harness: &Harness<'_, Sample>| {
        let mut rows = harness.get_all_by_role(egui::Role::TreeItem);
        rows.find(|row| row.accesskit_node().is_selected() == Some(true))
            .and_then(|row| row.accesskit_node().label())
    };
    assert_eq!(chosen(&harness).as_deref(), Some("Loading…"));
    let arrived = (0..60).any(|_| {
        harness.step();
        harness.query_by_label("Context 1.1").is_some()
    });
    assert!(arrived);
    assert_eq!(chosen(&harness).as_deref(), Some("Context 1.1"));
}

#[test]
fn tab_reaches_the_link_before_the_message() {
    let mut harness = open(Screen::Main);
    harness
        .get_by_role_and_label(egui::Role::ListBox, "Documents")
        .focus();
    harness.run();
    harness.key_press(Key::Tab);
    harness.run();
    assert!(harness.get_by_label("the carrier agreement").is_focused());
    harness.key_press(Key::Tab);
    harness.run();
    assert!(harness.get_by_label("Message").is_focused());
}

#[test]
fn the_regions_share_the_width_above_the_breakpoint() {
    for width in [720.0, 800.0, 900.0, 1030.0, 1280.0] {
        let mut harness = open_at(Screen::Main, width);
        harness.run();
        let answer = harness
            .get_by_label("A query that finds the affected records:")
            .rect();
        assert!(answer.right() <= width - 12.0, "{answer:?} at {width}");
        assert!(answer.height() < 50.0, "{answer:?} at {width}");
        let hint = harness.get_by_label_contains("Enter sends").rect();
        assert!(hint.right() <= width - 12.0, "{hint:?} at {width}");
    }
}

#[test]
fn a_selection_that_ends_where_a_label_starts_leaves_it_out() {
    let mut harness = open(Screen::Main);
    harness.run();
    let heading = harness.get_by_label("Retention of shipment records").rect();
    let item = "1. The carrier agreement counts from the date of delivery.";
    let item = harness.get_by_label(item).rect();
    let from = heading.left_center() + vec2(1.0, 0.0);
    let to = item.left_center() + vec2(0.5, 0.0);
    harness.hover_at(from);
    button(&harness, from, true);
    harness.step();
    harness.hover_at(to);
    harness.step();
    button(&harness, to, false);
    harness.run();
    let text = copied(&mut harness).unwrap_or_default();
    assert!(text.starts_with("Retention"), "{text}");
    assert!(text.ends_with("What each contract says"), "{text}");
}

#[test]
fn a_drag_past_the_answer_selects_nothing_outside_it() {
    let mut harness = open(Screen::Main);
    harness.run();
    let from = harness.get_by_label("Retention of shipment records").rect();
    let from = from.left_center() + vec2(1.0, 0.0);
    let to = pos2(1270.0, 718.0);
    harness.hover_at(from);
    button(&harness, from, true);
    harness.step();
    harness.hover_at(to);
    harness.run_steps(60);
    button(&harness, to, false);
    harness.run();
    let text = copied(&mut harness).unwrap_or_default();
    assert!(text.ends_with("for the full wording."), "{text}");
}

fn type_text(harness: &mut Harness<'_, Sample>, text: &str) {
    harness.event(Event::Text(text.to_owned()));
    harness.run();
}

fn hold(harness: &mut Harness<'_, Sample>, key: Key) {
    for repeat in [false, true, true, true] {
        harness.event(Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat,
            modifiers: Modifiers::NONE,
        });
        harness.run();
    }
}

fn dialog_is_open(harness: &Harness<'_, Sample>) -> bool {
    harness.query_by_label("Create").is_some()
}

#[test]
fn the_key_that_opens_the_dialog_does_not_create_its_draft() {
    for key in [Key::Enter, Key::Space] {
        let mut harness = open(Screen::Dialog);
        harness.run();
        type_text(&mut harness, "draft");
        harness.key_press(Key::Escape);
        harness.run();
        assert!(!dialog_is_open(&harness));
        assert!(harness.get_by_label("New context").is_focused());
        harness.key_press(key);
        harness.run();
        assert!(dialog_is_open(&harness), "{key:?}");
        assert_eq!(harness.state().created(), None, "{key:?}");
    }
}

#[test]
fn a_held_key_acts_once() {
    for key in [Key::Enter, Key::Space] {
        let mut harness = open(Screen::Dialog);
        harness.run();
        type_text(&mut harness, "draft");
        harness.key_press(Key::Escape);
        harness.run();
        hold(&mut harness, key);
        assert!(dialog_is_open(&harness), "{key:?} opens it");
        assert_eq!(harness.state().created(), None, "{key:?} creates nothing");
    }
    let mut harness = open(Screen::Dialog);
    harness.run();
    type_text(&mut harness, "draft");
    hold(&mut harness, Key::Enter);
    assert_eq!(harness.state().created(), Some("draft"));
    assert!(!dialog_is_open(&harness), "creating doesn't open it again");
}

#[test]
fn one_press_acts_on_one_control() {
    use egui::Role;
    let controls = [
        (Role::Button, "New context"),
        (Role::Button, "Dark"),
        (Role::Tree, "Contexts"),
        (Role::ListBox, "Documents"),
        (Role::Link, "the carrier agreement"),
        (Role::MultilineTextInput, "Message"),
        (Role::Button, "Send"),
    ];
    for (role, name, key) in controls
        .into_iter()
        .flat_map(|(role, name)| [(role, name, Key::Enter), (role, name, Key::Space)])
    {
        let mut harness = open(Screen::Dialog);
        harness.run();
        type_text(&mut harness, "draft");
        harness.key_press(Key::Escape);
        harness.run();
        harness.get_by_label("Message").focus();
        harness.run();
        type_text(&mut harness, "hello");
        harness.get_by_role_and_label(role, name).focus();
        harness.run();
        harness.key_press(key);
        harness.run();
        let sends = name == "Send" || (name == "Message" && key == Key::Enter);
        let state = harness.state();
        assert_eq!(state.sent().is_some(), sends, "{name} {key:?}");
        assert_eq!(state.created(), None, "{name} {key:?}");
        assert_eq!(
            dialog_is_open(&harness),
            name == "New context",
            "{name} {key:?}"
        );
        if name != "New context" {
            let light = harness.query_by_label("Dark").is_some();
            assert_eq!(light, name != "Dark", "{name} {key:?}");
        }
        assert_eq!(state.selected_document(), None, "{name} {key:?}");
    }
}

#[test]
fn earlier_copies_stand_before_the_answer_and_skipping_hides_them_from_the_tree() {
    for (split, skip) in [(false, false), (true, false), (false, true), (true, true)] {
        let answer = Options {
            earlier: 3,
            split,
            skip,
            ..options(Screen::Answer)
        };
        let mut harness = open_with(answer, 1280.0);
        harness.run();
        let count = harness.get_all_by_label("What each contract says").count();
        assert_eq!(
            count,
            if skip { 1 } else { 4 },
            "split {split}, skip {skip}"
        );
    }
}

#[test]
fn the_enter_that_accepts_composed_text_does_nothing_more() {
    for modifiers in [Modifiers::NONE, Modifiers::SHIFT] {
        let mut harness = open(Screen::Main);
        harness.get_by_label("Message").focus();
        harness.run();
        harness.event(Event::Ime(egui::ImeEvent::Preedit {
            text: "요".to_owned(),
            active_range_chars: None,
        }));
        harness.run();
        let enter = |pressed| Event::Key {
            key: Key::Enter,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers,
        };
        let accepted = Event::Ime(egui::ImeEvent::Commit("요".to_owned()));
        let together = [accepted, enter(true), enter(false)];
        harness.input_mut().events.extend(together);
        harness.run();
        assert_eq!(harness.state().sent(), None, "{modifiers:?}");
        type_text(&mut harness, "x");
        harness.key_press(Key::Enter);
        harness.run();
        assert_eq!(harness.state().sent(), Some("요x"), "{modifiers:?}");
    }
}
