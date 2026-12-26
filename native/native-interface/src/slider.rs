//! A value between two ends, which a person moves: HTML's `<input type="range">`, WAI-ARIA's `slider`.

use crate::{Key, Modifiers, Press};

/// How a slider stands. What it is about is the program's: it is told each new value by [`Page::slide`](crate::Page::slide),
/// whichever way a person moved it.
#[derive(Clone, Debug, PartialEq)]
pub struct Slider {
    /// Its value: `aria-valuenow`. Where what was asked for takes a while, as a seek does, this is what was asked for from then
    /// on, or the thumb would go back until it is done.
    pub now: f64,
    /// The least it can be, and the most: `aria-valuemin` and `aria-valuemax`.
    pub ends: (f64, f64),
    /// How far an arrow goes.
    pub step: f64,
    /// How far Page Up and Page Down go.
    pub leap: f64,
    /// The value in words, as a tool says it: `aria-valuetext`.
    pub said: String,
    /// Whether it moves by itself now, as the place in a sound that plays does. A tool that reads it isn't told of that, or it
    /// would say each second of it.
    pub runs: bool,
    /// When the program is told, while it is dragged.
    pub tells: Tells,
}

/// When a program is told of a slider that is dragged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tells {
    /// As it moves, once a frame at most: where it is done at once, and a person judges by it, as by how loud it is.
    AsItMoves,
    /// Once it is let go: where each costs something, as a seek does.
    LetGo,
}

impl Slider {
    /// A value within its ends.
    pub fn within(&self, value: f64) -> f64 {
        let (least, most) = self.ends;
        // Not `clamp`, which panics where the ends are the wrong way round.
        value.min(most).max(least)
    }

    /// How far from its least to its most a value is, from 0 to 1.
    pub fn share(&self, value: f64) -> f32 {
        let (least, most) = self.ends;
        let long = most - least;
        if long > 0.0 {
            ((self.within(value) - least) / long) as f32
        } else {
            0.0
        }
    }

    /// The value at a share of the way.
    pub fn at(&self, share: f64) -> f64 {
        let (least, most) = self.ends;
        self.within(least + (most - least) * share)
    }

    /// Where a key takes it, if it is one of a slider's: the arrows, Page Up and Page Down, Home and End, also held down.
    pub fn after(&self, press: &Press) -> Option<f64> {
        if press.composed || press.modifiers != Modifiers::NONE {
            return None;
        }
        let to = match press.key {
            Key::Right | Key::Up => self.now + self.step,
            Key::Left | Key::Down => self.now - self.step,
            Key::PageUp => self.now + self.leap,
            Key::PageDown => self.now - self.leap,
            Key::Home => self.ends.0,
            Key::End => self.ends.1,
            _ => return None,
        };
        Some(self.within(to))
    }
}

#[cfg(test)]
mod tests {
    use super::{Slider, Tells};
    use crate::{Key, Modifiers, Press};

    fn slider(ends: (f64, f64)) -> Slider {
        Slider {
            now: 50.0,
            ends,
            step: 5.0,
            leap: 30.0,
            said: String::new(),
            runs: false,
            tells: Tells::LetGo,
        }
    }

    #[test]
    fn a_value_stays_within_its_ends_whatever_these_are() {
        let usual = slider((10.0, 110.0));
        assert_eq!(usual.share(35.0), 0.25);
        assert_eq!((usual.share(-9.0), usual.share(999.0)), (0.0, 1.0));
        assert_eq!(
            (usual.at(0.25), usual.at(-1.0), usual.at(2.0)),
            (35.0, 10.0, 110.0)
        );
        // One of no length, and one whose ends are the wrong way round.
        for odd in [slider((0.0, 0.0)), slider((9.0, 3.0))] {
            for value in [-9.0, 0.0, 5.0, 99.0] {
                assert_eq!(odd.share(value), 0.0);
                assert_eq!(odd.within(value), odd.ends.0);
            }
        }
    }

    #[test]
    fn only_a_key_of_its_own_alone_moves_it() {
        let slider = slider((0.0, 100.0));
        let after = |press: Press| slider.after(&press);
        for (key, to) in [
            (Key::Right, Some(55.0)),
            (Key::Down, Some(45.0)),
            (Key::PageUp, Some(80.0)),
            (Key::Home, Some(0.0)),
            (Key::End, Some(100.0)),
            (Key::Space, None),
            (Key::Enter, None),
        ] {
            let press = Press::from(key);
            assert_eq!(after(press), to, "{key:?}");
            // Held down it goes on.
            let repeated = true;
            assert_eq!(after(Press { repeated, ..press }), to, "{key:?}");
            let composed = true;
            assert_eq!(after(Press { composed, ..press }), None, "{key:?}");
            for modifiers in [
                Modifiers {
                    alt: true,
                    ..Modifiers::NONE
                },
                Modifiers {
                    control: true,
                    ..Modifiers::NONE
                },
                Modifiers {
                    shift: true,
                    ..Modifiers::NONE
                },
                Modifiers {
                    meta: true,
                    ..Modifiers::NONE
                },
            ] {
                assert_eq!(after(Press { modifiers, ..press }), None, "{key:?}");
            }
        }
    }
}
