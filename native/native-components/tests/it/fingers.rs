//! What two fingers do, and the keys that make things larger, on each backend.

use native_contract::{Driver, Touch, Watched, go_to};
use native_frame::App;
use native_interface::aria::Role;
use native_interface::{Control, Key, Modifiers, Press};
use native_surface::{Backend, Drag, Point, Rect};
use native_view::{Page, Ui};

on_each_backend!(
    a_second_finger_ends_the_press_of_the_first_and_neither_clicks,
    a_finger_that_is_left_of_two_presses_nothing_and_the_next_one_does,
    one_that_drags_a_handle_lets_go_of_it_as_another_comes,
    plus_minus_equals_and_zero_can_be_held_with_the_key_of_a_command,
);

/// How often its button was pressed, and what was done to its handle.
#[derive(Default)]
struct Presses(u32, Vec<Drag>);

impl App for Presses {
    type Id = u8;
    type Command = ();

    fn page(&self) -> Page<'_, u8, ()> {
        let mut page = Page::default();
        // The toolkit knows the key of a command as Control, on a Mac too.
        let held = Modifiers {
            control: true,
            ..Modifiers::NONE
        };
        let key = |typed| Press {
            modifiers: held,
            ..Key::Char(typed).into()
        };
        let keys = ['+', '=', '-', '0'].map(|it| (key(it), ()));
        page.open(1, Control::inert("Part", Role::Group), keys.into());
        page.add(0, Control::button("Press", ()));
        page.add(2, Control::inert("Handle", Role::Paragraph));
        page.close();
        page
    }

    fn run(&mut self, (): (), _: &mut dyn Backend) {
        self.0 += 1;
    }

    fn show(&mut self, ui: &mut Ui<'_, u8>) {
        let all = Rect::new(0.0, 0.0, 200.0, 100.0);
        ui.place(
            &1,
            Rect {
                right: 240.0,
                ..all
            },
        );
        ui.place(&0, all);
        ui.place_handle(&2, Rect::new(200.0, 0.0, 240.0, 100.0));
        self.1.extend(ui.drags(&2));
    }
}

const ONE: Point = Point { x: 50.0, y: 50.0 };
const OTHER: Point = Point { x: 150.0, y: 50.0 };

fn open<D: Driver<Presses>>() -> D {
    let mut window = D::open((240.0, 100.0), Watched::new(Presses::default()));
    window.frame();
    window
}

/// Does these, with a frame after each or one for all, and says how often the button was pressed by them.
fn presses<D: Driver<Presses>>(window: &mut D, touches: &[(u64, Touch)], has_frames: bool) -> u32 {
    let before = window.app().app.0;
    for (finger, touch) in touches {
        window.touch(*finger, *touch);
        if has_frames {
            window.frame();
        }
    }
    window.frame();
    window.app().app.0 - before
}

fn a_second_finger_ends_the_press_of_the_first_and_neither_clicks<D: Driver<Presses>>() {
    use Touch::{Down, Up};
    for has_frames in [true, false] {
        let mut window: D = open();
        let one = [(0, Down(ONE)), (0, Up(ONE))];
        assert_eq!(presses(&mut window, &one, has_frames), 1);
        window.rest();
        let both = [
            (0, Down(ONE)),
            (1, Down(OTHER)),
            (0, Up(ONE)),
            (1, Up(OTHER)),
        ];
        assert_eq!(presses(&mut window, &both, has_frames), 0, "{has_frames}");
        let both = [
            (0, Down(ONE)),
            (1, Down(OTHER)),
            (1, Up(OTHER)),
            (0, Up(ONE)),
        ];
        assert_eq!(presses(&mut window, &both, has_frames), 0, "{has_frames}");
        assert_eq!(
            presses(&mut window, &one, has_frames),
            1,
            "the next one alone"
        );
    }
}

fn a_finger_that_is_left_of_two_presses_nothing_and_the_next_one_does<D: Driver<Presses>>() {
    use Touch::{Down, Moved, Up};
    let mut window: D = open();
    let left = [
        (0, Down(ONE)),
        (1, Down(OTHER)),
        (0, Up(ONE)),
        (1, Moved(ONE)),
        // It is still there as another comes down and goes up.
        (2, Down(OTHER)),
        (2, Up(OTHER)),
        (1, Up(ONE)),
    ];
    assert_eq!(presses(&mut window, &left, true), 0);
    let next = [(5, Down(ONE)), (5, Up(ONE))];
    assert_eq!(presses(&mut window, &next, true), 1);
}

fn plus_minus_equals_and_zero_can_be_held_with_the_key_of_a_command<D: Driver<Presses>>() {
    let mut window: D = open();
    go_to(&mut window, &0);
    for (pressed, typed) in (0..).zip(['+', '=', '-', '0']) {
        for (held, more) in [(Modifiers::NONE, 0), (D::COMMAND, 1)] {
            window.press(Key::Char(typed), held);
            window.frame();
            assert_eq!(window.app().app.0, pressed + more, "{typed} with {held:?}");
        }
    }
}

fn one_that_drags_a_handle_lets_go_of_it_as_another_comes<D: Driver<Presses>>() {
    let mut window: D = open();
    window.touch(0, Touch::Down(Point::new(220.0, 50.0)));
    window.frame();
    let done = |window: &D| window.app().app.1.clone();
    assert!(matches!(done(&window)[..], [Drag::Began { .. }]));
    window.touch(1, Touch::Down(ONE));
    window.touch(0, Touch::Moved(Point::new(220.0, 90.0)));
    window.frame();
    let all = done(&window);
    assert!(
        matches!(all[..], [Drag::Began { .. }, Drag::Ended(_)]),
        "{all:?}"
    );
}
