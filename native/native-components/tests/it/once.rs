//! The open list of a select lays each of its options out once, though how high it is, and on which side of the select it
//! lies, depend on that.

use crate::reading::usual;
use native_components::Theme;
use native_toolkit::contract::{Driver, Watched};
use native_toolkit::controls::{Key, Kind, Modifiers, SelectOption};
use native_toolkit::{App, Backend, Control, Job, Laid, Page, Painter, Popup, Rect, Ui};
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;

on_each_backend!(an_open_list_lays_each_option_out_once,);

/// The options that were laid out, by their places, each time one was.
type Laying = Rc<RefCell<Vec<usize>>>;

/// How many options there are, which is more than show.
const MANY: usize = 40;

struct Shelf {
    theme: Theme,
    names: Vec<String>,
    laid: Laying,
}

struct Rows {
    jobs: Vec<Job>,
    laid: Laying,
}

impl Painter<u8> for Rows {
    type Laid = Laid;

    fn lay(&self, backend: &mut dyn Backend, index: usize) -> (Rc<Laid>, f32) {
        self.laid.borrow_mut().push(index);
        let laid = backend.lay(self.jobs[index].clone());
        let high = laid.height;
        (laid, high)
    }

    fn paint(&self, _: &mut Ui<'_, u8>, _: usize, _: Rect, _: &Laid) {}
}

impl App for Shelf {
    type Id = u8;
    type Command = ();

    fn page(&self) -> Page<'_, u8, ()> {
        let options = self.names.iter().map(|name| SelectOption::new(name, ()));
        let kind = Kind::Select {
            // It is out of view as the list opens, and comes into it.
            chosen: Some(MANY - 5),
            options: options.collect(),
        };
        let mut page = Page::default();
        page.add(0, Control::new("Fruit", kind));
        page
    }

    fn run(&mut self, (): (), _: &mut dyn Backend) {}

    fn show(&mut self, ui: &mut Ui<'_, u8>) {
        let field = Rect::new(20.0, 20.0, 220.0, 50.0);
        ui.place(&0, field);
        let style = self.theme.control(self.theme.ink);
        let jobs = self.names.iter().map(|name| Job::new(name, style.clone()));
        let popup = Popup {
            field,
            width: 200.0,
            gap: 4.0,
            look: self.theme.look(Popup::<u8>::option_width(200.0, 1.0)),
            ground: self.theme.bg.base,
            edge: (1.0, self.theme.outline),
            painter: Box::new(Rows {
                jobs: jobs.collect(),
                laid: Rc::clone(&self.laid),
            }),
        };
        ui.options(&0, popup);
    }
}

fn an_open_list_lays_each_option_out_once<D: Driver<Shelf>>() {
    let laid = Laying::default();
    let shelf = Shelf {
        theme: usual(false),
        names: (0..MANY).map(|at| format!("Option {at}")).collect(),
        laid: Rc::clone(&laid),
    };
    let mut window = D::open((400.0, 300.0), Watched::new(shelf));
    window.rest();
    assert_eq!(*laid.borrow(), [], "it is closed");
    let each_once = |what: &str| {
        let laid = laid.take();
        let each: BTreeSet<_> = laid.iter().collect();
        assert_eq!(each.len(), laid.len(), "{what}: {laid:?}");
        laid.len()
    };
    // In one frame it is measured, placed on a side, scrolled to the active option, and painted.
    window.key(Key::Enter, Modifiers::NONE, true);
    window.key(Key::Enter, Modifiers::NONE, false);
    window.frame();
    let opened = each_once("as it opens");
    assert!(opened > 0, "it opened");
    window.rest();
    laid.take();
    window.frame();
    assert_eq!(each_once("at rest"), 0);
    // Other options in the same places are laid out anew, and each of them once.
    window.app_mut().app.names[MANY - 5] = "Another".to_owned();
    window.frame();
    assert!(each_once("as its options change") > 0);
}
