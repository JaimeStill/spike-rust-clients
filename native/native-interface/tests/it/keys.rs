//! What a key means at each kind of control, what a press means on a page, and what a tool is told of a control.

use native_interface::aria::{Action, Live, Role};
use native_interface::{
    Control, Key, Kind, Modifiers, Place, Press, SelectOption, Shortcut, Slider, Stop, Tells, route,
};

type C = &'static str;

const CONTROL: Modifiers = Modifiers {
    control: true,
    ..Modifiers::NONE
};
const META: Modifiers = Modifiers {
    meta: true,
    ..Modifiers::NONE
};
const SHIFT: Modifiers = Modifiers {
    shift: true,
    ..Modifiers::NONE
};

/// What a press means where the focus is on a control of this kind, on a page with a way out and three shortcuts.
fn means(kind: &Kind<C>, press: Press) -> Option<C> {
    let place = Place {
        kind: kind.clone(),
        leave: Some("leave"),
        hears_shortcuts: true,
    };
    let shortcuts = [('n', "new"), ('/', "find"), ('H', "back")];
    let shortcuts = shortcuts.map(|(character, command)| Shortcut { character, command });
    route(&press, &place, &shortcuts)
}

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

fn choice(chosen: Option<usize>, keys: Vec<(Key, Option<C>)>) -> Kind<C> {
    let options = ["one", "two", "three"].map(|it| (it.to_owned(), it));
    Kind::Choice {
        chosen,
        options: options.into(),
        keys,
    }
}

#[test]
fn each_kind_is_pressed_by_its_own_keys() {
    let check = Kind::Check {
        checked: false,
        toggle: "go",
    };
    let area = Kind::Area {
        submit: "go",
        urgent: "now",
    };
    let row = Kind::Row {
        activate: Some("go"),
        moves: vec![(Key::Down, "next")],
        acts: vec![(Key::Right, "open")],
    };
    let field = Kind::Field { submit: "go" };
    let keys = [Key::Enter, Key::Space, Key::Down, Key::Right];
    let cases = [
        (Kind::Inert, [None; 4]),
        (Kind::Button("go"), [Some("go"), Some("go"), None, None]),
        (Kind::Link("go"), [Some("go"), None, None, None]),
        (check, [None, Some("go"), None, None]),
        (field, [Some("go"), None, None, None]),
        (area.clone(), [Some("go"), None, None, None]),
        (Kind::Lines, [None; 4]),
        (
            row.clone(),
            [Some("go"), Some("go"), Some("next"), Some("open")],
        ),
    ];
    for (kind, due) in cases {
        assert_eq!(keys.map(|key| means(&kind, key.into())), due, "{kind:?}");
        let clicked = kind.click().is_some();
        assert_eq!(
            clicked,
            !kind.takes_text() && due[..2] != [None; 2],
            "{kind:?}"
        );
    }
    // Held, a key goes on to the next row, and never does a thing twice.
    assert_eq!(means(&row, held(Key::Down)), Some("next"));
    assert_eq!(means(&row, held(Key::Right)), None);
    assert!(row.moves_on(Key::Down) && !row.moves_on(Key::Right));
    // Control or Command with Enter, and neither with another held.
    assert_eq!(means(&area, with(Key::Enter, CONTROL)), Some("now"));
    assert_eq!(means(&area, with(Key::Enter, META)), Some("now"));
    for modifiers in [
        SHIFT,
        Modifiers {
            meta: true,
            ..CONTROL
        },
        Modifiers {
            shift: true,
            ..CONTROL
        },
        Modifiers {
            alt: true,
            ..CONTROL
        },
    ] {
        assert_eq!(means(&area, with(Key::Enter, modifiers)), None);
    }
}

#[test]
fn an_arrow_chooses_the_next_option_and_goes_round() {
    let after = |chosen, key: Key| means(&choice(chosen, vec![]), key.into());
    assert_eq!(after(Some(0), Key::Down), Some("two"));
    assert_eq!(after(Some(1), Key::Right), Some("three"));
    assert_eq!(after(Some(2), Key::Down), Some("one"));
    assert_eq!(after(Some(2), Key::Up), Some("two"));
    assert_eq!(after(Some(0), Key::Left), Some("three"));
    // While none is chosen the first has the focus, and Space chooses it.
    assert_eq!(after(None, Key::Space), Some("one"));
    assert_eq!(after(None, Key::Down), Some("two"));
    assert_eq!(after(Some(0), Key::Space), None);
    let alone = Kind::Choice {
        chosen: Some(0),
        options: vec![("one".to_owned(), "one")],
        keys: vec![],
    };
    assert_eq!(means(&alone, Key::Down.into()), None);
}

#[test]
fn a_choice_s_own_keys_come_before_its_arrows() {
    let keys = vec![(Key::Up, Some("row above")), (Key::Left, None)];
    let kind = choice(Some(1), keys);
    assert_eq!(means(&kind, Key::Up.into()), Some("row above"));
    assert_eq!(means(&kind, Key::Left.into()), None);
    assert_eq!(means(&kind, Key::Down.into()), Some("three"));
}

#[test]
fn a_letter_stands_for_an_arrow_where_none_are_typed() {
    let arrows = [
        ('h', Key::Left),
        ('j', Key::Down),
        ('k', Key::Up),
        ('l', Key::Right),
    ];
    let (submit, urgent) = ("send", "now");
    let toggle = "check";
    let slider = Slider {
        now: 5.0,
        ends: (0.0, 10.0),
        step: 1.0,
        leap: 2.0,
        said: String::new(),
        runs: false,
        tells: Tells::AsItMoves,
    };
    let steer = [
        Kind::Inert,
        Kind::Button("go"),
        Kind::Link("go"),
        Kind::Check {
            checked: false,
            toggle,
        },
        choice(None, vec![]),
        Kind::Slider(slider),
        Kind::Row {
            activate: None,
            moves: vec![],
            acts: vec![],
        },
    ];
    let options = vec![SelectOption::new("one", "one")];
    let take_letters = [
        Kind::Field { submit },
        Kind::Area { submit, urgent },
        Kind::Lines,
        Kind::Select {
            chosen: None,
            options,
        },
    ];
    let all = steer.iter().map(|it| (it, true));
    for (kind, is_steered) in all.chain(take_letters.iter().map(|it| (it, false))) {
        for (letter, arrow) in arrows {
            // Caps Lock changes nothing, and a key that is held down goes on as one.
            for typed in [letter, letter.to_ascii_uppercase()] {
                let held = held(Key::Char(typed));
                let key = if is_steered { arrow } else { held.key };
                assert_eq!(kind.steered(held), Press { key, ..held }, "{kind:?}");
            }
            for modifiers in [SHIFT, CONTROL, META] {
                let press = with(Key::Char(letter), modifiers);
                assert_eq!(kind.steered(press), press, "{kind:?}");
            }
        }
        for key in [Key::Char('g'), Key::Down, Key::Space] {
            assert_eq!(kind.steered(key.into()), key.into(), "{kind:?}");
        }
    }
}

#[test]
fn a_shortcut_is_heard_where_letters_aren_t_typed_and_with_nothing_held() {
    let button = Kind::Button("go");
    assert_eq!(means(&button, Key::Char('n').into()), Some("new"));
    // Caps Lock changes nothing, and Shift says that another key was meant, but for a sign that needs it.
    assert_eq!(means(&button, Key::Char('N').into()), Some("new"));
    assert_eq!(means(&button, with(Key::Char('N'), SHIFT)), None);
    assert_eq!(means(&button, with(Key::Char('/'), SHIFT)), Some("find"));
    let alt = Modifiers {
        alt: true,
        ..Modifiers::NONE
    };
    for modifiers in [CONTROL, META, alt] {
        assert_eq!(means(&button, with(Key::Char('/'), modifiers)), None);
    }
    // An uppercase one is held with Shift, whatever Caps Lock makes of it.
    for typed in ['H', 'h'] {
        assert_eq!(means(&button, with(Key::Char(typed), SHIFT)), Some("back"));
        assert_eq!(means(&button, Key::Char(typed).into()), None);
    }
    let field = Kind::Field { submit: "go" };
    let one_of_three = choice(None, vec![]);
    for (kind, new) in [
        (field, None),
        (Kind::Lines, None),
        (one_of_three, Some("new")),
    ] {
        assert_eq!(means(&kind, Key::Char('n').into()), new, "{kind:?}");
        assert_eq!(means(&kind, Key::Escape.into()), Some("leave"), "{kind:?}");
    }
    let place = Place {
        kind: button,
        leave: None,
        hears_shortcuts: false,
    };
    let (character, command) = ('n', "new");
    let shortcut = Shortcut { character, command };
    assert_eq!(route(&Key::Char('n').into(), &place, &[shortcut]), None);
}

#[test]
fn a_key_that_an_input_method_used_means_nothing() {
    let press = Press {
        composed: true,
        ..Key::Enter.into()
    };
    assert_eq!(means(&Kind::Button("go"), press), None);
}

#[test]
fn a_select_sends_only_an_option_that_isn_t_chosen_already() {
    let options = ["one", "two"].map(|it| SelectOption::new(it, it));
    let kind = Kind::Select {
        chosen: Some(0),
        options: options.into(),
    };
    assert_eq!(kind.pick(0), None);
    assert_eq!(kind.pick(1), Some(&"two"));
    assert_eq!(kind.pick(2), None);
    assert_eq!(choice(Some(0), vec![]).pick(0), Some(&"one"));
}

/// A menu's button leaves the letters to the page, and none of its actions is the chosen one. What is refused sends nothing.
#[test]
fn a_menu_is_opened_by_its_keys_and_sends_what_is_picked_unless_it_is_refused() {
    let mut options = ["one", "two"].map(|it| SelectOption::new(it, it));
    options[1].refused = Some("Not now.".to_owned());
    let options = Vec::from(options);
    let menu = Kind::Menu {
        options: options.clone(),
    };
    assert_eq!(
        [0, 1, 2].map(|it| menu.pick(it)),
        [Some(&"one"), None, None]
    );
    let select = Kind::Select {
        chosen: None,
        options,
    };
    for key in [Key::Enter, Key::Space, Key::Down, Key::Up] {
        assert!(menu.opened_by(&key.into()), "{key:?}");
    }
    let letter = Key::Char('t').into();
    assert!(!menu.opened_by(&letter) && select.opened_by(&letter));
    assert!(!Kind::Button("go").opened_by(&Key::Enter.into()));

    let button = Control::new("More actions", menu);
    let node = button.node();
    assert!(node.opens_menu && node.role == Role::Button);
    assert_eq!(node.expanded, Some(false));
    assert!(node.actions.contains(&Action::Expand));
}

#[test]
fn a_tool_is_told_what_a_control_is_and_what_it_can_do() {
    let said = Control::<C>::inert("Saved", Role::Text).node();
    assert_eq!((said.label, said.value), (None, Some("Saved".into())));
    assert_eq!(Role::Status.live(), Some(Live::Polite));
    assert_eq!(Role::Alert.live(), Some(Live::Assertive));
    assert_eq!(Role::Text.live(), None);
    let dialog = Control::<C>::inert("Delete it?", Role::Dialog);
    assert!(dialog.node().modal && !dialog.takes_focus());
    assert_eq!(dialog.node().label.as_deref(), Some("Delete it?"));
    assert!(dialog.node().actions.is_empty());

    let mut save = Control::button("Save", "save");
    save.about = Some("To the server.".to_owned());
    assert!(save.takes_focus());
    assert_eq!(save.node().actions, [Action::Focus, Action::Click]);
    assert_eq!(save.node().description.as_deref(), Some("To the server."));
    save.refused = Some("Nothing has changed.".to_owned());
    let refused = save.node();
    assert!(refused.disabled && !refused.actions.contains(&Action::Click));
    let both = "Nothing has changed. To the server.";
    assert_eq!(refused.description.as_deref(), Some(both));
    save.stop = Stop::Never;
    assert!(save.node().actions.is_empty());
}
