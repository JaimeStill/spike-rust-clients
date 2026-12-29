//! The actions on a thing beside its name, at every width: what shows, what is in the menu, and what a person and a tool do there.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use crate::reading::{arrive, usual};
use native_components::glyph::octicons;
use native_components::layout::{Measure, Part, Room};
use native_components::{Action, Actions, Contents, Theme};
use native_contract::{Driver, Mark, Watched};
use native_frame::App;
use native_interface::aria::{Action as Asks, Role};
use native_interface::{Control, Key, Kind, Modifiers, SelectOption, Shortcut, node_id};
use native_surface::{Backend, Input, Job, Laid, Rect};
use native_view::Pressing;
use native_view::{Page, Ui};
use std::rc::Rc;

on_egui!(
    at_every_width_what_shows_keeps_the_rules,
    how_long_the_name_is_changes_no_action,
    a_long_name_takes_three_lines_at_the_most,
    an_action_that_says_another_thing_moves_nothing,
    keys_do_an_action_of_the_menu_and_tab_does_none,
    a_letter_is_the_page_s_until_the_menu_is_open,
    an_action_that_can_t_be_used_says_why_and_is_not_done,
    a_tool_hears_a_menu_and_does_what_is_in_it,
);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Id {
    Bar,
    Name,
    Do(usize),
    More,
    After,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Act {
    Do(usize),
    Shortcut,
}

/// What a person can do with a file, and the same in German and in one long word each.
const FILE: [&str; 4] = ["Ask about this", "Download", "Open a copy", "Delete"];
const OTHERS: [[&str; 4]; 2] = [
    [
        "Dazu fragen",
        "Herunterladen",
        "Kopie in einem anderen Programm öffnen",
        "Löschen",
    ],
    [
        "Donaudampfschifffahrtsgesellschaft",
        "A",
        "Kraftfahrzeughaftpflichtversicherung",
        "X",
    ],
];
const DELETE: usize = 3;
/// Why the copy can't be opened where it can't.
const WHY: &str = "Nothing on this computer opens such a file.";

struct Bar {
    theme: Theme,
    names: [&'static str; 4],
    name: &'static str,
    always: usize,
    refused: Option<usize>,
    /// What the second may come to say instead.
    others: &'static [&'static str],
    actions: Option<Actions<Id>>,
    did: Vec<Act>,
}

impl Bar {
    fn new() -> Self {
        Self {
            theme: usual(false),
            names: FILE,
            name: "Retention schedule.pdf",
            always: 1,
            refused: None,
            others: &[],
            actions: None,
            did: Vec::new(),
        }
    }

    fn actions(&self) -> &Actions<Id> {
        self.actions.as_ref().unwrap()
    }
}

struct Words<'a, 'u>(&'a mut Ui<'u, Id>);

impl Measure<Id> for Words<'_, '_> {
    fn lay(&mut self, job: Job) -> Rc<Laid> {
        self.0.backend.lay(job)
    }

    fn size(&mut self, _: &Id, _: Room) -> Option<(f32, f32)> {
        None
    }
}

impl App for Bar {
    type Id = Id;
    type Command = Act;

    fn begin(&mut self, input: &Input, _: Pressing, backend: &mut dyn Backend) {
        let icons = [
            octicons::QUOTE,
            octicons::DOWNLOAD,
            octicons::OPEN,
            octicons::TRASH,
        ];
        let all = self.names.iter().zip(icons).enumerate();
        let all = all.map(|(at, (name, icon))| Action {
            id: Id::Do(at),
            name: (*name).to_owned(),
            icon,
            others: self
                .others
                .iter()
                .filter(|_| at == 1)
                .map(|it| (*it).to_owned())
                .collect(),
            destroys: at == DELETE,
        });
        let all = (all.collect(), self.always);
        let width = input.size.0;
        self.actions = Some(Actions::with_name(backend, &self.theme, all, width));
    }

    fn page(&self) -> Page<'_, Id, Act> {
        let mut page = Page::default();
        page.open(Id::Bar, Control::inert("File", Role::Group), Vec::new());
        page.add(Id::Name, Control::inert(self.name, Role::Heading));
        let why = |at: usize| (self.refused == Some(at)).then(|| WHY.to_owned());
        let at_of = |it: &Action<Id>| match it.id {
            Id::Do(at) => at,
            _ => unreachable!(),
        };
        for action in self.actions().shown() {
            let at = at_of(action);
            let mut control = Control::button(action.name.as_str(), Act::Do(at));
            control.refused = why(at);
            page.add(action.id, control);
        }
        let options = self.actions().in_menu().iter().map(|it| SelectOption {
            refused: why(at_of(it)),
            ..it.option(Act::Do(at_of(it)))
        });
        let options: Vec<_> = options.collect();
        if !options.is_empty() {
            page.add(
                Id::More,
                Control::new("More actions", Kind::Menu { options }),
            );
        }
        page.close();
        page.add(Id::After, Control::button("After", Act::Shortcut));
        page.shortcuts.push(Shortcut {
            character: 'd',
            command: Act::Shortcut,
        });
        page
    }

    fn run(&mut self, act: Act, _: &mut dyn Backend) {
        self.did.push(act);
    }

    fn show(&mut self, ui: &mut Ui<'_, Id>) {
        let theme = self.theme.clone();
        let window = ui.window();
        ui.backend.fill(window, 0.0, theme.bg.base);
        let page = Contents::of(ui, &Id::Bar);
        let name = Job::new(self.name, theme.title(theme.size.l));
        let name = Part::words(name).key(Id::Name);
        let bar = self.actions().bar(&theme, Some(name), Id::More);
        let places = page.lay(bar, &mut Words(ui), window.width());
        ui.place(
            &Id::Bar,
            Rect::sized(window.corner(), window.width(), places.height()),
        );
        for (id, place) in places.keyed() {
            match id {
                Id::Name => ui.place(id, place),
                Id::More => self.actions().show_menu(ui, &theme, id, place),
                _ => self.actions().show(ui, &theme, id, place),
            }
        }
        for (at, words) in places.words() {
            ui.backend.text(at, &words, None);
        }
        let place = Rect::sized(window.corner().moved(0.0, 300.0), 120.0, 30.0);
        native_components::button_filling(
            ui,
            &theme,
            native_components::Kind::Plain,
            (&Id::After, "After"),
            place,
        );
    }
}

const HIGH: f32 = 400.0;

fn open<D: Driver<Bar>>(width: f32, change: impl FnOnce(&mut Bar)) -> D {
    let mut bar = Bar::new();
    change(&mut bar);
    let mut window = D::open((width, HIGH), Watched::new(bar));
    window.frame();
    window.rest();
    window
}

fn place<D: Driver<Bar>>(window: &D, id: Id) -> Option<Rect> {
    let mut places = window.app().places();
    places.find(|it| *it.0 == id).map(|it| it.1)
}

/// The words that are painted.
fn texts<D: Driver<Bar>>(window: &D) -> Vec<String> {
    let marks = window.app().marks().iter();
    let texts = marks.filter_map(|mark| match mark {
        Mark::Text(text) => Some(text.text.clone()),
        _ => None,
    });
    texts.collect()
}

fn did<D: Driver<Bar>>(window: &mut D) -> Vec<Act> {
    std::mem::take(&mut window.app_mut().app.did)
}

fn press<D: Driver<Bar>>(window: &mut D, key: Key) {
    window.press(key, Modifiers::NONE);
    window.rest();
}

fn at_every_width_what_shows_keeps_the_rules<D: Driver<Bar>>() {
    let large = usual(false).with_text(Theme::LARGEST);
    for theme in [usual(false), large] {
        for (names, always) in [FILE, OTHERS[0], OTHERS[1]]
            .into_iter()
            .flat_map(|it| [(it, 0), (it, 1), (it, 2)])
        {
            let mut window = open::<D>(280.0, |bar| {
                bar.theme = theme.clone();
                bar.names = names;
                bar.always = always;
            });
            let (mut before, mut was_beneath) = ((0, 0), false);
            let mut forms = 0;
            for step in 0..190_u16 {
                let width = 280.0 + 8.0 * f32::from(step);
                window.resize((width, HIGH));
                window.frame();
                let when = format!("{names:?} at {width}, text {}", theme.size.m);
                let actions = window.app().app.actions();
                let (shown, hidden) = (actions.shown().len(), actions.in_menu().len());
                // Each is in one of the two places, in its order, and a menu holds two at the least.
                assert_eq!(shown + hidden, names.len(), "{when}");
                assert_ne!(hidden, 1, "{when}: a menu of one");
                assert!(shown >= always, "{when}: one of the first is hidden");
                let painted = texts(&window);
                let is_worded = |name: &&&str| painted.iter().any(|it| it == **name);
                let worded = names[..shown].iter().filter(is_worded).count();
                // As the room grows, no fewer of them show, and no fewer have their words, but as they come from their own line to
                // stand beside the name.
                let is_beneath = actions.is_beneath();
                let comes = was_beneath && !is_beneath;
                was_beneath = is_beneath;
                assert!(
                    comes || (shown, worded) >= before,
                    "{when}: {before:?}, then {shown}, {worded}"
                );
                forms += usize::from((shown, worded) != before);
                before = (shown, worded);
                if worded > 0 {
                    assert!(
                        painted.iter().any(|it| it == names[0]),
                        "{when}: {painted:?}"
                    );
                }
                // They stand at the right, side by side, and what deletes last of all.
                let ids = (0..shown).map(Id::Do);
                let ids = ids.chain((hidden > 0).then_some(Id::More));
                let places: Vec<_> = ids.map(|id| place(&window, id).unwrap()).collect();
                let is_main = places.first().is_some_and(|own| {
                    let mut marks = window.app().marks().iter();
                    marks.any(|it| matches!(it, Mark::Fill(at, ink) if at == own && *ink == theme.primary.solid))
                });
                assert_eq!(is_main, always > 0, "{when}: the main one looks so");
                let last = places.last().unwrap();
                assert!((last.right - width).abs() < 0.6, "{when}: {last:?}");
                for pair in places.windows(2) {
                    let is_apart = pair[1].left - pair[0].right > theme.space.xs2 - 0.6;
                    assert!(is_apart && pair[0].top == pair[1].top, "{when}: {pair:?}");
                }
                if hidden == 0 {
                    let by = places[shown - 1].left - places[shown - 2].right;
                    assert!(by > theme.space.s - 0.6, "{when}: {by} before Delete");
                }
                // The name has its room, beside the least of them somewhat less, and the whole width over them.
                let name = place(&window, Id::Name).unwrap();
                if is_beneath {
                    assert!(name.bottom <= places[0].top, "{when}: {name:?}");
                } else {
                    let least = if worded > 0 { 13.5 } else { 11.0 };
                    let room = places[0].left;
                    assert!(room >= theme.em(least), "{when}: {room} for the name");
                }
            }
            assert_eq!(before, (4, 4), "{names:?}: all of them show in the end");
            assert!(!was_beneath, "{names:?}: beside the name");
            assert!(forms >= 3, "{names:?}: only {forms} forms");
        }
    }
}

/// Beside the actions or over them, so that it never pushes far down what it is the name of.
fn a_long_name_takes_three_lines_at_the_most<D: Driver<Bar>>() {
    for theme in [usual(false), usual(false).with_text(Theme::LARGEST)] {
        let line = theme.title(theme.size.l).line;
        let mut window = open::<D>(320.0, |bar| {
            bar.theme = theme.clone();
            bar.name = "bill-of-lading-of-the-harbor-warehouse-1900.pdf";
        });
        // From a phone of 390 on, or as many letters of a larger size. In less the actions are icons beside four lines at the most.
        for step in 0..120_u16 {
            let width = theme.em(24.0) + 8.0 * f32::from(step);
            window.resize((width, HIGH));
            window.frame();
            let name = place(&window, Id::Name).unwrap();
            let lines = (name.height() / line).round();
            assert!(lines <= 3.0, "{lines} at {width}, text {}", theme.size.m);
        }
    }
}

fn how_long_the_name_is_changes_no_action<D: Driver<Bar>>() {
    let words = "The minutes of the harbor's council, with all that was said on the pier, 1906.pdf";
    // This one has few places to break at.
    let joined = "bill-of-lading-of-the-harborwarehouseandcustomsoffice-1900.pdf";
    for width in [320.0, 390.0, 560.0, 800.0] {
        let places = |name| {
            let window = open::<D>(width, |bar| bar.name = name);
            [0, 1, 2, 3].map(|at| place(&window, Id::Do(at)))
        };
        for long in [words, joined] {
            assert_eq!(places("a"), places(long), "{width}: {long}");
        }
    }
}

/// What a download says once it is under way takes the room that it had, so that a second press meets the same action.
fn an_action_that_says_another_thing_moves_nothing<D: Driver<Bar>>() {
    let says = |own: &'static str, others: &'static [&'static str]| {
        let window = open::<D>(1200.0, |bar| {
            bar.names[1] = own;
            bar.others = others;
        });
        assert!(texts(&window).iter().any(|it| it == own));
        [0, 1, 2, 3].map(|at| place(&window, Id::Do(at)))
    };
    let of = says("Download", &["Stop saving"]);
    assert_eq!(of, says("Stop saving", &["Download"]));
    assert_ne!(of, says("Download", &[]), "it has the room of its own word");
}

/// A window so narrow that all but the main one are in the menu, which has the focus.
fn at_the_menu<D: Driver<Bar>>(change: impl FnOnce(&mut Bar)) -> D {
    let mut window = open::<D>(300.0, change);
    assert_eq!(window.app().app.actions().in_menu().len(), 3);
    arrive(&mut window);
    arrive(&mut window);
    assert_eq!(window.app().focus(), Some(&Id::More));
    window
}

fn is_open<D: Driver<Bar>>(window: &D) -> bool {
    let places = window.app().places();
    places.filter(|it| *it.0 == Id::More).count() > 1
}

fn keys_do_an_action_of_the_menu_and_tab_does_none<D: Driver<Bar>>() {
    let mut window = at_the_menu::<D>(|_| ());
    for (keys, does) in [
        (&[Key::Enter, Key::Enter][..], Some(1)),
        (&[Key::Down, Key::Down, Key::Space], Some(2)),
        (&[Key::Up, Key::Enter], Some(3)),
        (&[Key::Space, Key::End, Key::Home, Key::Enter], Some(1)),
        (&[Key::Enter, Key::Char('o'), Key::Enter], Some(2)),
        (&[Key::Enter, Key::Down, Key::Escape], None),
    ] {
        for key in keys {
            press(&mut window, *key);
        }
        let done: Vec<_> = does.into_iter().map(Act::Do).collect();
        assert_eq!(did(&mut window), done, "{keys:?}");
        assert!(!is_open(&window), "{keys:?}");
        assert_eq!(window.app().focus(), Some(&Id::More), "{keys:?}");
    }
    // What closes it without a choice: none of these asks for an action.
    let held = |shift, alt| Modifiers {
        shift,
        alt,
        ..Modifiers::NONE
    };
    for held in [held(true, false), held(false, true)] {
        press(&mut window, Key::Enter);
        window.press(Key::Up, held);
        window.rest();
        assert!(!is_open(&window), "{held:?}");
        assert_eq!(did(&mut window), [], "{held:?}");
    }
    press(&mut window, Key::Enter);
    arrive(&mut window);
    assert!(!is_open(&window));
    assert_eq!(did(&mut window), []);
    assert_eq!(window.app().focus(), Some(&Id::After));
}

fn a_letter_is_the_page_s_until_the_menu_is_open<D: Driver<Bar>>() {
    let mut window = at_the_menu::<D>(|_| ());
    press(&mut window, Key::Char('d'));
    assert_eq!(did(&mut window), [Act::Shortcut]);
    assert!(!is_open(&window));
    press(&mut window, Key::Enter);
    // From Download on to the next that begins so.
    press(&mut window, Key::Char('d'));
    assert_eq!(did(&mut window), []);
    press(&mut window, Key::Enter);
    assert_eq!(did(&mut window), [Act::Do(DELETE)]);
}

fn an_action_that_can_t_be_used_says_why_and_is_not_done<D: Driver<Bar>>() {
    let mut window = at_the_menu::<D>(|bar| bar.refused = Some(2));
    press(&mut window, Key::Enter);
    press(&mut window, Key::Down);
    let says = |window: &D| texts(window).join("\n").contains(WHY);
    assert!(says(&window), "{:?}", texts(&window));
    press(&mut window, Key::Enter);
    assert_eq!(did(&mut window), []);
    assert!(is_open(&window), "it stays, for what it says");
    let node = window.told(|heard| {
        let list = &heard.nodes[&heard.nodes[&node_id(&Id::More)].children[0]];
        heard.nodes[&list.children[1]].clone()
    });
    assert!(node.disabled && !node.actions.contains(&Asks::Click));
    assert_eq!(node.description.as_deref(), Some(WHY));
    // The next can be done all the same.
    press(&mut window, Key::Down);
    press(&mut window, Key::Enter);
    assert_eq!(did(&mut window), [Act::Do(DELETE)]);
    // One that could be used by now does nothing for as long as the menu says why not, and is done once a person opens it again.
    let mut window = at_the_menu::<D>(|bar| bar.refused = Some(2));
    press(&mut window, Key::Enter);
    press(&mut window, Key::Down);
    window.app_mut().app.refused = None;
    window.rest();
    assert!(says(&window));
    press(&mut window, Key::Enter);
    assert_eq!((did(&mut window), is_open(&window)), (vec![], true));
    for key in [Key::Escape, Key::Enter, Key::Down, Key::Enter] {
        press(&mut window, key);
    }
    assert_eq!(did(&mut window), [Act::Do(2)]);
    // Where it shows as itself, a person who points at it reads the same.
    let mut window = open::<D>(1200.0, |bar| bar.refused = Some(2));
    assert!(!says(&window));
    let at = place(&window, Id::Do(2)).unwrap().center();
    window.point(at);
    for _ in 0..60 {
        window.frame();
    }
    assert!(says(&window), "{:?}", texts(&window));
}

fn a_tool_hears_a_menu_and_does_what_is_in_it<D: Driver<Bar>>() {
    let mut window = at_the_menu::<D>(|_| ());
    let own = node_id(&Id::More);
    let button = window.told(|heard| heard.nodes[&own].clone());
    assert_eq!(button.role, Role::Button);
    assert!(button.opens_menu && button.children.is_empty());
    assert_eq!(button.expanded, Some(false));
    let ask = |window: &mut D, action, node| {
        window.ask(action, node);
        window.frame();
        window.rest();
    };
    ask(&mut window, Asks::Expand, own);
    let (list, items) = window.told(|heard| {
        assert_eq!(heard.nodes[&own].expanded, Some(true));
        let list = heard.nodes[&heard.nodes[&own].children[0]].clone();
        let items = list
            .children
            .iter()
            .map(|it| (*it, heard.nodes[it].clone()));
        let items: Vec<_> = items.collect();
        (list, items)
    });
    assert_eq!((list.role, list.size), (Role::Menu, Some(3)));
    for (at, (_, item)) in items.iter().enumerate() {
        assert_eq!(item.role, Role::MenuItem);
        assert_eq!(item.label.as_deref(), Some(FILE[at + 1]));
        assert_eq!((item.position, item.selected), (Some(at + 1), None));
    }
    ask(&mut window, Asks::Click, items[1].0);
    assert_eq!(did(&mut window), [Act::Do(2)]);
    assert!(!is_open(&window));
}
