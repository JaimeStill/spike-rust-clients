//! What no frame has shown takes no press: a click is on what the last frame showed there, however many come before the next,
//! and a key is for what had the focus as a person saw it.

use native_interaction::{Drawn, Interaction, Next, Page, Part, Wrote};
use native_interface::aria::{Action, Role};
use native_interface::{Control, Key, Press, node_id};
use native_surface::{Event, Input, Point, Rect};

const ASK: &str = "ask";
const DELETE: &str = "delete";
/// Where the button that asks stands, and where that of the question comes to stand.
const PLACES: [Rect; 2] = [
    Rect {
        left: 0.0,
        top: 0.0,
        right: 100.0,
        bottom: 40.0,
    },
    Rect {
        left: 0.0,
        top: 200.0,
        right: 100.0,
        bottom: 240.0,
    },
];

/// A button that opens a question, whose own button has the focus as it opens.
fn page(is_open: bool) -> Page<'static, &'static str, &'static str> {
    let mut page = Page::default();
    page.cover(is_open.then(|| "covered".to_owned()));
    page.add(ASK, Control::button("Delete", ASK));
    page.cover(None);
    if is_open {
        page.open(
            "question",
            Control::inert("Delete it?", Role::Dialog),
            Vec::new(),
        );
        page.add(DELETE, Control::button("Delete", DELETE));
        page.close();
        page.layer("question", 1, Some(DELETE));
    }
    page
}

/// Shows a frame in which this happened, and gives what was sent.
fn frame(
    own: &mut Interaction<&'static str>,
    is_open: &mut bool,
    (time, events): (f64, Vec<Event>),
) -> Vec<&'static str> {
    let input = Input {
        size: (100.0, 600.0),
        time,
        events,
        listener: Some(1),
        ..Input::default()
    };
    let mut sent = Vec::new();
    let mut changed = own.begin(input);
    let rested = loop {
        changed = match changed.next(page(*is_open), Vec::new()) {
            Next::Landed(_, round) | Next::Focus(round) => round,
            Next::Command(command, round) => {
                sent.push(command);
                *is_open = command == ASK;
                round
            }
            Next::Rest(round) => break round,
        };
    };
    let seen = rested.show(|_, scene| {
        let shown = [ASK, DELETE].into_iter().zip(PLACES);
        for (id, rect) in shown.take(if *is_open { 2 } else { 1 }) {
            scene.place(Drawn {
                id,
                rect,
                shown: rect,
                part: Part::Whole,
                drags: false,
                handle: false,
            });
        }
    });
    assert!(matches!(
        seen.tell(page(*is_open), |_, _| {}),
        Wrote::Nothing(_)
    ));
    sent
}

/// What a person does twice, so quickly that a slow frame has both, or with a frame between the two.
#[test]
fn what_no_frame_has_shown_takes_no_press() {
    let press = |place: usize, touch: bool| -> Vec<Event> {
        let at: Point = PLACES[place].center();
        let down = Event::Down {
            at,
            touch,
            shift: false,
        };
        vec![down, Event::Up(at)]
    };
    let key = |key| vec![Event::Key(Press::from(key))];
    let ask = |id| vec![Event::Asked(Action::Click, node_id(&id))];
    let ways = [
        ("a click", press(0, false), press(1, false)),
        ("a finger", press(0, true), press(1, true)),
        ("Enter", key(Key::Enter), key(Key::Enter)),
        ("a tool", ask(ASK), ask(DELETE)),
    ];
    for (way, one, other) in ways {
        for is_slow in [true, false] {
            let (mut own, mut is_open) = (Interaction::default(), false);
            frame(
                &mut own,
                &mut is_open,
                (1.0, vec![Event::Tab { back: false }]),
            );
            let mut events = one.clone();
            let mut later = other.clone();
            if is_slow {
                events.append(&mut later);
            }
            let sent = frame(&mut own, &mut is_open, (2.0, events));
            assert_eq!(sent, [ASK], "{way}, in one frame: {is_slow}");
            let sent = frame(&mut own, &mut is_open, (2.016, later));
            let due: &[&str] = if is_slow { &[] } else { &[DELETE] };
            assert_eq!(sent, due, "{way}, in one frame: {is_slow}, then");
        }
    }
}
