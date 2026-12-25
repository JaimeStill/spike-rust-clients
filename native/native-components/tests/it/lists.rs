//! A page and a frame that name different lists: any test that watches a window ends there.

use crate::reading::usual;
use native_contract::{Driver, WIDTH, Watched};
use native_frame::App;
use native_interface::Control;
use native_interface::aria::Role;
use native_surface::Backend;
use native_view::{List, Page, Ui};

on_each_backend!(a_page_and_a_frame_that_name_different_lists_end_the_test,);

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
            List::new(name, false).show_one(ui, window, &look, (900.0, None), None, |_, _| {});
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
