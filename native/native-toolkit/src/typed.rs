//! What a person types, and which of it is for the field that has the focus.

use crate::Event;
use native_controls::{Key, Modifiers, Press};

/// How long a pause may be, in seconds, in the letters of one run of typing: longer than between the letters of a slow
/// typist. A person who waits for longer has a shortcut's key back.
const PAUSE: f64 = 0.75;
/// How long, in seconds after the last letter that a field took, those typed on without a pause are still meant for it. It
/// is the longest that a shortcut can be kept from a person who tries it again and again.
const ADRIFT: f64 = 3.0;

/// The typing of a person, over the events of the frames.
///
/// It owns which of the events are for a field: what a key types that was a command isn't, nor what was meant for a field
/// that has gone; and what means something outside of a field waits until that has taken what was typed before. It derives
/// that from the events alone, and from being told, with each, whether a field has the focus. It keeps the run of typing
/// that goes on, and what waits for the next frame.
#[derive(Default)]
pub(crate) struct Typed {
    /// The letter of the key that is down, where that was a command.
    spent: Option<char>,
    /// The run of typing that a person began in a field and hasn't ended.
    run: Option<Run>,
    /// What happened after something was typed, and waits until the field has it.
    later: Vec<Event>,
    /// Whether something was typed in a field in this frame.
    is_begun: bool,
    /// Which of the frame's events are for nobody.
    dropped: Vec<usize>,
    /// From which of the frame's events on the control with the focus has had it.
    from: usize,
}

/// What an event finds that has the focus.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct At {
    /// Whether it is a field.
    pub is_field: bool,
    /// Whether the event is text to that, whatever it is elsewhere: an Enter that begins a line.
    pub is_text: bool,
}

/// The letters that a person types in a run which began in a field, by when they came.
struct Run {
    /// The last that the field took.
    taken: f64,
    /// The last of all, one that was dropped among them.
    last: f64,
}

impl Typed {
    /// Begins a frame with these events, before which it puts those that waited for it.
    pub fn start_frame(&mut self, events: &mut Vec<Event>) {
        events.splice(0..0, std::mem::take(&mut self.later));
        (self.is_begun, self.from) = (false, 0);
        self.dropped.clear();
    }

    /// Whether an event and all after it wait for the next frame, for the field to take what was typed before.
    pub fn waits(&self, event: &Event) -> bool {
        self.is_begun && ends_typing(event)
    }

    /// Keeps these for the next frame.
    pub fn keep(&mut self, events: Vec<Event>) {
        self.later = events;
    }

    /// Whether some are kept.
    pub fn is_kept(&self) -> bool {
        !self.later.is_empty()
    }

    /// Takes in the frame's next event. Says whether it is for anybody: one that isn't is dropped, by its place among
    /// them.
    pub fn take(&mut self, index: usize, event: &Event, time: f64, at: At) -> bool {
        if self.is_spent(event) || self.is_adrift(event, time, at) {
            self.dropped.push(index);
            return false;
        }
        self.is_begun |= at.is_field && matches!(event, Event::Text(_) | Event::Own(_));
        true
    }

    /// Takes in that an event was a command: what its key types isn't for a field, should one have the focus by then.
    pub fn spend(&mut self, event: &Event) {
        self.spent = letter(event).or(self.spent);
    }

    /// Takes in that the focus came to another control by the event at this place: what comes after is for that.
    pub fn turn(&mut self, index: usize) {
        self.from = index + 1;
    }

    /// Takes what was dropped out of the frame's events, of which there will be no more.
    pub fn end_events(&mut self, events: &mut Vec<Event>) {
        for index in self.dropped.drain(..).rev() {
            events.remove(index);
            self.from -= usize::from(index < self.from);
        }
    }

    /// Those of the frame's events that came while the control had the focus that has it now.
    pub fn of_focus<'a>(&self, events: &'a [Event]) -> Option<&'a [Event]> {
        events.get(self.from..)
    }

    /// Whether an event is what a key types that has just been a command. The command may have moved the focus to a
    /// field, and the letter isn't for that, however long the key is held.
    fn is_spent(&mut self, event: &Event) -> bool {
        match event {
            Event::Text(text) => {
                let mut letters = text.chars();
                self.spent.is_some() && letters.next() == self.spent && letters.next().is_none()
            }
            // A backend's own key says nothing of what it types.
            Event::Own(_) => false,
            Event::Key(press) if press.repeated => false,
            _ => {
                self.spent = None;
                false
            }
        }
    }

    /// Whether an event is of a run of typing whose field has gone from under the person, as when an answer closes its
    /// dialog. It was meant for that field, so it is no shortcut, and presses nothing that has the focus now. Where the
    /// focus has come to another field, the letters are typed there.
    ///
    /// The run ends by a [`PAUSE`], by a press, and by any key that types nothing, and is over in any case once it has gone
    /// on [`ADRIFT`] of its field. It is timed by the frames that its letters come in.
    ///
    /// The Enter that sends what was written is its last, as it says that a person is done: where the field goes before
    /// they type anything more, the next key is what it is anywhere, a shortcut or a press, as in a browser. Only a letter
    /// that the field still took after that Enter begins another run. One that [is text](At::is_text) there is as any
    /// letter.
    fn is_adrift(&mut self, event: &Event, time: f64, at: At) -> bool {
        let is_enter = matches!(event, Event::Key(press) if *press == Press::from(Key::Enter));
        let is_letter = at.is_text || matches!(event, Event::Text(_)) || letter(event).is_some();
        match event {
            Event::Text(_) | Event::Key(_) if is_letter || is_enter => {
                let run = self.run.take();
                let run = run.filter(|it| time - it.last <= PAUSE && time - it.taken <= ADRIFT);
                let taken = if at.is_field {
                    Some(time)
                } else {
                    run.as_ref().map(|it| it.taken)
                };
                let next = taken.map(|taken| Run { taken, last: time });
                self.run = next.filter(|_| is_letter);
                run.is_some() && !at.is_field
            }
            Event::Key(_)
            | Event::Tab { .. }
            | Event::Travel { .. }
            | Event::Down { .. }
            | Event::Asked(..) => {
                self.run = None;
                false
            }
            // A backend's own key says nothing of what it types, and where the pointer rests is another matter.
            _ => false,
        }
    }
}

/// Whether an event is the Enter that begins a line where [nothing is sent](native_controls::Kind::Lines): alone, and not the one that an
/// input method used.
pub(crate) fn begins_line(event: &Event) -> bool {
    let is_it =
        |it: &Press| it.key == Key::Enter && it.modifiers == Modifiers::NONE && !it.composed;
    matches!(event, Event::Key(press) if is_it(press))
}

/// The letter that a key types.
fn letter(event: &Event) -> Option<char> {
    match event {
        Event::Key(Press {
            key: Key::Char(letter),
            modifiers,
            ..
        }) if !modifiers.control && !modifiers.alt && !modifiers.meta => Some(*letter),
        Event::Key(Press {
            key: Key::Space, ..
        }) => Some(' '),
        _ => None,
    }
}

/// Whether an event can mean something outside of the field that has the focus.
fn ends_typing(event: &Event) -> bool {
    match event {
        Event::Key(press) => {
            let (modifiers, key) = (press.modifiers, press.key);
            let is_held = modifiers.control || modifiers.alt || modifiers.meta;
            is_held || matches!(key, Key::Enter | Key::Escape)
        }
        Event::Tab { .. }
        | Event::Travel { .. }
        | Event::Down { .. }
        | Event::Files(_)
        | Event::Asked(..) => true,
        _ => false,
    }
}
