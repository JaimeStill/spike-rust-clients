//! Regions as an accessibility tool reads them: each holds what was told inside it, and one that ends gives way to the
//! next beside it, not within it.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

mod reading;
use reading::usual;

use native_components::{Kind, button};
use native_toolkit::accesskit::Role as Access;
use native_toolkit::contract::{Driver, Watched};
use native_toolkit::{App, Backend, Control, Page, Point, ROOT, Ui, node_id};

on_each_backend!(regions_told_one_after_another_are_beside_each_other);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Id {
    Header,
    Main,
    Menu,
    Send,
}

struct Two;

impl App for Two {
    type Id = Id;
    type Command = ();

    fn page(&self) -> Page<'_, Id, ()> {
        let mut page = Page::default();
        for (region, name, inside) in [
            (Id::Header, "Header", Id::Menu),
            (Id::Main, "Main", Id::Send),
        ] {
            page.open(region, Control::inert(name, Access::Region), Vec::new());
            page.add(inside, Control::button(format!("{inside:?}"), ()));
            page.close();
        }
        page
    }

    fn run(&mut self, (): (), _backend: &mut dyn Backend) {}

    fn show(&mut self, ui: &mut Ui<'_, Id>) {
        let theme = usual(false);
        button(ui, &theme, Kind::Plain, &Id::Menu, |_, _| {
            Point::new(20.0, 20.0)
        });
        button(ui, &theme, Kind::Plain, &Id::Send, |_, _| {
            Point::new(20.0, 80.0)
        });
    }
}

fn regions_told_one_after_another_are_beside_each_other<D: Driver<Two>>() {
    let mut window = D::open((300.0, 200.0), Watched::new(Two));
    window.rest();
    let children = |id| window.told(|heard| heard.nodes[&id].children().to_vec());
    let [header, main] = [Id::Header, Id::Main].map(|id| node_id(&id));
    assert_eq!(children(ROOT), [header, main]);
    assert_eq!(children(header), [node_id(&Id::Menu)]);
    assert_eq!(children(main), [node_id(&Id::Send)]);
}
