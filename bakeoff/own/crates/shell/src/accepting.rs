//! The Enter that accepts composed text.

use crate::Compose;
use std::time::{Duration, Instant};
use ui_events::keyboard::{Key, KeyState, KeyboardEvent, NamedKey};

/// Some input methods, Hangul among them, commit their text and then pass on the Enter that accepted
/// it. The two arrive within a millisecond, which no person's second press does.
const TOGETHER: Duration = Duration::from_millis(15);

/// Tells an Enter that accepts composed text from one that is meant for the program.
#[derive(Debug, Default)]
pub struct Accepting {
    composing: bool,
    ended: Option<Instant>,
    holding: bool,
}

impl Accepting {
    /// Follows the input method.
    pub fn compose(&mut self, event: &Compose, now: Instant) {
        match event {
            Compose::Preedit { text, .. } if !text.is_empty() => self.composing = true,
            Compose::Commit(_) => {
                self.composing = false;
                self.ended = Some(now);
            }
            Compose::Preedit { .. } | Compose::Stopped => {
                if std::mem::take(&mut self.composing) {
                    self.ended = Some(now);
                }
            }
            Compose::Started => {}
        }
    }

    /// Whether this key belongs to the input method: an Enter that accepts its text, with or without
    /// modifiers, and that press's repeats and release.
    pub fn takes(&mut self, key: &KeyboardEvent, now: Instant) -> bool {
        if key.key != Key::Named(NamedKey::Enter) {
            return false;
        }
        match key.state {
            KeyState::Up => std::mem::take(&mut self.holding),
            KeyState::Down if key.repeat => self.holding,
            KeyState::Down => {
                let just_ended = self
                    .ended
                    .is_some_and(|ended| now.duration_since(ended) < TOGETHER);
                self.holding = self.composing || just_ended;
                self.holding
            }
        }
    }
}
