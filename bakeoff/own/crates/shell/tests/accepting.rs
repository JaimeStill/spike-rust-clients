//! The Enter that accepts composed text never reaches the program.

use own_shell::{Accepting, Compose};
use std::time::{Duration, Instant};
use ui_events::keyboard::{Key, KeyState, KeyboardEvent, Modifiers, NamedKey};

fn enter(state: KeyState) -> KeyboardEvent {
    KeyboardEvent {
        key: Key::Named(NamedKey::Enter),
        state,
        ..Default::default()
    }
}

fn preedit(text: &str) -> Compose {
    Compose::Preedit {
        text: text.to_owned(),
        cursor: None,
    }
}

#[test]
fn an_enter_that_comes_with_the_commit_is_the_input_method_s() {
    let start = Instant::now();
    for modifiers in [Modifiers::empty(), Modifiers::SHIFT] {
        let mut accepting = Accepting::default();
        accepting.compose(&preedit("가"), start);
        accepting.compose(&preedit(""), start);
        accepting.compose(&Compose::Commit("가".to_owned()), start);
        let at = start + Duration::from_millis(1);
        let press = KeyboardEvent {
            modifiers,
            ..enter(KeyState::Down)
        };
        assert!(accepting.takes(&press, at));
        let repeat = KeyboardEvent {
            repeat: true,
            ..press
        };
        assert!(accepting.takes(&repeat, at + Duration::from_secs(1)));
        assert!(accepting.takes(&enter(KeyState::Up), at + Duration::from_secs(1)));
        assert!(!accepting.takes(&enter(KeyState::Down), at + Duration::from_secs(2)));
    }
}

#[test]
fn an_enter_while_composing_is_the_input_method_s() {
    let now = Instant::now();
    let mut accepting = Accepting::default();
    accepting.compose(&preedit("nihao"), now);
    assert!(accepting.takes(&enter(KeyState::Down), now + Duration::from_secs(5)));
}

#[test]
fn an_enter_after_the_text_is_accepted_is_the_program_s() {
    let now = Instant::now();
    let mut accepting = Accepting::default();
    assert!(!accepting.takes(&enter(KeyState::Down), now));
    accepting.compose(&preedit("nihao"), now);
    accepting.compose(&Compose::Commit("你好".to_owned()), now);
    assert!(!accepting.takes(&enter(KeyState::Down), now + Duration::from_millis(20)));
}

#[test]
fn other_keys_pass() {
    let now = Instant::now();
    let mut accepting = Accepting::default();
    accepting.compose(&preedit("ㅎ"), now);
    let letter = KeyboardEvent {
        key: Key::Character("x".into()),
        state: KeyState::Down,
        ..Default::default()
    };
    assert!(!accepting.takes(&letter, now));
}
