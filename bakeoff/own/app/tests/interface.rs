//! Each control does one thing for one press, and the keyboard is never lost.

mod common;

use accesskit::Action;
use bakeoff_own::{Options, Outcome, Screen};
use common::Person;
use kurbo::Point;
use own_tree::widget::Modifiers;
use std::time::Duration;

fn created(name: &str) -> Outcome {
    Outcome::Created(name.to_owned())
}

fn sent(text: &str) -> Outcome {
    Outcome::Sent(text.to_owned())
}

#[test]
fn enter_and_space_press_every_button_of_the_dialog() {
    for key in ["Enter", " "] {
        for (button, outcome) in [
            ("Cancel", Outcome::Cancelled),
            ("Create", created("Contracts")),
        ] {
            let mut person = Person::on(Screen::Main);
            person.tab_to("New context");
            person.key(key);
            assert_eq!(person.focused(), "Name", "{key:?} opens the dialog");
            person.text("Contracts");
            person.tab_to(button);
            person.key(key);
            assert_eq!(person.outcomes, [outcome], "{key:?} on {button}");
            assert!(!person.tree().has("Cancel"));
            assert_eq!(person.focused(), "New context");
        }
    }
}

#[test]
fn clicks_press_the_buttons_of_the_dialog() {
    for (button, outcome) in [("Cancel", Outcome::Cancelled), ("Create", created("a b"))] {
        let mut person = Person::on(Screen::Main);
        let open = person.tree().bounds("New context").center();
        person.click(open);
        person.text("a b");
        let at = person.tree().bounds(button).center();
        person.click(at);
        assert_eq!(person.outcomes, [outcome]);
        assert_eq!(person.focused(), "New context");
    }
}

#[test]
fn enter_in_the_name_creates_and_a_blank_name_stays() {
    let mut person = Person::on(Screen::Main);
    person.tab_to("New context");
    person.key("Enter");
    person.key("Enter");
    person.key(" ");
    person.key("Enter");
    assert_eq!(person.outcomes, []);
    assert_eq!(person.focused(), "Name");
    person.tab_to("Create");
    person.key("Enter");
    assert_eq!(
        (person.focused(), person.outcomes.len()),
        ("Name".to_owned(), 0)
    );
    person.text("x");
    person.key("Enter");
    assert_eq!(person.outcomes, [created("x")]);
}

#[test]
fn one_press_acts_once_however_long_it_is_held() {
    for key in ["Enter", " "] {
        let mut person = Person::on(Screen::Main);
        person.tab_to("New context");
        person.key(key);
        person.text("draft");
        person.tab_to("Cancel");
        person.key(key);
        person.outcomes.clear();
        person.down(key);
        for _ in 0..30 {
            person.repeat(key);
        }
        person.up(key);
        assert_eq!(
            person.focused(),
            "Name",
            "the dialog opens with its draft and stays"
        );
        assert_eq!(person.outcomes, [], "holding {key:?}");
        person.tab_to("Cancel");
        person.down(key);
        for _ in 0..30 {
            person.repeat(key);
        }
        person.up(key);
        assert_eq!(person.outcomes, [Outcome::Cancelled]);
        assert_eq!(
            person.focused(),
            "New context",
            "the dialog doesn't open again"
        );
    }
}

#[test]
fn a_cancelled_draft_is_kept_and_a_created_one_is_not() {
    let mut person = Person::on(Screen::Main);
    person.tab_to("New context");
    person.key("Enter");
    person.text("Contracts");
    person.key("Escape");
    assert_eq!(person.outcomes, [Outcome::Cancelled]);
    assert_eq!(person.focused(), "New context");
    person.key("Enter");
    person.key("Enter");
    assert_eq!(person.outcomes[1..], [created("Contracts")]);
    person.key("Enter");
    person.key("Enter");
    assert_eq!(person.outcomes.len(), 2, "the next dialog starts empty");
}

#[test]
fn tab_stays_in_the_dialog_both_ways() {
    let mut person = Person::on(Screen::Dialog);
    let mut seen = Vec::new();
    for _ in 0..4 {
        seen.push(person.focused());
        person.key("Tab");
    }
    assert_eq!(seen, ["Name", "Cancel", "Create", "Name"]);
    person.with(Modifiers::SHIFT, "Tab");
    person.with(Modifiers::SHIFT, "Tab");
    assert_eq!(person.focused(), "Create");
}

#[test]
fn a_press_beside_the_dialog_leaves_its_keyboard_alone() {
    let mut person = Person::on(Screen::Dialog);
    for at in [
        Point::new(20.0, 200.0),
        Point::new(640.0, 290.0),
        Point::new(1100.0, 26.0),
    ] {
        person.click(at);
        assert_eq!(person.focused(), "Name", "after a press at {at:?}");
    }
    person.key("Escape");
    assert_eq!(person.outcomes, [Outcome::Cancelled]);
}

#[test]
fn tab_reaches_every_control_in_the_order_they_show() {
    let mut person = Person::on(Screen::Main);
    let mut names = Vec::new();
    for _ in 0..7 {
        person.key("Tab");
        names.push(person.focused());
    }
    let expected = [
        "New context",
        "Dark theme",
        "Conversation",
        "the carrier agreement",
        "Message",
        "Jump to latest",
        "Send",
    ];
    // The link is at the end, so going to it brings the end into view, and the button there goes.
    let shown: Vec<_> = expected
        .into_iter()
        .filter(|name| *name != "Jump to latest")
        .collect();
    assert_eq!(names[..6], shown);
}

#[test]
fn a_link_is_followed_by_key_and_by_click() {
    let opened = Outcome::Opened("item:carrier".to_owned());
    for key in ["Enter", " "] {
        let mut person = Person::on(Screen::Main);
        person.tab_to("the carrier agreement");
        person.key(key);
        assert_eq!(person.outcomes, std::slice::from_ref(&opened));
        let link = person.tree().bounds("the carrier agreement");
        assert!(
            link.y0 > 50.0 && link.y1 < 620.0,
            "the link is in view: {link:?}"
        );
        person.click(link.center());
        assert_eq!(person.outcomes.len(), 2);
        person.drag(link.center(), link.center() + (30.0, 0.0));
        assert_eq!(
            person.outcomes.len(),
            2,
            "selecting in a link doesn't follow it"
        );
    }
}

#[test]
fn a_link_keeps_the_keyboard_while_the_answer_grows() {
    let mut person = Person::on(Screen::Live);
    person.pass(Duration::from_millis(1600));
    person.tab_to("the carrier agreement");
    let focus = person.focus_id();
    for _ in 0..20 {
        person.pass(Duration::from_millis(48));
    }
    assert_eq!(person.focus_id(), focus);
}

#[test]
fn send_keeps_the_keyboard_and_enter_sends_once() {
    let mut person = Person::on(Screen::Main);
    person.tab_to("Message");
    person.text("first");
    person.tab_to("Send");
    person.key("Enter");
    assert_eq!(person.outcomes, [sent("first")]);
    assert_eq!(person.focused(), "Send");
    person.key(" ");
    assert_eq!(person.outcomes.len(), 1, "there is nothing more to send");
    person.tab_to("Message");
    person.text("a");
    person.with(Modifiers::SHIFT, "Enter");
    person.text("b");
    person.down("Enter");
    person.repeat("Enter");
    person.up("Enter");
    assert_eq!(person.outcomes[1..], [sent("a\nb")]);
    assert_eq!(person.focused(), "Message");
}

#[test]
fn the_keyboard_moves_on_when_a_button_goes() {
    for key in ["Enter", " "] {
        let mut person = Person::on(Screen::Main);
        person.tab_to("Message");
        person.key("Tab");
        assert_eq!(person.focused(), "Send", "the link scrolled to the end");
        person.scroll(Point::new(600.0, 300.0), 30.0);
        person.with(Modifiers::SHIFT, "Tab");
        assert_eq!(person.focused(), "Jump to latest");
        person.down(key);
        assert!(!person.tree().has("Jump to latest"));
        assert_eq!(person.focused(), "Send");
        person.repeat(key);
        person.up(key);
        assert_eq!(person.outcomes, []);
    }
}

#[test]
fn composed_text_is_sent_only_once_accepted() {
    let mut person = Person::on(Screen::Main);
    person.tab_to("Message");
    person.compose("ni");
    person.compose("nihao");
    person.key("Enter");
    person.with(Modifiers::SHIFT, "Enter");
    assert_eq!(person.outcomes, []);
    person.commit("你好");
    person.compose("가");
    person.compose("");
    person.compose("나");
    person.commit("나");
    person.key("Enter");
    assert_eq!(person.outcomes, [sent("你好나")]);
}

#[test]
fn text_under_composition_is_kept_wherever_the_person_goes() {
    type Leave = fn(&mut Person);
    let ways: [(&str, Leave); 6] = [
        ("Send", |person| {
            let at = person.tree().bounds("Send").center();
            person.click(at);
        }),
        ("Send by a tool", |person| person.act("Send", Action::Click)),
        ("Tab", |person| {
            person.key("Tab");
            person.key("Enter");
        }),
        ("the answer", |person| {
            person.click(Point::new(600.0, 300.0))
        }),
        ("blank space", |person| {
            person.click(Point::new(300.0, 20.0))
        }),
        ("the field itself", |person| {
            let at = person.tree().bounds("Message").center();
            person.click(at);
        }),
    ];
    for (name, leave) in ways {
        let mut person = Person::on(Screen::Main);
        person.tab_to("Message");
        person.text("a ");
        person.compose("nihao");
        leave(&mut person);
        if person.outcomes.is_empty() {
            let at = person.tree().bounds("Send").center();
            person.click(at);
        }
        assert_eq!(person.outcomes, [sent("a nihao")], "{name}");
        person.tab_to("Message");
        person.text("b");
        person.key("Enter");
        assert_eq!(person.outcomes[1..], [sent("b")], "{name}");
    }
}

#[test]
fn a_draft_stays_when_enter_is_for_something_else() {
    for name in [
        "New context",
        "Dark theme",
        "Conversation",
        "the carrier agreement",
    ] {
        for key in ["Enter", " "] {
            let mut person = Person::on(Screen::Main);
            person.tab_to("Message");
            person.text("a draft");
            person.tab_to(name);
            person.key(key);
            let is_sent = |outcome: &Outcome| matches!(outcome, Outcome::Sent(_));
            assert!(!person.outcomes.iter().any(is_sent), "{name}");
        }
    }
}

#[test]
fn resizing_keeps_a_focused_link_in_view() {
    let options = Options {
        screen: Screen::Main,
        earlier: 4,
        split: true,
        ..Options::default()
    };
    let mut person = Person::at(options, (1280, 720));
    person.tab_to("Conversation");
    person.key("Tab");
    person.key("Tab");
    for (width, height) in [(390, 720), (320, 400), (1280, 900), (720, 500), (1280, 300)] {
        person.resize(width, height);
        assert_eq!(person.focused(), "the carrier agreement");
        let tree = person.tree();
        let (link, view) = (tree.place(tree.0.focus), tree.bounds("Conversation"));
        let inside = link.y0 >= view.y0 && link.y1 <= view.y1;
        assert!(inside, "{link:?} in {view:?} at {width} by {height}");
    }
}

#[test]
fn scrolling_to_the_end_follows_it_again() {
    let at = Point::new(600.0, 300.0);
    let ways: [&[f32]; 3] = [&[-1.0], &[3.0, -30.0], &[1.0, -1.0, -1.0]];
    for notches in ways {
        let mut person = Person::on(Screen::Live);
        person.pass(Duration::from_secs(2));
        for notch in notches {
            person.scroll(at, *notch);
        }
        for _ in 0..40 {
            person.pass(Duration::from_millis(50));
            assert!(!person.tree().has("Jump to latest"), "{notches:?}");
        }
    }
}

#[test]
fn resizing_leaves_the_focus_on_one_control_in_view() {
    for name in [
        "Message",
        "Send",
        "Jump to latest",
        "the carrier agreement",
        "New context",
    ] {
        let mut person = Person::on(Screen::Main);
        person.tab_to("Message");
        person.scroll(Point::new(600.0, 300.0), 30.0);
        person.tab_to(name);
        for (width, height) in [
            (390, 720),
            (320, 400),
            (1280, 2000),
            (720, 500),
            (1280, 720),
        ] {
            person.resize(width, height);
            let focused = person.focused();
            let tree = person.tree();
            let rect = tree.bounds(&focused);
            let inside = rect.y0 >= 0.0 && rect.y1 <= f64::from(height);
            assert!(
                inside && tree.has(&focused),
                "{name}, {focused} at {width}: {rect:?}"
            );
            if focused == "the carrier agreement" {
                let view = tree.bounds("Conversation");
                assert!(
                    rect.y0 >= view.y0 && rect.y1 <= view.y1,
                    "{rect:?} in {view:?} at {width}x{height}"
                );
            }
        }
    }
}

#[test]
fn the_view_follows_the_end_until_the_person_scrolls_up() {
    let mut person = Person::on(Screen::Live);
    person.pass(Duration::from_secs(2));
    assert!(!person.tree().has("Jump to latest"));
    person.scroll(Point::new(600.0, 300.0), 3.0);
    let tree = person.tree();
    assert!(tree.has("Jump to latest"));
    let before = tree.bounds("the carrier agreement");
    person.pass(Duration::from_secs(1));
    assert_eq!(person.tree().bounds("the carrier agreement"), before);
    person.act("Jump to latest", Action::Click);
    person.pass(Duration::from_secs(1));
    assert!(!person.tree().has("Jump to latest"));
}

#[test]
fn an_accessibility_tool_can_type_and_press() {
    let mut person = Person::on(Screen::Empty);
    let target_node = person.tree().find("Message");
    person.program.ui.access(accesskit::ActionRequest {
        action: Action::SetValue,
        target_tree: accesskit::TreeId::ROOT,
        target_node,
        data: Some(accesskit::ActionData::Value("hello".into())),
    });
    person.act("Send", Action::Click);
    assert_eq!(person.outcomes, [sent("hello")]);
}

#[test]
fn nothing_reaches_past_the_window_at_any_width() {
    for screen in [Screen::Main, Screen::Dialog] {
        for width in [320, 390, 600, 720, 800, 900, 1030, 1280, 2000] {
            let options = Options {
                screen,
                ..Options::default()
            };
            let mut person = Person::at(options, (width, 720));
            let tree = person.tree();
            let mut names = vec![
                "Send",
                "New context",
                "Message",
                "Conversation",
                "Dark theme",
            ];
            if screen == Screen::Dialog {
                names = vec!["Name", "Cancel", "Create"];
            }
            for name in names {
                let rect = tree.bounds(name);
                let inside = rect.x0 >= 0.0 && rect.x1 <= f64::from(width) && rect.y1 <= 720.0;
                assert!(inside, "{name} at {width}: {rect:?}");
            }
            if screen == Screen::Main {
                let wide = tree.bounds("Message").width();
                assert!(
                    wide >= f64::from(width - 40).min(680.0),
                    "{wide} at {width}"
                );
            }
        }
    }
}

#[test]
fn long_and_odd_names_fit_the_dialog() {
    let mut person = Person::at(
        Options {
            screen: Screen::Dialog,
            ..Options::default()
        },
        (390, 720),
    );
    let name = format!(
        "{} 東京倉庫 {}",
        "long".repeat(60),
        "with a long name ".repeat(6)
    );
    person.clipboard = format!("{name}\r\nsecond line\n");
    person.command("v");
    let tree = person.tree();
    assert!(tree.bounds("Create").y1 < 720.0 && tree.bounds("Name").height() > 100.0);
    person.key("Enter");
    assert_eq!(person.outcomes, [created(&format!("{name} second line"))]);
}
