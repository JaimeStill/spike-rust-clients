//! What the contract refuses of a list: that the page and the frame name different ones, where any test that watches a window
//! ends, and that its rows stand as they were after a command.

use crate::reading::usual;
use native_components::{Entries, Entry, EntryList, Marked, Theme};
use native_contract::{Driver, WIDTH, Watched, keep_page};
use native_frame::App;
use native_interface::aria::Role;
use native_interface::{Control, Many};
use native_surface::Backend;
use native_view::{List, Page, Ui};

on_each_backend!(
    a_page_and_a_frame_that_name_different_lists_end_the_test,
    rows_that_say_other_words_after_a_command_need_another_version,
    a_row_that_stops_something_ends_the_test,
);

/// A region, the list that the page says it scrolls by, and the list that shows in it.
struct Region(Option<&'static str>, Option<&'static str>);

impl App for Region {
    type Id = ();
    type Command = ();

    fn page(&self) -> Page<'_, (), ()> {
        let mut page = Page::default();
        page.open((), Control::inert("Region", Role::Region), Vec::new());
        if let Some(name) = self.0 {
            page.scrolls(name);
        }
        page.close();
        page
    }

    fn run(&mut self, (): (), _backend: &mut dyn Backend) {}

    fn show(&mut self, ui: &mut Ui<'_, ()>) {
        let window = ui.window();
        ui.place(&(), window);
        if let Some(name) = self.1 {
            let look = native_components::look(&usual(false), window.width());
            List::new(name, false).show_one(
                ui,
                window,
                &look,
                (900.0, None),
                (None, |_, _| None),
                |_, _| {},
            );
        }
    }
}

fn a_page_and_a_frame_that_name_different_lists_end_the_test<D: Driver<Region>>() {
    let (own, other) = (Some("own"), Some("other"));
    let unshown = "no list of that name is shown";
    let unnamed = "the page doesn't say what region it scrolls";
    for (named, shown, said) in [
        (None, None, None),
        (own, own, None),
        (own, None, Some(unshown)),
        (own, other, Some(unshown)),
        (None, own, Some(unnamed)),
    ] {
        let kept = std::panic::catch_unwind(|| {
            let app = Watched::new(Region(named, shown));
            D::open((WIDTH, 300.0), app).frame();
        });
        let told = kept
            .err()
            .and_then(|it| it.downcast_ref::<String>().cloned());
        match said {
            None => assert_eq!(told, None),
            Some(said) => assert!(
                told.as_ref().is_some_and(|told| told.contains(said)),
                "{named:?}, {shown:?}: {told:?}"
            ),
        }
    }
}

/// Buttons in a list, each of which says how often any was pressed.
struct Counted {
    theme: Theme,
    list: EntryList<usize>,
    pressed: usize,
    /// Whether the version goes up with that.
    is_counted: bool,
    /// Which row stops something.
    stop: Option<usize>,
}

/// The name of the region, which no row has.
const AROUND: usize = 9;

/// The rows as they are now: how often one was pressed, in which color, their version, and which stops
/// something.
struct Now(usize, native_surface::Color, u64, Option<usize>);

impl Counted {
    fn now(&self) -> Now {
        let version = if self.is_counted { self.pressed } else { 0 };
        Now(self.pressed, self.theme.ink, version as u64, self.stop)
    }
}

impl Many<usize, ()> for Now {
    fn count(&self) -> usize {
        3
    }
    fn id(&self, index: usize) -> usize {
        index
    }
    fn index(&self, id: &usize) -> Option<usize> {
        (*id < 3).then_some(*id)
    }
    fn control(&self, index: usize) -> Control<()> {
        Control {
            is_stop: self.3 == Some(index),
            ..Control::button(format!("Row {index}"), ())
        }
    }
    fn version(&self) -> u64 {
        self.2
    }
    fn stop(&self) -> Option<usize> {
        None
    }
}

impl Entries<usize, ()> for Now {
    fn entry(&self, index: usize) -> Result<Entry, String> {
        Ok(Entry {
            name: Marked::new(format!("Row {index}"), Vec::new()),
            status: (format!("{} pressed", self.0), self.1),
            parts: Vec::new(),
        })
    }
}

impl App for Counted {
    type Id = usize;
    type Command = ();

    fn page(&self) -> Page<'_, usize, ()> {
        let mut page = Page::default();
        page.open(AROUND, Control::inert("Rows", Role::Region), Vec::new());
        self.list.declare(&mut page, self.now());
        page.close();
        page
    }

    fn run(&mut self, (): (), _backend: &mut dyn Backend) {
        self.pressed += 1;
    }

    fn show(&mut self, ui: &mut Ui<'_, usize>) {
        let window = ui.window();
        ui.place(&AROUND, window);
        let now = self.now();
        self.list.show(ui, &self.theme, window, &now);
    }
}

fn rows_that_say_other_words_after_a_command_need_another_version<D: Driver<Counted>>() {
    for is_counted in [true, false] {
        let kept = std::panic::catch_unwind(|| {
            keep_page::<D, _>(WIDTH, |look| Counted {
                theme: usual(look.dark),
                list: EntryList::new("rows"),
                pressed: 0,
                is_counted,
                stop: None,
            })
        });
        match kept {
            Ok(used) => assert!(is_counted && used.sent > 0, "{used:?}"),
            Err(panic) => {
                let told = panic.downcast_ref::<String>().cloned().unwrap_or_default();
                let is_it = told.contains("0 pressed") && told.contains("laid out anew");
                assert!(!is_counted && is_it, "{is_counted}: {told}");
            }
        }
    }
}

/// In any window that is watched, and once it is shown.
fn a_row_that_stops_something_ends_the_test<D: Driver<Counted>>() {
    for stop in [None, Some(0), Some(2)] {
        let kept = std::panic::catch_unwind(|| {
            let app = Watched::new(Counted {
                theme: usual(false),
                list: EntryList::new("rows"),
                pressed: 0,
                is_counted: true,
                stop,
            });
            D::open((WIDTH, 300.0), app).frame();
        });
        let told = kept
            .err()
            .and_then(|it| it.downcast_ref::<String>().cloned());
        let is_it = |told: &String| told.contains("of the list \"rows\" stops something");
        assert_eq!(told.as_ref().is_some_and(is_it), stop.is_some(), "{told:?}");
        assert_eq!(told.is_some(), stop.is_some(), "{told:?}");
    }
}
