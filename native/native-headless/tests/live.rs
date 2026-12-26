//! What a tool hears of a live region that is there as the window opens.

use native_contract::{Driver as _, Watched};
use native_frame::App;
use native_headless::Window;
use native_interface::Control;
use native_interface::aria::Role;
use native_surface::{Backend, Input, Rect};
use native_view::{Page, Pressing, Ui};

const SAID: [(&str, Role); 3] = [
    ("Going on with one file.", Role::Status),
    ("One wasn't uploaded.", Role::Alert),
    ("A heading", Role::Heading),
];

struct Client;

impl App for Client {
    type Id = usize;
    type Command = ();

    fn begin(&mut self, _input: &Input, _pressing: Pressing, _backend: &mut dyn Backend) {}

    fn page(&self) -> Page<'_, usize, ()> {
        let mut page = Page::default();
        for (id, (name, role)) in SAID.into_iter().enumerate() {
            page.add(id, Control::inert(name, role));
        }
        page
    }

    fn run(&mut self, (): (), _backend: &mut dyn Backend) {}

    fn show(&mut self, ui: &mut Ui<'_, usize>) {
        for id in 0..SAID.len() {
            ui.place(&id, Rect::new(0.0, 0.0, 10.0, 10.0));
        }
    }
}

/// A system's adapter announces nothing of the first tree it is given. So the regions are empty in that, and are filled in the
/// next frame, which the toolkit asks for by itself; and that says each of them once.
#[test]
fn what_is_live_as_the_window_opens_is_announced_once() {
    let mut window: Window<_> = Window::open((300.0, 200.0), Watched::new(Client));
    window.rest();
    let mut announced = window.told(|heard| heard.announced().to_vec());
    announced.sort();
    assert_eq!(announced, [SAID[0].0, SAID[1].0]);
    window.frame();
    window.frame();
    assert_eq!(window.told(|heard| heard.announced().len()), 2);
}
