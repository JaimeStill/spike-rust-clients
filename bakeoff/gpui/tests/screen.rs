//! Drives the screen through GPUI's own harness, with no display.

use std::time::Duration;

use bakeoff_gpui::{
    answer::Live,
    app::{self, Bakeoff, Options, Outcome},
    fixture::{self, Region, Screen},
};
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Entity, Focusable as _, TestAppContext, Window,
    base::Root, component::ThemeMode, point, px, size, test::TestWindowExt as _,
};

const HOLD: Duration = Duration::from_secs(5);
const LIVE: Live = Live {
    hold: HOLD,
    earlier: 0,
    split: false,
};

fn open(screen: Screen, cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<Bakeoff>) {
    let options = Options {
        theme: ThemeMode::Light,
        steady: true,
        live: LIVE,
    };
    cx.update(|cx| app::init(&options, cx));
    let mut view = None;
    let window = cx.open_window(size(px(1280.), px(720.)), |window, cx| {
        let screen = cx.new(|cx| Bakeoff::new(screen, LIVE, window, cx));
        view = Some(screen.clone());
        Root::new(screen, window, cx)
    });
    let handle = window.into();
    cx.run_until_parked();
    drive(handle, cx, |window, cx| window.render_frame(cx));
    (handle, view.expect("the window built its content"))
}

fn drive<R>(
    handle: AnyWindowHandle,
    cx: &mut TestAppContext,
    act: impl FnOnce(&mut Window, &mut App) -> R,
) -> R {
    let result = cx
        .update_window(handle, |_, window, cx| act(window, cx))
        .expect("the window is open");
    cx.run_until_parked();
    result
}

#[gpui_kit::test]
fn the_tree_loads_children_when_a_row_first_opens(cx: &mut TestAppContext) {
    let (window, view) = open(Screen::Main, cx);
    let contexts = view.read_with(cx, |view, _| view.contexts.clone());
    let selected = |cx: &mut TestAppContext| {
        contexts.read_with(cx, |contexts, cx| contexts.selected(cx).expect("a row"))
    };
    drive(window, cx, |window, cx| {
        contexts.focus_handle(cx).focus(window, cx);
        window.press("down", cx);
        window.press("right", cx);
    });
    drive(window, cx, |window, cx| window.press("right", cx));
    assert_eq!(selected(cx), "Context 1", "the loading row takes no focus");

    cx.executor().advance_clock(Duration::from_millis(301));
    drive(window, cx, |window, cx| window.press("right", cx));
    assert_eq!(selected(cx), "Context 1.1");
    drive(window, cx, |window, cx| window.press("left", cx));
    assert_eq!(selected(cx), "Context 1");
    drive(window, cx, |window, cx| window.press("end", cx));
    assert_eq!(selected(cx), "Context 12");
    drive(window, cx, |window, cx| window.press("down", cx));
    assert_eq!(selected(cx), "Context 12", "the selection doesn't wrap");
    drive(window, cx, |window, cx| window.press("home", cx));
    assert_eq!(selected(cx), "All contexts");
}

#[gpui_kit::test]
fn the_list_moves_by_key_and_builds_only_the_rows_in_view(cx: &mut TestAppContext) {
    let (window, view) = open(Screen::Main, cx);
    let documents = view.read_with(cx, |view, _| view.documents.clone());
    cx.update(|cx| documents.update(cx, |documents, cx| documents.take_built(cx)));
    let mut press = |key: &str| {
        drive(window, cx, |window, cx| {
            documents.focus_handle(cx).focus(window, cx);
            window.press(key, cx);
            window.render_frame(cx);
        });
        let row = documents.read_with(cx, |documents, cx| documents.selected(cx));
        let built = cx.update(|cx| documents.update(cx, |documents, cx| documents.take_built(cx)));
        assert!(built < 500, "{key} built {built} rows");
        row.expect("a row is selected")
    };
    assert_eq!(press("down"), 1);
    assert_eq!(press("end"), fixture::ROWS - 1);
    assert_eq!(press("down"), fixture::ROWS - 1);
    assert!(press("pageup") < fixture::ROWS - 10);
    assert_eq!(press("home"), 0);
    assert_eq!(press("up"), 0);
    assert!(press("pagedown") > 10);
}

#[gpui_kit::test]
fn enter_sends_and_shift_enter_breaks_the_line(cx: &mut TestAppContext) {
    let (window, view) = open(Screen::Main, cx);
    let answer = view.read_with(cx, |view, _| view.answer.clone());
    drive(window, cx, |window, cx| {
        answer.focus_handle(cx).focus(window, cx);
        window.input("one", cx);
        window.press("shift-enter", cx);
        window.input("two", cx);
        window.press("enter", cx);
    });
    answer.read_with(cx, |answer, cx| {
        assert_eq!(answer.sent(), ["one\ntwo"]);
        assert_eq!(answer.draft(cx), "");
    });
}

#[gpui_kit::test]
fn the_dialog_keeps_focus_and_gives_it_back(cx: &mut TestAppContext) {
    let (window, _) = open(Screen::Main, cx);
    drive(window, cx, |window, cx| window.click("new-context", cx));
    drive(window, cx, |window, cx| {
        window.render_frame(cx);
        window.input("Invoices", cx);
        window.render_frame(cx);
    });
    for key in ["tab", "tab", "tab", "tab", "shift-tab"] {
        drive(window, cx, |window, cx| {
            window.press(key, cx);
            window.render_frame(cx);
            for outside in ["new-context", "theme", "send"] {
                let focused = window.find(outside).focused();
                assert_ne!(focused, Some(true), "{key} left the dialog for {outside}");
            }
        });
    }
    drive(window, cx, |window, cx| window.press("escape", cx));
    cx.executor().advance_clock(Duration::from_secs(1));
    drive(window, cx, |window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("create").is_none(), "Escape closed it");
        assert_eq!(window.find("new-context").focused(), Some(true));
    });
}

#[gpui_kit::test]
fn space_and_enter_press_the_dialog_button_in_focus(cx: &mut TestAppContext) {
    let created = || Outcome::Created("Invoices".into());
    let mut wrong = Vec::new();
    for (name, tabs, key, expected) in [
        ("Invoices", 0, "enter", Some(created())),
        ("Invoices", 1, "space", Some(Outcome::Cancelled)),
        ("Invoices", 1, "enter", Some(Outcome::Cancelled)),
        ("Invoices", 2, "space", Some(created())),
        ("Invoices", 2, "enter", Some(created())),
        ("Invoices", 3, "space", Some(Outcome::Cancelled)),
        ("Invoices", 3, "enter", Some(Outcome::Cancelled)),
        ("", 0, "enter", None),
        ("", 1, "enter", Some(Outcome::Cancelled)),
        ("", 2, "enter", Some(Outcome::Cancelled)),
    ] {
        let (window, view) = open(Screen::Dialog, cx);
        drive(window, cx, |window, cx| {
            window.render_frame(cx);
            window.input(name, cx);
            window.render_frame(cx);
        });
        for _ in 0..tabs {
            drive(window, cx, |window, cx| window.press("tab", cx));
        }
        drive(window, cx, |window, cx| window.press(key, cx));
        let outcomes = view.read_with(cx, |view, _| view.outcomes.clone());
        if outcomes.as_slice() != expected.as_slice() {
            wrong.push(format!(
                "{key} after {tabs} tabs, named {name:?}: {outcomes:?}"
            ));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[gpui_kit::test]
fn a_selection_survives_the_stream(cx: &mut TestAppContext) {
    let (window, view) = open(Screen::Live, cx);
    let answer = view.read_with(cx, |view, _| view.answer.clone());
    cx.executor().advance_clock(Duration::from_millis(1000));
    cx.run_until_parked();
    drive(window, cx, |window, cx| {
        window.render_frame(cx);
        window.drag(point(px(680.), px(100.)), point(px(1100.), px(240.)), cx);
    });
    let before = answer.read_with(cx, |answer, cx| answer.selection(cx));
    assert!(
        before.lines().count() > 1,
        "the drag crossed blocks: {before:?}"
    );
    for _ in 0..20 {
        cx.executor().advance_clock(HOLD);
        cx.run_until_parked();
        drive(window, cx, |window, cx| window.render_frame(cx));
    }
    let after = answer.read_with(cx, |answer, cx| answer.selection(cx));
    assert_eq!(after, before);
}

#[test]
fn each_screen_has_a_region_for_a_narrow_window() {
    let region = |name: &str| name.parse::<Screen>().map(Screen::region);
    assert_eq!(region("main"), Ok(Region::Tree));
    assert_eq!(region("list-end"), Ok(Region::List));
    assert_eq!(region("live"), Ok(Region::Answer));
    assert!(region("nowhere").is_err());
}

#[test]
fn the_fixture_matches_the_spec() {
    assert_eq!(fixture::context_name("7").chars().count(), 120);
    assert_eq!(fixture::ANSWER.chars().count(), 1158);
    assert_eq!(fixture::chunks().concat(), fixture::ANSWER.repeat(5));
}
