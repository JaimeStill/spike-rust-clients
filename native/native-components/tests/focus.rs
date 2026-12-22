//! The toolkit owns the focus, as the DOM does on the web: a program asks for it and is told of it only by commands.
//! A request is done at once or not at all, a layer opens on its first control and gives the focus back to what had it
//! as it closes, a control that is gone gives the focus to its fallback, a region whose generation changes has new
//! controls, and a control's command is sent as the focus lands on it.

mod reading;

use native_toolkit::contract::{Driver, Watched};
use native_toolkit::{App, Backend, Control, Effect, Page, Ui};

on_each_backend!(
    a_request_is_done_at_once_or_not_at_all,
    a_layer_opens_on_its_first_control_and_gives_the_focus_back_as_it_closes,
    a_control_that_is_gone_gives_the_focus_to_its_first_fallback_that_is_there,
    a_region_of_a_new_generation_has_new_controls,
    a_control_sends_its_command_as_the_focus_lands_on_it_once,
);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Id {
    Opener,
    Other,
    Missing,
    View,
    In(char),
    Layer,
    First,
    Row(u8),
}

#[derive(Clone, Debug, PartialEq)]
enum Command {
    Open,
    Close,
    Landed(Id),
    Nothing,
}

#[derive(Default)]
struct Focusing {
    shown: Vec<char>,
    generation: u64,
    is_open: bool,
    asked: Vec<Effect<Id>>,
    landed: Vec<Id>,
}

impl App for Focusing {
    type Id = Id;
    type Command = Command;

    fn page(&self) -> Page<'_, Id, Command> {
        let mut page = Page::default();
        if self.is_open {
            page.cover(Some("covered".to_owned()));
        }
        page.add(Id::Opener, Control::button("Open", Command::Open));
        page.add(Id::Other, Control::button("Other", Command::Nothing));
        page.open(
            Id::View,
            Control::inert("View", native_toolkit::accesskit::Role::Main),
            Vec::new(),
        );
        for &it in &self.shown {
            page.add(
                Id::In(it),
                Control::button(it.to_string(), Command::Nothing),
            );
        }
        page.close();
        for row in 0..3 {
            page.add(
                Id::Row(row),
                Control::button(format!("Row {row}"), Command::Nothing),
            );
        }
        page.cover(None);
        page.generation(Id::View, self.generation);
        if self.is_open {
            page.open(
                Id::Layer,
                Control::inert("Layer", native_toolkit::accesskit::Role::Dialog),
                Vec::new(),
            );
            page.add(Id::First, Control::button("Close", Command::Close));
            page.close();
            page.layers.push((Id::Layer, Some(Id::First)));
        }
        page.on_focus = Some(|id| matches!(id, Id::Row(_)).then_some(Command::Landed(*id)));
        page.fallback = Some(Box::new(|id| match id {
            Id::In(_) => vec![Id::Missing, Id::Other],
            _ => Vec::new(),
        }));
        page
    }

    fn run(&mut self, command: Command, _backend: &mut dyn Backend) {
        match command {
            Command::Open => self.is_open = true,
            Command::Close => self.is_open = false,
            Command::Landed(id) => self.landed.push(id),
            Command::Nothing => {}
        }
    }

    fn show(&mut self, _ui: &mut Ui<'_, Id>) {}

    fn events(&mut self) -> Vec<Effect<Id>> {
        std::mem::take(&mut self.asked)
    }
}

fn open<D: Driver<Focusing>>() -> D {
    let app = Focusing {
        shown: vec!['a', 'b'],
        ..Focusing::default()
    };
    let mut window = D::open((300.0, 400.0), Watched::new(app));
    window.frame();
    window
}

fn ask<D: Driver<Focusing>>(window: &mut D, id: Id) {
    window.app_mut().app.asked.push(Effect::Focus(id));
    window.frame();
}

fn a_request_is_done_at_once_or_not_at_all<D: Driver<Focusing>>() {
    let mut window: D = open();
    ask(&mut window, Id::Other);
    assert_eq!(window.app().focus(), Some(&Id::Other));
    // What isn't there is no ask that waits: it never comes to be done.
    ask(&mut window, Id::Missing);
    assert_eq!(window.app().focus(), Some(&Id::Other));
    window.frame();
    assert_eq!(window.app().focus(), Some(&Id::Other));
    // What is covered isn't asked for either.
    window.app_mut().app.is_open = true;
    window.frame();
    ask(&mut window, Id::Other);
    assert_eq!(window.app().focus(), Some(&Id::First));
}

fn a_layer_opens_on_its_first_control_and_gives_the_focus_back_as_it_closes<D: Driver<Focusing>>() {
    let mut window: D = open();
    ask(&mut window, Id::In('b'));
    window.app_mut().app.is_open = true;
    window.frame();
    assert_eq!(window.app().focus(), Some(&Id::First));
    window.app_mut().app.is_open = false;
    window.frame();
    assert_eq!(
        window.app().focus(),
        Some(&Id::In('b')),
        "back to what had it"
    );
    // Where that is gone, to its fallback.
    window.app_mut().app.is_open = true;
    window.frame();
    window.app_mut().app.shown = vec!['a'];
    window.app_mut().app.is_open = false;
    window.frame();
    assert_eq!(window.app().focus(), Some(&Id::Other));
}

fn a_control_that_is_gone_gives_the_focus_to_its_first_fallback_that_is_there<
    D: Driver<Focusing>,
>() {
    let mut window: D = open();
    ask(&mut window, Id::In('b'));
    window.app_mut().app.shown = vec!['a'];
    window.frame();
    assert_eq!(window.app().focus(), Some(&Id::Other));
}

fn a_region_of_a_new_generation_has_new_controls<D: Driver<Focusing>>() {
    let mut window: D = open();
    ask(&mut window, Id::In('a'));
    window.frame();
    assert_eq!(
        window.app().focus(),
        Some(&Id::In('a')),
        "the same generation keeps it"
    );
    window.app_mut().app.generation += 1;
    window.frame();
    assert_eq!(
        window.app().focus(),
        Some(&Id::Other),
        "a new one has another 'a'"
    );
    // What isn't in it keeps it.
    window.app_mut().app.generation += 1;
    window.frame();
    assert_eq!(window.app().focus(), Some(&Id::Other));
}

fn a_control_sends_its_command_as_the_focus_lands_on_it_once<D: Driver<Focusing>>() {
    let mut window: D = open();
    ask(&mut window, Id::Row(0));
    window.tab(false);
    window.frame();
    window.frame();
    assert_eq!(window.app().focus(), Some(&Id::Row(1)));
    assert_eq!(window.app().app.landed, [Id::Row(0), Id::Row(1)]);
}
