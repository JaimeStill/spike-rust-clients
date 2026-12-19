//! The interface driven without a display, through egui's own harness.

use bakeoff_egui::model::screen::Screen;
use bakeoff_egui::ui::{Options, Sample};
use eframe::egui::{
    self, Event, Key, Modifiers, OutputCommand, PointerButton, Pos2, Theme, pos2, vec2,
};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

fn open(screen: Screen) -> Harness<'static, Sample> {
    Harness::builder()
        .with_size(vec2(1280.0, 720.0))
        .with_step_dt(0.016)
        .allow_missing_glyphs()
        .build_eframe(|creation| {
            Sample::new(
                &creation.egui_ctx,
                Options {
                    screen,
                    theme: Some(Theme::Light),
                    blink: false,
                    system_fonts_only: false,
                    locale: None,
                    hold: None,
                    measure: None,
                },
            )
        })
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
    let mut harness = open(Screen::Live);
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
