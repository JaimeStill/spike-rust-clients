//! The toolkit owns the focus, as the DOM does on the web: a program asks for it and is told of it only by commands.
//! A request is done at once or not at all, a layer opens on its first control and gives the focus back to what had it
//! as it closes, a control that is gone gives the focus to its fallback, a region whose generation changes has new
//! controls, and a control's command is sent as the focus lands on it.

use native_contract::{Driver, Watched, go_to};
use native_frame::{App, Effect};
use native_interface::{Control, Key, Modifiers};
use native_surface::{Backend, Point};
use native_view::{Page, Ui};

on_egui!(
    a_request_is_done_at_once_or_not_at_all,
    a_layer_opens_on_its_first_control_and_gives_the_focus_back_as_it_closes,
    a_layer_gives_the_focus_back_to_where_nobody_had_met_it_as_it_was,
    a_key_that_goes_back_to_where_nobody_had_met_it_shows_it,
    a_region_that_goes_gives_the_focus_back_to_what_had_it_before_it_came_in,
    a_layer_in_the_place_of_another_is_told_of_though_its_first_control_has_the_same_name,
    a_control_that_is_gone_gives_the_focus_to_its_first_fallback_that_is_there,
    a_region_of_a_new_generation_has_new_controls,
    the_focus_lands_anew_on_the_same_name_in_a_new_generation,
    a_view_that_comes_back_gives_the_focus_back_and_is_not_scrolled_to_it,
    a_focus_that_is_given_back_scrolls_nothing,
    a_focus_is_given_back_from_the_control_that_is_left_alone,
    a_focus_whose_control_is_gone_comes_into_view_after_a_key_alone,
    a_control_sends_its_command_as_the_focus_lands_on_it_once,
    a_cycle_of_controls_that_ask_for_the_next_moves_the_focus_a_few_times_and_stops,
    a_test_goes_straight_to_what_tab_stops_at_and_to_nothing_else,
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
    Second,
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
    /// Which layer is open, where one is.
    layer: u64,
    /// Whether the view gives the focus back as it goes, which it does with the last that shows in it.
    gives: bool,
    /// Whether the control asked for and not there is.
    has_missing: bool,
    /// Whether each row asks for the next as the focus lands on it, the last for the first.
    chases: bool,
    /// Whether the last frame was to bring what has the focus into view.
    is_revealed: bool,
    /// Whether what has the focus is marked.
    is_marked: bool,
    /// Whether any frame since it was last looked at was to.
    was_revealed: bool,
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
        if self.has_missing {
            page.add(Id::Missing, Control::button("Missing", Command::Nothing));
        }
        page.open(
            Id::View,
            Control::inert("View", native_interface::aria::Role::Main),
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
        if self.gives && !self.shown.is_empty() {
            page.give_back(Id::View);
        }
        if self.is_open {
            page.open(
                Id::Layer,
                Control::inert("Layer", native_interface::aria::Role::Dialog),
                Vec::new(),
            );
            page.add(Id::First, Control::button("Close", Command::Close));
            page.add(Id::Second, Control::button("Second", Command::Nothing));
            page.close();
            page.layer(Id::Layer, self.layer, Some(Id::First));
        }
        page.on_focus = Some(|id, _| {
            matches!(id, Id::Row(_) | Id::In(_) | Id::First).then_some(Command::Landed(*id))
        });
        page.fallback = Some(|id| match id {
            Id::In(_) => vec![Id::Missing, Id::Other],
            _ => Vec::new(),
        });
        page
    }

    fn run(&mut self, command: Command, _backend: &mut dyn Backend) {
        match command {
            Command::Open => self.is_open = true,
            Command::Close => self.is_open = false,
            Command::Landed(id) => {
                self.landed.push(id);
                if let (true, Id::Row(row)) = (self.chases, id) {
                    self.asked.push(Effect::Focus(Id::Row((row + 1) % 3)));
                }
            }
            Command::Nothing => {}
        }
    }

    fn show(&mut self, ui: &mut Ui<'_, Id>) {
        self.is_revealed = ui.has_gone();
        self.is_marked = ui.focus().cloned().is_some_and(|id| ui.is_marked(&id));
        self.was_revealed |= self.is_revealed;
    }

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
    // What isn't there is no ask that waits: it never comes to be done, nor moves the focus to where the control that
    // has it falls back to, though that would be another control here.
    ask(&mut window, Id::In('a'));
    ask(&mut window, Id::Missing);
    assert_eq!(window.app().focus(), Some(&Id::In('a')));
    window.app_mut().app.has_missing = true;
    window.frame();
    assert_eq!(
        window.app().focus(),
        Some(&Id::In('a')),
        "nor the next frame"
    );
    // What is covered isn't asked for either, nor moves the focus to the layer's first control.
    window.app_mut().app.is_open = true;
    window.frame();
    ask(&mut window, Id::Second);
    assert_eq!(window.app().focus(), Some(&Id::Second));
    ask(&mut window, Id::Other);
    assert_eq!(window.app().focus(), Some(&Id::Second));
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
    // A layer that stays keeps the focus where it is in it; another in its place, by its key, opens on its first.
    window.app_mut().app.is_open = true;
    window.frame();
    ask(&mut window, Id::Second);
    window.frame();
    assert_eq!(window.app().focus(), Some(&Id::Second));
    window.app_mut().app.layer += 1;
    window.frame();
    assert_eq!(window.app().focus(), Some(&Id::First), "another layer");
    window.app_mut().app.is_open = false;
    window.frame();
    assert_eq!(
        window.app().focus(),
        Some(&Id::Other),
        "back to what had it before the first"
    );
}

/// A key opens a layer from wherever the person is, here where the window has just opened. The focus went back to a control that
/// they had never met, so that is as it was: unmarked, and the first key that would press it shows it and sends nothing.
fn a_layer_gives_the_focus_back_to_where_nobody_had_met_it_as_it_was<D: Driver<Focusing>>() {
    for key in [Key::Escape, Key::Enter] {
        let mut window: D = open();
        assert_eq!(window.app().focus(), Some(&Id::Opener));
        window.press(Key::Char('s'), Modifiers::NONE);
        window.app_mut().app.is_open = true;
        window.frame();
        assert_eq!(window.app().focus(), Some(&Id::First));
        assert!(window.app().app.is_marked, "it came there by a key");
        // What the program does at Escape. Enter presses what closes it.
        window.app_mut().app.is_open = key != Key::Escape;
        window.press(key, Modifiers::NONE);
        window.frame();
        assert!(!window.app().app.is_open, "{key:?}");
        for has_met in [false, true] {
            assert_eq!(window.app().focus(), Some(&Id::Opener), "{key:?}");
            let app = &window.app().app;
            assert_eq!((app.is_marked, app.is_open), (has_met, false), "{key:?}");
            window.press(Key::Enter, Modifiers::NONE);
            window.frame();
        }
        assert!(
            window.app().app.is_open,
            "{key:?}: a key they had seen it before"
        );
    }
}

/// It is a person who goes there now, though the window had put the focus there before.
fn a_key_that_goes_back_to_where_nobody_had_met_it_shows_it<D: Driver<Focusing>>() {
    let mut window: D = open();
    window.press(Key::Char('s'), Modifiers::NONE);
    ask(&mut window, Id::Other);
    window.tab(true);
    window.frame();
    while window.app().focus() != Some(&Id::Opener) {
        window.tab(true);
        window.frame();
    }
    assert!(window.app().app.is_marked);
}

/// What opens beside the rest gives the focus back as a layer does, wherever in it that is by then. What goes in it alone falls as it
/// would elsewhere, and whoever has left it stays where they are.
fn a_region_that_goes_gives_the_focus_back_to_what_had_it_before_it_came_in<D: Driver<Focusing>>() {
    let (a, b) = (Id::In('a'), Id::In('b'));
    for (path, left, lands) in [
        (vec![Id::Row(1), a, b], vec![], Id::Row(1)),
        (vec![Id::Row(1), a, b], vec!['a'], Id::Other),
        (vec![Id::Row(1), a, Id::Row(2)], vec![], Id::Row(2)),
        (vec![Id::Row(1), a, Id::Row(2), b], vec![], Id::Row(2)),
    ] {
        let mut window: D = open();
        window.app_mut().app.gives = true;
        for id in &path {
            ask(&mut window, *id);
        }
        window.app_mut().app.shown = left.clone();
        window.frame();
        assert_eq!(window.app().focus(), Some(&lands), "{path:?}, {left:?}");
    }
}

/// It is another control, of another layer, and what a program keeps of the first doesn't know of the focus otherwise.
fn a_layer_in_the_place_of_another_is_told_of_though_its_first_control_has_the_same_name<
    D: Driver<Focusing>,
>() {
    let mut window: D = open();
    window.app_mut().app.is_open = true;
    window.frame();
    for times in 1..4 {
        assert_eq!(window.app().focus(), Some(&Id::First));
        assert_eq!(window.app().app.landed, vec![Id::First; times]);
        window.frame();
        assert_eq!(window.app().app.landed.len(), times, "once for each");
        window.app_mut().app.layer += 1;
        window.frame();
    }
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

/// A program that gives the focus back to the same name in what is new hears that it landed there, each time: what it keeps
/// of the new one doesn't know of the focus otherwise.
fn the_focus_lands_anew_on_the_same_name_in_a_new_generation<D: Driver<Focusing>>() {
    let mut window: D = open();
    ask(&mut window, Id::In('a'));
    for times in 2..6 {
        window.app_mut().app.generation += 1;
        ask(&mut window, Id::In('a'));
        assert_eq!(window.app().focus(), Some(&Id::In('a')));
        assert_eq!(window.app().app.landed, vec![Id::In('a'); times]);
        window.frame();
        assert_eq!(window.app().app.landed.len(), times, "once for each");
    }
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

fn a_cycle_of_controls_that_ask_for_the_next_moves_the_focus_a_few_times_and_stops<
    D: Driver<Focusing>,
>() {
    let mut window: D = open();
    window.app_mut().app.chases = true;
    ask(&mut window, Id::Row(0));
    // Each landing is a move: the first by the ask, and three by what the rows asked, the toolkit's cap of four.
    let moves = window.app().app.landed.clone();
    assert_eq!(moves, [Id::Row(0), Id::Row(1), Id::Row(2), Id::Row(0)]);
    assert_eq!(window.app().focus(), Some(&Id::Row(0)));
    for _ in 0..3 {
        window.frame();
    }
    assert_eq!(
        window.app().app.landed,
        moves,
        "nothing moves without input"
    );
    assert_eq!(window.app().focus(), Some(&Id::Row(0)));
}

/// A layer that closes gives the focus back to the control that had it, and a program to the one it came from, by the
/// program or by a person. Nobody moved it, so nothing scrolls. The next key that moves it does.
fn a_focus_that_is_given_back_scrolls_nothing<D: Driver<Focusing>>() {
    let mut window: D = open();
    ask(&mut window, Id::In('b'));
    window.app_mut().app.is_open = true;
    window.frame();
    assert_eq!(window.app().focus(), Some(&Id::First));
    assert!(window.app().app.is_revealed, "what a layer opens on");
    window.app_mut().app.is_open = false;
    window.press(Key::Escape, Modifiers::NONE);
    window.frame();
    assert_eq!(window.app().focus(), Some(&Id::In('b')));
    assert!(!window.app().app.is_revealed, "from the layer");

    let back = |from| Effect::Return {
        from,
        to: Id::Row(2),
    };
    ask(&mut window, Id::Other);
    window.app_mut().app.asked.push(back(Id::Other));
    window.frame();
    assert_eq!(window.app().focus(), Some(&Id::In('b')));
    assert!(!window.app().app.is_revealed, "from the program");

    window.tab(true);
    window.frame();
    assert_eq!(window.app().focus(), Some(&Id::In('a')));
    assert!(window.app().app.is_revealed, "a person moves it");
    window.app_mut().app.asked.push(back(Id::In('a')));
    window.frame();
    assert_eq!(window.app().focus(), Some(&Id::In('b')));
    assert!(!window.app().app.is_revealed, "where they came from");
}

/// What a program gives the focus back to needs no other control to be there, and what has gone elsewhere since stays there.
fn a_focus_is_given_back_from_the_control_that_is_left_alone<D: Driver<Focusing>>() {
    for (at, goes, to, lands) in [
        // The control to go to otherwise isn't there, and what had the focus is.
        (Id::Other, false, Id::Missing, Id::In('b')),
        // Neither is there.
        (Id::Other, true, Id::Missing, Id::Other),
        // The focus is on another than the one that is left, from which it still goes back to where it came from.
        (Id::In('a'), false, Id::Row(2), Id::In('a')),
    ] {
        let mut window: D = open();
        ask(&mut window, Id::In('b'));
        ask(&mut window, at);
        if goes {
            window.app_mut().app.shown = vec!['a'];
        }
        let back = Effect::Return {
            from: Id::Other,
            to,
        };
        window.app_mut().app.asked.push(back);
        window.frame();
        assert_eq!(
            window.app().focus(),
            Some(&lands),
            "to {to:?}, gone: {goes}"
        );
        if at == Id::In('a') {
            let to = Id::Row(2);
            window
                .app_mut()
                .app
                .asked
                .push(Effect::Return { from: at, to });
            window.frame();
            assert_eq!(window.app().focus(), Some(&Id::In('b')));
        }
    }
}

/// Where the control that had it is gone, the focus lands on another, where the person never was: after a key it comes into
/// view, marked, and after a tap the view stays. So it does from a layer that closes as its opener goes, from a program that
/// gives it back, and from a control that goes alone.
fn a_focus_whose_control_is_gone_comes_into_view_after_a_key_alone<D: Driver<Focusing>>() {
    let to_row = Effect::Return {
        from: Id::Other,
        to: Id::Row(2),
    };
    for by_key in [true, false] {
        for (how, lands) in [
            ("a layer", Id::Other),
            ("a layer, another view", Id::Other),
            ("a program", Id::Row(2)),
            ("alone", Id::Other),
        ] {
            let mut window: D = open();
            ask(&mut window, Id::In('b'));
            match how {
                "a program" => ask(&mut window, Id::Other),
                "alone" => {}
                _ => {
                    window.app_mut().app.is_open = true;
                    window.frame();
                }
            }
            if by_key {
                window.press(Key::Escape, Modifiers::NONE);
            } else {
                // Beneath all that the page has.
                window.click(Point::new(290.0, 390.0));
            }
            window.frame();
            // The service answers later, and all of it goes in one frame.
            let app = &mut window.app_mut().app;
            app.is_open = false;
            app.was_revealed = false;
            if how == "a layer, another view" {
                app.generation += 1;
            } else {
                app.shown = vec!['a'];
            }
            if how == "a program" {
                app.asked.push(to_row.clone());
            }
            window.frame();
            let case = format!("{how}, by key: {by_key}");
            assert_eq!(window.app().focus(), Some(&lands), "{case}");
            assert_eq!(window.app().app.was_revealed, by_key, "{case}");
            assert_eq!(window.app().app.is_marked, by_key, "{case}");
        }
    }
}

/// The view that comes back has a new generation, so that a control in it is another than the one that had the focus as
/// it was left, though both have the same name: Back between two views of one kind.
fn a_view_that_comes_back_gives_the_focus_back_and_is_not_scrolled_to_it<D: Driver<Focusing>>() {
    let mut window: D = open();
    for from in [Id::Other, Id::In('b')] {
        ask(&mut window, Id::In('a'));
        ask(&mut window, from);
        assert!(window.app().app.is_revealed, "{from:?} is asked for");
        window.app_mut().app.generation += 1;
        let back = Effect::Restore(Id::In('b'));
        window.app_mut().app.asked.push(back);
        window.frame();
        assert_eq!(window.app().focus(), Some(&Id::In('b')), "from {from:?}");
        assert!(!window.app().app.is_revealed, "from {from:?}");
    }
    window.frame();
    assert_eq!(window.app().focus(), Some(&Id::In('b')), "it stays there");
}

/// What isn't there, a region that Tab passes by, and what a layer covers.
fn a_test_goes_straight_to_what_tab_stops_at_and_to_nothing_else<D: Driver<Focusing>>() {
    let mut window: D = open();
    go_to(&mut window, &Id::Row(1));
    assert_eq!(window.app().focus(), Some(&Id::Row(1)));
    for (is_open, id) in [(false, Id::Missing), (false, Id::View), (true, Id::Other)] {
        let mut window: D = open();
        window.app_mut().app.is_open = is_open;
        window.frame();
        let went = std::panic::AssertUnwindSafe(|| go_to(&mut window, &id));
        let why = std::panic::catch_unwind(went).err();
        let why = why.and_then(|it| it.downcast::<String>().ok());
        let is_refused = |it: Box<String>| it.starts_with("Tab doesn't stop at");
        assert!(why.is_some_and(is_refused), "it went to {id:?}");
    }
}
