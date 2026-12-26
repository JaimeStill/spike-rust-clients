//! Regions as an accessibility tool reads them: each holds what was told inside it, and one that ends gives way to the
//! next beside it, not within it.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use crate::reading::{arrive, usual};
use native_components::{Kind, button};
use native_contract::{Driver, Watched};
use native_frame::App;
use native_interface::aria::{ROOT, Role};
use native_interface::{Control, node_id};
use native_surface::{Backend, Point, Rect};
use native_view::{Page, Ui};

on_each_backend!(
    regions_told_one_after_another_are_beside_each_other,
    what_an_edge_cuts_is_not_told_as_whole,
    tab_passes_what_there_is_no_room_for,
);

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
            page.open(region, Control::inert(name, Role::Region), Vec::new());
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
    let children = |id| window.told(|heard| heard.nodes[&id].children.clone());
    let [header, main] = [Id::Header, Id::Main].map(|id| node_id(&id));
    assert_eq!(children(ROOT), [header, main]);
    assert_eq!(children(header), [node_id(&Id::Menu)]);
    assert_eq!(children(main), [node_id(&Id::Send)]);
}

/// Buttons placed over a part that shows less than the window.
struct Cut;

const PART: Rect = Rect::new(0.0, 0.0, 200.0, 100.0);
/// Each button's place, and whether all of it shows.
const PLACES: [(Rect, bool); 6] = [
    (Rect::new(10.0, 10.0, 60.0, 30.0), true),
    (Rect::new(150.0, 70.0, 200.3, 100.3), true),
    (Rect::new(150.0, 10.0, 260.0, 30.0), false),
    (Rect::new(-8.0, 40.0, 60.0, 60.0), false),
    (Rect::new(80.0, 98.0, 140.0, 118.0), false),
    (Rect::new(80.0, 120.0, 140.0, 140.0), false),
];

impl App for Cut {
    type Id = usize;
    type Command = ();

    fn page(&self) -> Page<'_, usize, ()> {
        let mut page = Page::default();
        for id in 0..=PLACES.len() {
            page.add(id, Control::button(format!("{id}"), ()));
        }
        page
    }

    fn run(&mut self, (): (), _backend: &mut dyn Backend) {}

    fn show(&mut self, ui: &mut Ui<'_, usize>) {
        ui.within(PART, |ui| {
            for (id, (place, _)) in PLACES.iter().enumerate() {
                ui.place(&id, *place);
            }
        });
    }
}

/// A sliver at an edge has a place to click, and isn't in view. What isn't drawn is in none either.
fn what_an_edge_cuts_is_not_told_as_whole<D: Driver<Cut>>() {
    let mut window = D::open((300.0, 200.0), Watched::new(Cut));
    window.frame();
    for (id, (place, is_whole)) in PLACES.iter().enumerate() {
        let whole = window.app().whole(&id);
        assert_eq!(whole, is_whole.then_some(*place), "{place:?}");
    }
    let mut places = window.app().places();
    assert!(places.any(|(id, at, _)| *id == 4 && at.height() == 2.0));
    assert_eq!(window.app().whole(&PLACES.len()), None);
}

/// Where nothing scrolls, nothing would bring it into view. What isn't drawn may yet be.
fn tab_passes_what_there_is_no_room_for<D: Driver<Cut>>() {
    let mut window = D::open((300.0, 200.0), Watched::new(Cut));
    window.frame();
    arrive(&mut window);
    let mut stops = Vec::new();
    for _ in 0..PLACES.len() {
        stops.extend(window.app().focus().copied());
        window.tab(false);
        window.frame();
    }
    assert_eq!(stops, [0, 1, 2, 3, 4, 6]);
    assert_eq!(window.app().focus(), Some(&0), "and around");
}
