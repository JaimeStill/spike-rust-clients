//! A select's list while it is open: what each key does to it, how letters find an option, and what becomes of the active one
//! as the options change.

use native_interface::{Key, Modifiers, Press, SelectOption, Selected, Selecting, Short, opens};

const NAMES: [&str; 5] = ["Apple", "Apricot", "Banana", "Blue berry", "Black"];
const ALT: Modifiers = Modifiers {
    alt: true,
    ..Modifiers::NONE
};
const CONTROL: Modifiers = Modifiers {
    control: true,
    ..Modifiers::NONE
};

fn with(key: Key, modifiers: Modifiers) -> Press {
    Press {
        modifiers,
        ..key.into()
    }
}

fn held(key: Key) -> Press {
    Press {
        repeated: true,
        ..key.into()
    }
}

/// The list as it opens at an option.
fn at(chosen: usize) -> Selecting {
    Selecting::open(None, 0.0, &NAMES, Some(chosen))
}

/// The active option once these letters are typed, each at its time.
fn typed(open: &mut Selecting, letters: &[(char, f64)]) -> Option<usize> {
    for (letter, now) in letters {
        let press = Press::from(match letter {
            ' ' => Key::Space,
            letter => Key::Char(*letter),
        });
        assert_eq!(open.press(&press, *now, &NAMES), Selected::Stays);
    }
    open.active()
}

#[test]
fn a_closed_select_opens_by_what_a_browser_s_does() {
    for key in [Key::Enter, Key::Space, Key::Up, Key::Down, Key::Char('b')] {
        assert!(opens(&key.into()), "{key:?}");
        assert!(!opens(&held(key)) && !opens(&with(key, CONTROL)), "{key:?}");
    }
    assert!(opens(&with(Key::Down, ALT)) && !opens(&with(Key::Enter, ALT)));
    let shift = Modifiers {
        shift: true,
        ..Modifiers::NONE
    };
    assert!(opens(&with(Key::Char('B'), shift)) && !opens(&with(Key::Down, shift)));
    assert!(!opens(&with(Key::Enter, shift)) && !opens(&with(Key::Char('b'), ALT)));
    assert!(!opens(&Key::Home.into()) && !opens(&Key::Escape.into()));
}

#[test]
fn an_option_says_more_the_more_room_there_is() {
    let mut option = SelectOption::new("Session 4", ());
    assert_eq!(option.shown().to_string(), "Session 4");
    option.state = Some("Running".to_owned());
    option.about = Some("Since noon".to_owned());
    option.short = Some(Short {
        before: "\u{201c}".to_owned(),
        name: "4".to_owned(),
        after: "\u{201d}".to_owned(),
    });
    assert_eq!(option.shown().to_string(), "\u{201c}4\u{201d}");
    assert_eq!(option.value(), "Session 4 \u{b7} Running");
    assert_eq!(option.said(), "Session 4 \u{b7} Running \u{b7} Since noon");
}

#[test]
fn keys_move_the_active_option_and_choose_nothing() {
    let moves = [
        (2, Key::Down, 3),
        (4, Key::Down, 4),
        (2, Key::Up, 1),
        (0, Key::Up, 0),
        (2, Key::Home, 0),
        (2, Key::End, 4),
        (0, Key::PageDown, 4),
        (4, Key::PageUp, 0),
    ];
    for (from, key, to) in moves {
        let mut open = at(from);
        assert_eq!(open.press(&key.into(), 0.0, &NAMES), Selected::Stays);
        assert_eq!(open.active(), Some(to), "{key:?} from {from}");
    }
    let many: Vec<String> = (0..30).map(|it| format!("{it}")).collect();
    let many: Vec<&str> = many.iter().map(String::as_str).collect();
    let mut open = Selecting::open(None, 0.0, &many, Some(15));
    open.press(&Key::PageDown.into(), 0.0, &many);
    assert_eq!(open.active(), Some(25));
    open.press(&Key::PageUp.into(), 0.0, &many);
    open.press(&Key::PageUp.into(), 0.0, &many);
    assert_eq!(open.active(), Some(5));
}

#[test]
fn enter_space_and_alt_with_up_choose_and_escape_only_closes() {
    let press = |press: Press| at(1).press(&press, 5.0, &NAMES);
    assert_eq!(press(Key::Enter.into()), Selected::Chooses);
    assert_eq!(press(Key::Space.into()), Selected::Chooses);
    assert_eq!(press(with(Key::Up, ALT)), Selected::Chooses);
    assert_eq!(press(Key::Escape.into()), Selected::Closes);
    // The key that opened the list, held on, doesn't choose; nor does one that an input method used.
    assert_eq!(press(held(Key::Enter)), Selected::Stays);
    let composed = Press {
        composed: true,
        ..Key::Enter.into()
    };
    assert_eq!(press(composed), Selected::Stays);
    assert_eq!(press(with(Key::Char('c'), CONTROL)), Selected::Passes);
    let meta = Modifiers {
        meta: true,
        ..Modifiers::NONE
    };
    assert_eq!(press(with(Key::Char('c'), meta)), Selected::Passes);
    let mut open = at(1);
    assert_eq!(
        open.press(&with(Key::Down, ALT), 0.0, &NAMES),
        Selected::Stays
    );
    assert_eq!(open.active(), Some(1));
}

#[test]
fn letters_find_the_option_that_begins_with_them() {
    // The same letter goes from one to the next, and round.
    assert_eq!(typed(&mut at(2), &[('b', 9.0)]), Some(3));
    assert_eq!(typed(&mut at(2), &[('b', 9.0), ('b', 9.5)]), Some(4));
    assert_eq!(typed(&mut at(4), &[('B', 9.0)]), Some(2));
    // More of them stay where they fit, a space among them, until a pause.
    assert_eq!(typed(&mut at(0), &[('b', 9.0), ('l', 9.5)]), Some(3));
    assert_eq!(
        typed(&mut at(0), &[('b', 9.0), ('l', 9.5), ('a', 10.0)]),
        Some(4)
    );
    let blue = [
        ('b', 9.0),
        ('l', 9.1),
        ('u', 9.2),
        ('e', 9.3),
        (' ', 9.4),
        ('b', 9.5),
    ];
    assert_eq!(typed(&mut at(0), &blue), Some(3));
    assert_eq!(typed(&mut at(0), &[('b', 9.0), ('a', 9.75)]), Some(2));
    assert_eq!(typed(&mut at(3), &[('b', 9.0), ('a', 9.8)]), Some(0));
    // What begins no option leaves the active one.
    assert_eq!(typed(&mut at(3), &[('x', 9.0)]), Some(3));
    let by = Selecting::open(Some(&Key::Char('b').into()), 9.0, &NAMES, None);
    assert_eq!(by.active(), Some(2));
}

#[test]
fn an_option_that_goes_can_t_be_chosen_until_a_person_has_seen_which_is_active_now() {
    let mut open = at(2);
    // It is found again where it stands now.
    open.follow(&["New", "Apple", "Apricot", "Banana"]);
    assert_eq!(open.active(), Some(3));
    let less = ["New", "Apple"];
    open.follow(&less);
    assert_eq!(open.active(), None);
    assert_eq!(open.press(&Key::Enter.into(), 5.0, &less), Selected::Stays);
    assert_eq!(open.press(&with(Key::Up, ALT), 5.0, &less), Selected::Stays);
    open.settle(&less);
    assert_eq!(open.active(), Some(1));
    open.settle(&less);
    assert_eq!(
        open.press(&Key::Enter.into(), 5.0, &less),
        Selected::Chooses
    );
    assert_eq!(Selecting::open(None, 0.0, &[], None).active(), None);
}
