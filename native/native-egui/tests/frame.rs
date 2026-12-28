//! What only egui does beneath the toolkit. What every backend does is in the toolkit's contract.

use eframe::App as _;
use egui::Modifiers as Held;
use egui::{Color32, Mesh, Shape, Theme, ViewportId};
use native_catalog::Fonts;
use native_contract::{Driver, Form, PAST, WITHIN, Watched};
use native_egui::Program;
use native_egui::testing::{Contract, Shown as _, Window, open};
use native_frame::App;
use native_interface::{Control, Key, Kind, Modifiers, Shortcut};
use native_surface::{
    Backend, Color, Colors, Family, Field, FillRule, Film, Generic, Level, Paint, Path, Picture,
    Point, Rect, Stroke, Style, Turn, Weight,
};
use native_view::{Hint, Page, Ui};
use std::cell::Cell;
use std::f32::consts::{PI, SQRT_2};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

/// A background with a box on it, and a time after which it wants to be shown again.
struct Sheet {
    background: Color,
    over: Color,
    wake: Option<Duration>,
}

impl App for Sheet {
    type Id = u8;
    type Command = ();

    fn page(&self) -> Page<'_, u8, ()> {
        Page::default()
    }

    fn ground(&self) -> Option<Color> {
        Some(self.background)
    }

    fn run(&mut self, (): (), _backend: &mut dyn Backend) {}

    fn show(&mut self, ui: &mut Ui<'_, u8>) {
        let window = ui.window();
        ui.backend.fill(window, 0.0, self.background);
        ui.backend.fill(window, 0.0, self.over);
        ui.backend.fill(
            Rect::new(0.0, 0.0, 9.0, 9.0),
            0.0,
            Color::new(255, 255, 255),
        );
        if let Some(time) = self.wake {
            ui.backend.wake_after(time);
        }
    }
}

fn shown(background: Color, over: Color, wake: Option<Duration>) -> Window<Sheet> {
    let page = Sheet {
        background,
        over,
        wake,
    };
    let mut window = open((200.0, 100.0), page);
    window.run_steps(3);
    window
}

const DARK: Color = Color::new(20, 20, 24);
const HALF: Color = Color::rgba(255, 255, 255, 128);

#[test]
fn letters_are_blended_for_the_background_whatever_lies_over_it() {
    for (background, theme) in [
        (DARK, Theme::Dark),
        (Color::new(250, 250, 250), Theme::Light),
    ] {
        let window = shown(background, Color::rgba(128, 128, 128, 100), None);
        assert_eq!(window.ctx.theme(), theme);
    }
}

/// A long page is laid out for seconds, and what a person looks at meanwhile is its first frame, or the one that shows it in
/// another scheme.
#[test]
fn each_frame_has_its_letters_blended_for_the_background_it_says() {
    let light = Color::new(250, 250, 250);
    for (background, then) in [(DARK, light), (light, DARK)] {
        let page = Sheet {
            background,
            over: HALF,
            wake: None,
        };
        let ctx = egui::Context::default();
        let mut program = Program::new(&ctx, page, true, &Fonts::shipped().feed([]));
        for (frame, background) in [(1, background), (2, then)] {
            program.app.background = background;
            let mut input = egui::RawInput::default();
            program.raw_input_hook(&ctx, &mut input);
            let mut output = ctx.run_ui(input, |ui| program.show(ui));
            output.textures_delta.clear();
            let had = ctx.fonts(|it| it.options().color_transfer_function);
            let due = ctx.global_style().visuals.text_options;
            assert_eq!(had, due.color_transfer_function, "{background:?}, {frame}");
            assert_eq!(ctx.cumulative_pass_nr(), frame);
        }
    }
}

#[test]
fn a_color_covers_as_much_as_it_says() {
    let window = shown(DARK, HALF, None);
    let mut shapes = window.output().shapes.iter();
    let half = Color32::from_rgba_unmultiplied(255, 255, 255, 128);
    assert!(shapes.any(|it| matches!(&it.shape, Shape::Rect(rect) if rect.fill == half)));
}

#[test]
fn it_wakes_after_the_time_it_is_asked_to() {
    for (wake, least, most) in [
        (None, Duration::MAX, Duration::MAX),
        (
            Some(Duration::from_secs(2)),
            Duration::from_secs(1),
            Duration::from_secs(2),
        ),
        (Some(Duration::ZERO), Duration::ZERO, Duration::ZERO),
    ] {
        let window = shown(DARK, HALF, wake);
        let delay = window.output().viewport_output[&ViewportId::ROOT].repaint_delay;
        assert!((least..=most).contains(&delay), "{wake:?}: {delay:?}");
    }
}

/// A page with one letter that is a command, and how often it was sent.
struct Letter(usize);

impl App for Letter {
    type Id = u8;
    type Command = ();

    fn page(&self) -> Page<'_, u8, ()> {
        let mut page = Page::default();
        page.add(0, Control::button("Settings", ()));
        let character = 's';
        let command = ();
        page.shortcuts.push(Shortcut { character, command });
        page
    }

    fn run(&mut self, (): (), _backend: &mut dyn Backend) {
        self.0 += 1;
    }

    fn show(&mut self, ui: &mut Ui<'_, u8>) {
        ui.place(&0, Rect::new(0.0, 0.0, 90.0, 30.0));
    }
}

/// egui says nothing of Meta on Linux and Windows, so the window's loop does. What it says holds from there on in what
/// one slow frame hands on at once, and no longer than the window has the keyboard.
#[test]
fn a_key_held_with_meta_is_no_command_and_meta_let_go_of_elsewhere_isn_t_held_here() {
    let press_key = |window: &mut Contract<Letter, false>, key| {
        for is_down in [true, false] {
            window.key(key, Modifiers::NONE, is_down);
        }
    };
    let press = |window: &mut Contract<Letter, false>| press_key(window, Key::Char('s'));
    let mut window = Contract::<Letter, false>::open((200.0, 100.0), Watched::new(Letter(0)));
    window.hold_meta(true, Held::NONE);
    press(&mut window);
    // The button's own, which types nothing.
    press_key(&mut window, Key::Enter);
    window.hold_meta(false, Held::NONE);
    window.frame();
    assert_eq!(window.app().app.0, 0, "with Meta held");
    window.hold_meta(true, Held::NONE);
    press(&mut window);
    window.hold_meta(false, Held::NONE);
    press(&mut window);
    window.frame();
    assert_eq!(window.app().app.0, 1, "after it, in the same frame");
    // It goes down here and up in another window.
    window.hold_meta(true, Held::NONE);
    window.frame();
    window.lose();
    window.frame();
    press(&mut window);
    window.frame();
    assert_eq!(window.app().app.0, 2, "after another window had the focus");
}

/// How often each way back and forward was asked for.
#[derive(Default)]
struct Ways(Vec<bool>);

impl App for Ways {
    type Id = u8;
    type Command = bool;

    fn page(&self) -> Page<'_, u8, bool> {
        let mut page = Page::default();
        (page.back, page.forward) = (Some(true), Some(false));
        page
    }

    fn run(&mut self, back: bool, _backend: &mut dyn Backend) {
        self.0.push(back);
    }

    fn show(&mut self, _ui: &mut Ui<'_, u8>) {}
}

/// Which keys go back and forward is the system's: Alt with an arrow is a word's on a Mac. A key held down is one step.
#[test]
fn each_system_s_own_keys_go_back_and_forward() {
    use egui::{Key, os::OperatingSystem::Mac, os::OperatingSystem::Nix};
    let known = [
        (Nix, Key::ArrowLeft, Held::ALT, vec![true]),
        (Nix, Key::ArrowRight, Held::ALT, vec![false]),
        (Nix, Key::ArrowLeft, Held::ALT | Held::SHIFT, vec![]),
        (Nix, Key::ArrowLeft, Held::CTRL, vec![]),
        (Nix, Key::OpenBracket, Held::CTRL | Held::COMMAND, vec![]),
        (Nix, Key::BrowserBack, Held::NONE, vec![true]),
        (Nix, Key::BrowserForward, Held::NONE, vec![false]),
        (Mac, Key::ArrowLeft, Held::ALT, vec![]),
        (Mac, Key::ArrowLeft, Held::MAC_CMD | Held::COMMAND, vec![]),
        (
            Mac,
            Key::OpenBracket,
            Held::MAC_CMD | Held::COMMAND,
            vec![true],
        ),
        (
            Mac,
            Key::CloseBracket,
            Held::MAC_CMD | Held::COMMAND,
            vec![false],
        ),
    ];
    for (system, key, modifiers, went) in known {
        let mut window = open((200.0, 100.0), Ways::default());
        window.ctx.set_os(system);
        for pressed in [true, true, false] {
            window.input_mut().events.push(egui::Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers,
            });
        }
        window.step();
        let ways = &window.app().0;
        assert_eq!(*ways, went, "{key:?} with {modifiers:?} on {system:?}");
    }
}

/// The same with a field that has the focus, or without one.
struct Written {
    ways: Vec<bool>,
    has_field: bool,
}

impl App for Written {
    type Id = u8;
    type Command = bool;

    fn page(&self) -> Page<'_, u8, bool> {
        let mut page = Page::default();
        if self.has_field {
            page.add(0, Control::new("Search", Kind::Field { submit: true }));
        }
        (page.back, page.forward) = (Some(true), Some(false));
        page
    }

    fn run(&mut self, back: bool, _backend: &mut dyn Backend) {
        self.ways.push(back);
    }

    fn show(&mut self, ui: &mut Ui<'_, u8>) {
        if self.has_field {
            let field = Field {
                text: &mut String::new(),
                rect: ui.window(),
                style: WORDS,
                marks: (WORDS.color, WORDS.color),
                lines: false,
                is_short: false,
            };
            ui.edit(&0, field);
        }
    }
}

/// A key that is pressed while an input method composes is the input method's. What was composed can end with nothing said of
/// it: its field goes, or the window loses the keyboard, and the keys are the page's again.
#[test]
fn a_key_of_an_input_method_goes_nowhere_until_that_is_over() {
    let left = |pressed| egui::Event::Key {
        key: egui::Key::ArrowLeft,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: Held::ALT,
    };
    let composed = |text: &str| {
        egui::Event::Ime(egui::ImeEvent::Preedit {
            text: text.to_owned(),
            active_range_chars: None,
        })
    };
    let lost = [false, true].map(egui::Event::WindowFocused);
    for (ends, has_field, went) in [
        (vec![], true, 0),
        (vec![composed("")], true, 1),
        (vec![], false, 1),
        (lost.to_vec(), true, 1),
    ] {
        let page = Written {
            ways: Vec::new(),
            has_field: true,
        };
        let mut window = open((200.0, 100.0), page);
        window.ctx.set_os(egui::os::OperatingSystem::Nix);
        window.run_steps(3);
        assert_eq!(window.program().focus(), Some(&0));
        let mut step = |events: Vec<egui::Event>, has_field| {
            window.app().has_field = has_field;
            window.input_mut().events.extend(events);
            window.step();
            window.app().ways.len()
        };
        let press = || vec![left(true), left(false)];
        assert_eq!(step([vec![composed("a")], press()].concat(), true), 0);
        let case = format!("{ends:?}, with a field: {has_field}");
        assert_eq!(step(ends, has_field), 0, "{case}");
        assert_eq!(step(press(), has_field), went, "{case}");
    }
}

/// Two fields that send what is written on Enter, and a button between them.
#[derive(Default)]
struct Sends {
    texts: [String; 2],
    sent: usize,
    /// Whether the first field and the button are away, as in a dialog that is closed.
    is_away: bool,
    /// How many pages were gone to, each with fields of the same names.
    visits: u64,
}

/// What a command of [`Sends`] is: this was written there, or it is to be sent.
type Act = Option<(usize, String)>;

/// A name for what comes after a word was begun, what does, and how many of the two Enters that follow send: where each of it
/// has its own frame, and where all of it is in one, if it can be.
type Way = (&'static str, Vec<Vec<egui::Event>>, usize, Option<usize>);

impl App for Sends {
    type Id = usize;
    type Command = Act;

    fn page(&self) -> Page<'_, usize, Act> {
        let mut page = Page::default();
        let (submit, urgent) = (None, None);
        page.open(
            3,
            Control::inert("View", native_interface::aria::Role::Main),
            Vec::new(),
        );
        page.generation(3, self.visits);
        if !self.is_away {
            page.add(0, Control::new("Message", Kind::Area { submit, urgent }));
            page.add(2, Control::button("Beside", None));
        }
        let (submit, urgent) = (None, None);
        page.add(1, Control::new("Other", Kind::Area { submit, urgent }));
        page.close();
        page.write = Some(|id, text| Some(Some((*id, text))));
        page
    }

    fn run(&mut self, written: Act, _backend: &mut dyn Backend) {
        match written {
            Some((id, text)) => self.texts[id] = text,
            None => self.sent += 1,
        }
    }

    fn show(&mut self, ui: &mut Ui<'_, usize>) {
        for (id, top) in [(0, 0.0), (1, 60.0)] {
            if self.is_away && id == 0 {
                continue;
            }
            let field = Field {
                text: &mut self.texts[id].clone(),
                rect: Rect::new(0.0, top, 200.0, top + 30.0),
                style: WORDS,
                marks: (WORDS.color, WORDS.color),
                lines: true,
                is_short: false,
            };
            ui.edit(&id, field);
        }
        if !self.is_away {
            ui.place(&2, Rect::new(0.0, 30.0, 200.0, 60.0));
        }
    }
}

/// An Enter that may be meant to confirm what is composed sends no half-written message, also where the input method was cut off
/// in mid-word, whether the desktop says that the word is gone before the window's loss, after, or not at all. It costs one Enter at
/// most, and none once the person did anything else in the field, went to another, or the field was away or is another page's.
#[test]
fn an_enter_that_may_be_for_an_input_method_sends_nothing() {
    use egui::{Event, ImeEvent};
    fn key(key: egui::Key, modifiers: Held) -> Vec<Event> {
        let each = [true, false].map(|pressed| Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers,
        });
        each.into()
    }
    fn composed(text: &str) -> Vec<Event> {
        vec![Event::Ime(ImeEvent::Preedit {
            text: text.to_owned(),
            active_range_chars: None,
        })]
    }
    let tab = || key(egui::Key::Tab, Held::NONE);
    let back = || key(egui::Key::Tab, Held::SHIFT);
    let lost = || vec![Event::WindowFocused(false)];
    let had = || vec![Event::WindowFocused(true)];
    let committed = || vec![Event::Ime(ImeEvent::Commit("ni".into()))];
    let written = || vec![Event::Text("x".into())];
    // An Enter in the frame of a word's end may be the one that ended it. Where Tab is in it, or the field goes, it takes its frames.
    let ways: [Way; 18] = [
        ("goes on", vec![], 0, Some(0)),
        ("confirmed", vec![committed()], 2, Some(1)),
        (
            "cleared and confirmed",
            vec![[composed(""), committed()].concat()],
            2,
            Some(1),
        ),
        ("cleared", vec![composed("")], 1, Some(1)),
        ("lost", vec![lost(), had()], 1, Some(1)),
        (
            "lost, cleared",
            vec![lost(), had(), composed("")],
            1,
            Some(1),
        ),
        (
            "cleared, lost",
            vec![composed(""), lost(), had()],
            1,
            Some(1),
        ),
        (
            "lost, confirmed",
            vec![lost(), committed(), had()],
            2,
            Some(1),
        ),
        (
            "lost, written on",
            vec![lost(), had(), written()],
            2,
            Some(2),
        ),
        (
            "lost, composed on",
            vec![lost(), had(), composed("n")],
            0,
            Some(0),
        ),
        (
            "lost, another key",
            vec![lost(), had(), key(egui::Key::ArrowLeft, Held::NONE)],
            2,
            Some(2),
        ),
        (
            "lost, copied",
            vec![lost(), had(), vec![Event::Copy]],
            2,
            Some(2),
        ),
        ("left", vec![tab(), vec![], back(), composed("")], 1, None),
        (
            "cleared, left",
            vec![[composed(""), tab()].concat(), vec![], back()],
            1,
            None,
        ),
        (
            "cleared, then left",
            vec![composed(""), tab(), back()],
            1,
            None,
        ),
        (
            "left for another",
            vec![tab(), vec![], tab(), composed("")],
            2,
            None,
        ),
        ("away", vec![lost(), had(), vec![], back(), back()], 2, None),
        ("another page", vec![lost(), had(), vec![]], 2, None),
    ];
    for held in [Held::NONE, Held::CTRL | Held::COMMAND] {
        for in_one_frame in [false, true] {
            for (what, after, apart, together) in &ways {
                let sends = if in_one_frame {
                    *together
                } else {
                    Some(*apart)
                };
                let Some(sends) = sends else {
                    continue;
                };
                let mut window = open((200.0, 100.0), Sends::default());
                window.run_steps(3);
                let mut step = |events: Vec<Event>| {
                    // Where nothing happens in one of these, the field is away for that frame, or another page opens.
                    window.app().is_away = *what == "away" && events.is_empty();
                    window.app().visits += u64::from(*what == "another page" && events.is_empty());
                    window.input_mut().events.extend(events);
                    window.step();
                };
                step(vec![Event::Text("half ".into())]);
                step(composed("ni"));
                let mut after = after.clone();
                after.push(key(egui::Key::Enter, held));
                if in_one_frame {
                    step(after.concat());
                } else {
                    after.into_iter().for_each(&mut step);
                }
                step(key(egui::Key::Enter, held));
                window.app().is_away = false;
                window.step();
                let case = format!("{what}, {held:?}, in one frame: {in_one_frame}");
                assert_eq!(window.app().sent, sends, "{case}");
                let on = if *what == "left for another" { 1 } else { 0 };
                assert_eq!(window.program().focus(), Some(&on), "{case}");
            }
        }
    }
}

/// What a window hears of the keyboard besides the key itself: whatever came before, in whatever order a desktop sends it, an
/// arrow that is pressed with Alt alone goes back.
#[test]
fn nothing_that_came_before_keeps_alt_and_an_arrow_from_going_back() {
    use winit::event::WindowEvent;
    use winit::keyboard::ModifiersState;
    // Each as egui-winit hands it on.
    type Heard = fn(&egui::Context, &mut Vec<egui::Event>);
    fn held(ctx: &egui::Context, events: &mut Vec<egui::Event>, state: ModifiersState) {
        native_egui::note_meta(ctx, &WindowEvent::ModifiersChanged(state.into()));
        let ctrl = state.control_key();
        events.push(egui::Event::ModifiersChanged(Held {
            alt: state.alt_key(),
            ctrl,
            shift: state.shift_key(),
            mac_cmd: false,
            command: ctrl,
        }));
    }
    fn arrow(events: &mut Vec<egui::Event>, pressed: bool, modifiers: Held) {
        events.push(egui::Event::Key {
            key: egui::Key::ArrowLeft,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers,
        });
    }
    fn composes(events: &mut Vec<egui::Event>, text: &str) {
        events.push(egui::Event::Ime(egui::ImeEvent::Preedit {
            text: text.to_owned(),
            active_range_chars: None,
        }));
    }
    let heard: [(&str, Heard); 9] = [
        ("gains", |_, to| to.push(egui::Event::WindowFocused(true))),
        ("loses", |ctx, to| {
            // As winit has it on Wayland.
            held(ctx, to, ModifiersState::empty());
            to.push(egui::Event::WindowFocused(false));
        }),
        ("loses alone", |_, to| {
            to.push(egui::Event::WindowFocused(false));
        }),
        ("Super", |ctx, to| held(ctx, to, ModifiersState::SUPER)),
        ("Super and Alt", |ctx, to| {
            held(ctx, to, ModifiersState::SUPER | ModifiersState::ALT);
        }),
        ("Super and an arrow", |ctx, to| {
            held(ctx, to, ModifiersState::SUPER);
            arrow(to, true, Held::NONE);
            arrow(to, false, Held::NONE);
        }),
        ("an arrow let go of", |_, to| arrow(to, false, Held::NONE)),
        ("composes", |_, to| composes(to, "a")),
        ("nothing", |_, _| ()),
    ];
    let mut histories: Vec<Vec<usize>> = vec![vec![]];
    for length in 0..3 {
        let longer = histories.iter().filter(|it| it.len() == length);
        let longer = longer.flat_map(|it| (0..heard.len()).map(|next| [&it[..], &[next]].concat()));
        histories.extend(longer.collect::<Vec<_>>());
    }
    for (history, is_one_frame) in histories.iter().flat_map(|it| [(it, true), (it, false)]) {
        let mut window = open((200.0, 100.0), Ways::default());
        window.ctx.set_os(egui::os::OperatingSystem::Nix);
        window.step();
        let mut events = Vec::new();
        for next in history {
            heard[*next].1(&window.ctx, &mut events);
            if !is_one_frame {
                window.input_mut().events.append(&mut events);
                window.step();
            }
        }
        held(&window.ctx, &mut events, ModifiersState::ALT);
        arrow(&mut events, true, Held::ALT);
        window.input_mut().events.append(&mut events);
        window.step();
        let names: Vec<_> = history.iter().map(|it| heard[*it].0).collect();
        let went = &window.app().0;
        assert_eq!(
            *went,
            [true],
            "after {names:?}, in one frame: {is_one_frame}"
        );
    }
}

/// egui counts a field's clicks by itself, and by the same time as the toolkit does: what is typed after a double click on a word
/// takes the word's place, and after two clicks further apart it is put into it.
#[test]
fn a_double_click_takes_a_word_for_as_long_as_the_toolkit_counts_one() {
    for (frames, takes) in [(1, true), (WITHIN, true), (PAST, false)] {
        let form = Form::default();
        let mut window: Contract<_> = Driver::open((400.0, 300.0), Watched::new(form));
        window.rest();
        window.text("word");
        window.rest();
        let at = Point::new(14.0, 78.0);
        window.click(at);
        for _ in 1..frames {
            window.frame();
        }
        window.click(at);
        window.text("x");
        window.rest();
        let draft = &window.app().app.draft;
        assert_eq!(draft == "x", takes, "{frames} frames: {draft:?}");
    }
}

/// Paths, each painted in its way, and what of the window shows them.
struct Paths(Vec<(Path, Paint)>, Option<Rect>);

impl App for Paths {
    type Id = u8;
    type Command = ();

    fn page(&self) -> Page<'_, u8, ()> {
        Page::default()
    }

    fn run(&mut self, (): (), _backend: &mut dyn Backend) {}

    fn show(&mut self, ui: &mut Ui<'_, u8>) {
        if let Some(clip) = self.1 {
            ui.backend.clip(clip);
        }
        for (path, paint) in &self.0 {
            ui.backend.path(path, *paint);
        }
    }
}

/// The meshes that a window this large, with this many pixels to a unit, draws some paths as.
fn drawn(size: (f32, f32), scale: f32, paths: Paths) -> Vec<std::sync::Arc<Mesh>> {
    // The harness keeps the window's pixels when its scale changes.
    let mut window = open((size.0 * scale, size.1 * scale), paths);
    window.set_pixels_per_point(scale);
    window.run_steps(2);
    assert_eq!(window.ctx.pixels_per_point(), scale);
    let shapes = window.output().shapes.iter();
    let meshes = shapes.filter_map(|it| match &it.shape {
        Shape::Mesh(mesh) => Some(mesh.clone()),
        _ => None,
    });
    meshes.collect()
}

/// How many square units' worth of ink a mesh lays down, each of its boxes counted. Each has to lie on whole pixels,
/// and on none that another is on.
fn ink(mesh: &Mesh, scale: f32) -> f32 {
    let mut taken = std::collections::HashSet::new();
    let mut total = 0.0;
    for corners in mesh.vertices.as_chunks::<4>().0 {
        let place = egui::Rect::from_points(&[corners[0].pos, corners[3].pos]) * scale;
        let near = |it: f32| (it - it.round()).abs() < 0.01;
        assert!(
            [place.min.x, place.min.y, place.max.x, place.max.y]
                .into_iter()
                .all(near),
            "{place:?} isn't on whole pixels at {scale}"
        );
        for x in place.min.x.round() as i32..place.max.x.round() as i32 {
            for y in place.min.y.round() as i32..place.max.y.round() as i32 {
                assert!(taken.insert((x, y)), "({x}, {y}) is inked twice at {scale}");
                total += f32::from(corners[0].color.a()) / 255.0;
            }
        }
    }
    total / (scale * scale)
}

const INK: Color = Color::new(0, 0, 0);

fn circle(at: Point, radius: f32, path: Path) -> Path {
    let k = radius * 0.552_284_8;
    let p = |x: f32, y: f32| Point::new(at.x + x, at.y + y);
    let r = radius;
    path.move_to(p(r, 0.0))
        .cubic_to(p(r, k), p(k, r), p(0.0, r))
        .cubic_to(p(-k, r), p(-r, k), p(-r, 0.0))
        .cubic_to(p(-r, -k), p(-k, -r), p(0.0, -r))
        .cubic_to(p(k, -r), p(r, -k), p(r, 0.0))
        .close()
}

/// Areas known by hand, at whole and fractional scales, off the pixels' grid: a grown edge, a shrunk hole, a seam or an
/// edge drawn twice each changes the sum.
#[test]
fn a_path_lays_down_as_much_ink_as_its_area_at_any_scale() {
    let p = |x: f32, y: f32| Point::new(10.3 + x, 10.7 + y);
    let square = Path::new()
        .move_to(p(0.0, 0.0))
        .line_to(p(10.0, 0.0))
        .line_to(p(10.0, 10.0))
        .line_to(p(0.0, 10.0));
    let ring = circle(p(8.0, 8.0), 6.5, circle(p(8.0, 8.0), 8.0, Path::new()));
    let corner = Path::new()
        .move_to(p(0.0, 0.0))
        .line_to(p(12.0, 0.0))
        .line_to(p(12.0, 12.0));
    let slant = Path::new().move_to(p(0.0, 0.0)).line_to(p(9.0, 9.0));
    let fill = |rule| Paint::fill(INK, rule);
    let line = |width| Paint::stroke(width, INK);
    let known = [
        ("a square", square.clone(), fill(FillRule::NonZero), 100.0),
        (
            "a ring",
            ring.clone(),
            fill(FillRule::EvenOdd),
            PI * (64.0 - 42.25),
        ),
        // Both circles go round the same way, so that this rule leaves no hole.
        ("a disc", ring, fill(FillRule::NonZero), PI * 64.0),
        // Two lines, each up to the middle of the corner, and the corner's square with a quarter of a disc for its
        // outer part.
        ("an open corner", corner, line(2.0), 48.0 - 1.0 + PI / 4.0),
        ("a line", slant, line(1.5), 9.0 * SQRT_2 * 1.5),
        // Its line, closed: the inner edge is a square, and the outer one has round corners.
        (
            "a closed line",
            square.close(),
            line(2.0),
            100.0 + 40.0 + PI - 64.0,
        ),
    ];
    for scale in [1.0, 1.25, 1.5, 2.0] {
        for (name, path, paint, area) in &known {
            let paths = Paths(vec![(path.clone(), *paint)], None);
            let meshes = drawn((60.0, 60.0), scale, paths);
            assert_eq!(meshes.len(), 1, "{name}");
            let found = ink(&meshes[0], scale);
            assert!(
                (found - area).abs() < area * 0.01,
                "{name} at {scale}: {found}, not {area}"
            );
        }
    }
}

/// Nothing out of the window or its clip is drawn, and a path of which nothing shows adds no mesh.
#[test]
fn a_path_larger_than_the_window_is_drawn_where_it_shows() {
    let huge = |at| circle(at, 90_000.0, Path::new());
    let fill = Paint::fill(INK, FillRule::NonZero);
    let shown = |clip| {
        let paths = Paths(vec![(huge(Point::new(0.0, 0.0)), fill)], clip);
        drawn((60.0, 40.0), 1.5, paths)
    };
    assert_eq!(ink(&shown(None)[0], 1.5), 60.0 * 40.0);
    let clip = Rect::new(20.0, 10.0, 30.0, 20.0);
    assert_eq!(ink(&shown(Some(clip))[0], 1.5), 100.0);
    let away = Paths(vec![(huge(Point::new(200_000.0, 0.0)), fill)], None);
    assert!(drawn((60.0, 40.0), 1.5, away).is_empty());
    // Its box shows, and none of it does: the window is in the hole of a ring.
    let ring = circle(Point::new(0.0, 0.0), 80_000.0, huge(Point::new(0.0, 0.0)));
    let around = Paths(vec![(ring, Paint::fill(INK, FillRule::EvenOdd))], None);
    assert!(drawn((60.0, 40.0), 1.5, around).is_empty());
}

/// Coordinates up to the largest there are: whole curves of them would be cut into more lines than memory holds.
#[test]
fn a_path_of_any_size_is_drawn_as_far_as_it_shows() {
    let p = Point::new;
    let far = f32::MAX;
    let fill = Paint::fill(INK, FillRule::NonZero);
    let line = |width| Paint::stroke(width, INK);
    let edge = |radius: f32| circle(p(20.0 - radius, 20.0), radius, Path::new());
    let level = Path::new().move_to(p(-far, 20.0)).cubic_to(
        p(-far / 3.0, 20.0),
        p(far / 3.0, 20.0),
        p(far, 20.0),
    );
    // Left open, with nothing but the line back through the window.
    let half = Path::new()
        .move_to(p(far, far / 2.0))
        .line_to(p(far, far))
        .line_to(p(-far, far))
        .line_to(p(-far, -far / 2.0));
    let bulge =
        Path::new()
            .move_to(p(-far, -far))
            .cubic_to(p(far, -far), p(far, far), p(-far, far));
    // The top of an arch, 3 units above the window; its feet are farther than what is kept as it is.
    let arch = Path::new().move_to(p(-5970.0, -6003.0)).cubic_to(
        p(-1970.0, 1997.0),
        p(2030.0, 1997.0),
        p(6030.0, -6003.0),
    );
    let known = [
        (
            "an arch beside the window",
            arch,
            line(20.0),
            7.0 * 60.0 - 3.0,
        ),
        ("a disc's edge", edge(1e6), fill, 20.0 * 40.0),
        ("a ring's edge", edge(1e6), line(4.0), 4.0 * 40.0),
        ("the longest line", level.clone(), line(2.0), 60.0 * 2.0),
        ("the longest line back", half, fill, 60.0 * 40.0 - 900.0),
        ("the largest curve", bulge.clone(), fill, 60.0 * 40.0),
        // It's drawn 65,536 pixels wide at most, and lies farther from the window than that.
        ("the widest line, afar", bulge, line(far), 0.0),
        ("the widest line", level, line(far), 60.0 * 40.0),
    ];
    for (name, path, paint, area) in known {
        let meshes = drawn((60.0, 40.0), 1.5, Paths(vec![(path, paint)], None));
        let found: f32 = meshes.iter().map(|it| ink(it, 1.5)).sum();
        assert!((found - area).abs() < 1.0, "{name}: {found}, not {area}");
    }
    for width in [f32::NAN, f32::INFINITY] {
        let across = Path::new().move_to(p(0.0, 20.0)).line_to(p(60.0, 20.0));
        let paths = Paths(vec![(across, line(width))], None);
        assert!(drawn((60.0, 40.0), 1.5, paths).is_empty(), "{width}");
    }
    let broken = Path::new()
        .move_to(p(0.0, 0.0))
        .line_to(p(f32::NAN, 0.0))
        .line_to(p(9.0, 9.0));
    assert!(drawn((60.0, 40.0), 1.5, Paths(vec![(broken, fill)], None)).is_empty());
}

/// What a frame's paths cost: stress tests (STANDARDS C10), run in release by `mise run stress`.
mod stress {
    use super::{
        Color, Color32, FillRule, INK, Mesh, Paint, Path, Paths, Point, Rect, Shape, Stroke,
        Window, circle, open,
    };
    use native_egui::testing::Shown as _;
    use native_surface::Segment;
    use std::time::{Duration, Instant};
    use vello_cpu::kurbo::{self, Affine, BezPath, PathEl};
    use vello_cpu::peniko::Fill;
    use vello_cpu::{Pixmap, RenderContext, RenderSettings, Resources};

    /// The most that [`share`] may be: once is 0.9 to 1.2, and drawing all of it twice 2.2 and 2.3. What is rasterized
    /// twice and drawn once is 1.9 for icons, and is seen there alone: a path as large as a window is then 1.4, as the
    /// memory it takes costs more than counting it does (2026-12-25, the development laptop, in release).
    /// On three of GitHub's machines once was 1.02 to 1.19, 15 runs in all.
    const MOST: f64 = 1.6;

    /// A window that shows some paths, settled.
    fn showing(size: (f32, f32), scale: f32, paths: &[(Path, Paint)]) -> Window<Paths> {
        let paths = Paths(paths.to_vec(), None);
        let mut window = open((size.0 * scale, size.1 * scale), paths);
        window.set_pixels_per_point(scale);
        window.run_steps(5);
        window
    }

    /// One frame, its shapes cut into triangles included.
    fn frame(window: &mut Window<Paths>, scale: f32) {
        window.run_steps(1);
        let shapes = window.output().shapes.clone();
        std::hint::black_box(window.ctx.tessellate(shapes, scale));
    }

    /// What the paths take done once and by the shortest way: each path is counted by the rasterizer, into memory that
    /// is new in each frame, and each run of pixels that it covers alike is a box of a mesh. It takes memory as a frame
    /// does, so what else the machine does slows both alike.
    fn once(ctx: &egui::Context, scale: f32, paths: &[(BezPath, Paint)]) {
        let settings = RenderSettings {
            num_threads: 0,
            ..RenderSettings::default()
        };
        let mut context = RenderContext::new_with(1, 1, settings);
        let (mut resources, mut pixels) = (Resources::new(), Pixmap::new(1, 1));
        let mut shapes = Vec::new();
        let mut draw = |path: &BezPath, line: Option<f32>| {
            let place = path.control_box().inflate(2.0, 2.0);
            let (width, height) = (place.width().ceil() as u16, place.height().ceil() as u16);
            context.reset_and_resize(width, height);
            context.set_transform(Affine::translate((-place.x0, -place.y0)));
            context.set_fill_rule(Fill::EvenOdd);
            if let Some(line) = line {
                context.set_stroke(kurbo::Stroke::new((line * scale).into()));
                context.stroke_path(path);
            } else {
                // As finely as what is drawn is cut into lines.
                let mut lines = BezPath::new();
                kurbo::flatten(path, 0.02, |it| lines.push(it));
                context.fill_path(&lines);
            }
            context.flush();
            if pixels.capacity() < usize::from(width) * usize::from(height) {
                pixels = Pixmap::new(width, height);
            }
            pixels.resize(width, height);
            context.render(&mut pixels, &mut resources);

            let mut boxes = Vec::new();
            for (y, row) in pixels.data().chunks_exact(width.into()).enumerate() {
                let mut x = 0.0;
                for run in row.chunk_by(|one, next| one.a == next.a) {
                    let size = egui::vec2(run.len() as f32, 1.0);
                    if run[0].a > 0 {
                        let at = egui::pos2(x, y as f32);
                        boxes.push((egui::Rect::from_min_size(at, size), run[0].a));
                    }
                    x += size.x;
                }
            }
            let mut mesh = Mesh::default();
            mesh.reserve_triangles(boxes.len() * 2);
            mesh.reserve_vertices(boxes.len() * 4);
            for (place, share) in boxes {
                mesh.add_colored_rect(place / scale, Color32::from_white_alpha(share));
            }
            shapes.push(egui::epaint::ClippedShape {
                clip_rect: egui::Rect::EVERYTHING,
                shape: Shape::mesh(mesh),
                transform_after_tessellation: Default::default(),
            });
        };
        for (path, paint) in paths {
            if paint.fill.is_some() {
                draw(path, None);
            }
            if let Some(line) = paint.stroke {
                draw(path, Some(line.width));
            }
        }
        // From shapes that are still held, as a frame's are: the meshes are copied, and not taken.
        std::hint::black_box(ctx.tessellate(shapes.clone(), scale));
        drop(shapes);
    }

    fn curves(path: &Path) -> BezPath {
        let p = |at: Point| (f64::from(at.x), f64::from(at.y));
        let elements = path.segments().iter().map(|segment| match *segment {
            Segment::Move(at) => PathEl::MoveTo(p(at).into()),
            Segment::Line(at) => PathEl::LineTo(p(at).into()),
            Segment::Cubic(one, two, to) => {
                PathEl::CurveTo(p(one).into(), p(two).into(), p(to).into())
            }
            Segment::Close => PathEl::ClosePath,
        });
        elements.collect()
    }

    /// How many times what the paths take done [`once`] they take in a frame, which is a frame that shows them without
    /// one that shows none. The three are timed by turns, and each is the least of 200, so that a machine that is slow
    /// for a while is slow for all three, and what else it does falls out.
    fn share(name: &str, size: (f32, f32), scale: f32, paths: &[(Path, Paint)]) -> f64 {
        let (mut full, mut bare) = (showing(size, scale, paths), showing(size, scale, &[]));
        let placed =
            |(path, paint): &(Path, Paint)| (Affine::scale(scale.into()) * curves(path), *paint);
        let paths: Vec<_> = paths.iter().map(placed).collect();
        let ctx = bare.ctx.clone();
        let mut least = [Duration::MAX; 3];
        for _ in 0..200 {
            let mut timed = |of: usize, run: &mut dyn FnMut()| {
                let from = Instant::now();
                run();
                least[of] = least[of].min(from.elapsed());
            };
            timed(0, &mut || frame(&mut full, scale));
            timed(1, &mut || once(&ctx, scale, &paths));
            timed(2, &mut || frame(&mut bare, scale));
        }
        let [full, once, bare] = least;
        let share = full.saturating_sub(bare).as_secs_f64() / once.as_secs_f64();
        eprintln!("{name} at {scale}: {full:?}, {bare:?} without, {once:?} done once: {share:.2}");
        share
    }

    /// A list of 40 rows with two icons of 16 units each, none at the same part of a pixel as the one above it.
    #[test]
    #[ignore = "a measure, in release"]
    fn a_list_s_icons_take_a_part_of_a_frame() {
        let icon = |index: usize| {
            let (column, row) = ((index % 2) as f32, (index / 2) as f32);
            let at = Point::new(12.3 + column * 200.0, 12.6 + row * 28.3);
            let ring = circle(at, 6.5, circle(at, 8.0, Path::new()));
            (circle(at, 2.0, ring), Paint::fill(INK, FillRule::EvenOdd))
        };
        let icons: Vec<_> = (0..80).map(icon).collect();
        for scale in [1.0, 2.0] {
            let share = share("80 icons", (240.0, 1160.0), scale, &icons);
            assert!(share < MOST, "{share}");
        }
    }

    #[test]
    #[ignore = "a measure, in release"]
    fn a_path_as_large_as_a_4k_window_takes_a_few_frames() {
        let window = Rect::new(0.0, 0.0, 3840.0, 2160.0);
        let ring = |far: f32, path| circle(window.center(), far, path);
        let rings = (1..=10).fold(Path::new(), |path, it| ring(it as f32 * 107.0, path));
        let paint = Paint {
            stroke: Some(Stroke {
                width: 3.0,
                color: Color::rgba(200, 0, 0, 128),
            }),
            ..Paint::fill(INK, FillRule::EvenOdd)
        };
        let share = share("a 4K path", (3840.0, 2160.0), 1.0, &[(rings, paint)]);
        assert!(share < MOST, "{share}");
    }

    /// A text that has one more word in each frame, and how long each laying out took.
    struct Growing {
        words: usize,
        paragraph: usize,
        took: Vec<Duration>,
    }

    impl native_frame::App for Growing {
        type Id = u8;
        type Command = ();

        fn page(&self) -> native_view::Page<'_, u8, ()> {
            native_view::Page::default()
        }

        fn run(&mut self, (): (), _backend: &mut dyn native_surface::Backend) {}

        fn show(&mut self, ui: &mut native_view::Ui<'_, u8>) {
            const WORDS: [&str; 7] = [
                "the",
                "carrier",
                "agreement,",
                "counts",
                "from",
                "a",
                "well-kept",
            ];
            self.words += 1;
            let mut text = String::new();
            // What came before the last paragraph is laid out, and kept by what shows it.
            let from = (self.words - 1) / self.paragraph * self.paragraph;
            for word in from..self.words {
                text.push_str(WORDS[word % WORDS.len()]);
                text.push(' ');
            }
            let mut job = native_surface::Job::new(text, native_surface::Style::new(16.0, INK));
            job.width = 700.0;
            let from = Instant::now();
            std::hint::black_box(ui.backend.lay(job));
            self.took.push(from.elapsed());
        }
    }

    /// Laying out an answer of 2,000 words that grows by one in each frame, against the 4 ms that a whole frame may
    /// take. In paragraphs of 80 words, 0.07 ms in the median and 0.35 at worst; in a single one, 1.8 and 4.0. With
    /// lines as egui breaks them it was 0.05 and 0.19, and 1.7 and 3.6 (2026-12-22, the development laptop, in
    /// release).
    #[test]
    #[ignore = "a measure, in release"]
    fn an_answer_that_grows_by_a_word_a_frame_is_laid_out_within_a_frame() {
        for paragraph in [80, 2000] {
            let growing = Growing {
                words: 0,
                paragraph,
                took: Vec::new(),
            };
            let mut window = open((800.0, 600.0), growing);
            window.run_steps(2000);
            let all = &window.app().took;
            let mut took = all[all.len() - 1000..].to_vec();
            took.sort_unstable();
            let (median, worst) = (took[500], took[999]);
            println!(
                "paragraphs of {paragraph} words, the last 1,000 frames: median {median:?}, worst {worst:?}"
            );
            let limit = native_contract::time_limit(Duration::from_millis(4));
            assert!(median < limit, "{median:?}");
        }
    }
}

/// A control with a hint, and a box over all of the window that the program shows after it.
struct Hinted;

impl App for Hinted {
    type Id = u8;
    type Command = ();

    fn page(&self) -> Page<'_, u8, ()> {
        let mut page = Page::default();
        page.add(0, Control::button("Settings", ()));
        page
    }

    fn run(&mut self, (): (), _backend: &mut dyn Backend) {}

    fn show(&mut self, ui: &mut Ui<'_, u8>) {
        let place = Rect::new(20.0, 20.0, 80.0, 50.0);
        ui.place(&0, place);
        let words = ui.words("Settings", WORDS);
        let hint = Hint {
            words,
            ground: DARK,
            pad: (4.0, 2.0),
            gap: 4.0,
            waits: true,
        };
        ui.hint(&0, place, hint);
        ui.backend.fill(ui.window(), 0.0, HALF);
    }
}

const WORDS: Style = Style {
    size: 15.0,
    line: 22.0,
    color: Color::new(255, 255, 255),
    family: Family::Generic(Generic::SansSerif),
    weight: Weight::NORMAL,
    italic: false,
    underline: false,
    strikethrough: false,
};

/// A program is shown its hints by the toolkit itself, with none of the contract's eyes on it, over all it paints.
#[test]
fn a_hint_shows_over_all_that_a_program_paints_with_nothing_said_at_the_end_of_its_frame() {
    let mut window = open((200.0, 100.0), Hinted);
    window.run_steps(2);
    let is_shown = |window: &Window<Hinted>| {
        let last = window.output().shapes.last();
        last.is_some_and(
            |it| matches!(&it.shape, Shape::Text(it) if it.galley.text() == "Settings"),
        )
    };
    window.hover_at(egui::pos2(50.0, 35.0));
    window.run_steps(2);
    assert!(!is_shown(&window), "at once");
    window.run_steps(60);
    assert!(is_shown(&window));
}

/// A picture, and how wide it is shown, if at all.
struct Album(Picture, Rc<Cell<Option<f32>>>);

impl App for Album {
    type Id = u8;
    type Command = ();

    fn page(&self) -> Page<'_, u8, ()> {
        Page::default()
    }

    fn run(&mut self, (): (), _backend: &mut dyn Backend) {}

    fn show(&mut self, ui: &mut Ui<'_, u8>) {
        if let Some(wide) = self.1.get() {
            let place = Rect::new(0.0, 0.0, wide, wide);
            ui.backend.picture(place, &self.0);
        }
    }
}

/// A picture goes to the graphics card once, at the size that fills its place, and comes off it once it isn't shown.
#[test]
fn a_picture_is_on_the_card_once_and_as_long_as_it_shows() {
    let level = |side: u32| Level {
        size: (side, side),
        pixels: vec![255; (side * side * 4) as usize].into(),
    };
    let picture = Picture::new((64, 64), [level(64), level(32), level(16)]);
    let wide = Rc::new(Cell::new(Some(60.0)));
    let mut window = open((100.0, 100.0), Album(picture.unwrap(), wide.clone()));
    let cards = |window: &Window<Album>| {
        let textures = window.ctx.tex_manager();
        let textures = textures.read();
        let own = textures.allocated().filter(|(_, it)| it.name == "picture");
        let mut all: Vec<_> = own.map(|(id, it)| (*id, it.resolution[0])).collect();
        all.sort_unstable_by_key(|(_, side)| *side);
        all
    };
    window.run_steps(3);
    let first = cards(&window);
    assert_eq!(first.len(), 1);
    assert_eq!(first[0].1, 64);
    window.run_steps(3);
    assert_eq!(cards(&window), first, "not sent again");
    wide.set(Some(20.0));
    window.run_steps(3);
    let small: Vec<_> = cards(&window).iter().map(|(_, side)| *side).collect();
    assert_eq!(small, [32]);
    wide.set(None);
    window.run_steps(3);
    assert_eq!(cards(&window), []);
}

/// A page with one field.
struct Search;

impl App for Search {
    type Id = u8;
    type Command = ();

    fn page(&self) -> Page<'_, u8, ()> {
        let mut page = Page::default();
        page.add(0, Control::new("Search", Kind::Field { submit: () }));
        page
    }

    fn run(&mut self, (): (), _backend: &mut dyn Backend) {}

    fn show(&mut self, ui: &mut Ui<'_, u8>) {
        let field = Field {
            text: &mut String::new(),
            rect: ui.window(),
            style: WORDS,
            marks: (WORDS.color, WORDS.color),
            lines: false,
            is_short: false,
        };
        ui.edit(&0, field);
    }
}

/// egui makes the whole window larger by these keys by itself, where it is given them, as it is in a field.
#[test]
fn no_key_changes_how_large_the_window_shows_but_by_the_program() {
    let mut window = open((200.0, 100.0), Search);
    window.run_steps(3);
    assert_eq!(window.program().focus(), Some(&0));
    for key in [
        egui::Key::Plus,
        egui::Key::Equals,
        egui::Key::Minus,
        egui::Key::Num0,
    ] {
        window.key_press_modifiers(Held::COMMAND, key);
        window.run_steps(2);
        assert_eq!(window.ctx.zoom_factor(), 1.0, "{key:?}");
    }
}

/// Where the card doesn't paint a video by itself, as in this window that has none, each picture takes the place of the one
/// before it on it, and the last comes off it once none is shown.
#[test]
fn a_videos_pictures_share_one_texture_for_as_long_as_one_shows() {
    let film = |light: u8, size: (u32, u32)| {
        let half = size.0.div_ceil(2) * size.1.div_ceil(2);
        let colors = vec![128; 2 * half as usize];
        let film = Film {
            size,
            turn: Turn::default(),
            colors: Colors {
                red: 0.2126,
                blue: 0.0722,
                is_full: true,
            },
            pixels: Arc::new([vec![light; (size.0 * size.1) as usize], colors].concat()),
        };
        Picture::of_film(film).unwrap()
    };
    let wide = Rc::new(Cell::new(Some(60.0)));
    let mut window = open((100.0, 100.0), Album(film(1, (4, 2)), wide.clone()));
    let cards = |window: &Window<Album>| {
        let textures = window.ctx.tex_manager();
        let textures = textures.read();
        let own = textures.allocated().filter(|(_, it)| it.name == "film");
        own.map(|(id, it)| (*id, it.resolution)).collect::<Vec<_>>()
    };
    window.run_steps(2);
    let first = cards(&window);
    assert_eq!((first.len(), first[0].1), (1, [4, 2]));
    for (light, size) in [(2, (4, 2)), (3, (4, 2)), (4, (6, 6))] {
        window.state_mut().as_mut().unwrap().app.0 = film(light, size);
        window.run_steps(1);
        let own = cards(&window);
        let size = [size.0 as usize, size.1 as usize];
        assert_eq!(own, [(first[0].0, size)]);
    }
    // One that is larger than its place is sent no larger, and anew once its place grows.
    window.state_mut().as_mut().unwrap().app.0 = film(5, (200, 100));
    for (side, sent) in [(60.0, [60, 60]), (80.0, [80, 80])] {
        wide.set(Some(side));
        window.run_steps(2);
        assert_eq!(cards(&window), [(first[0].0, sent)]);
    }
    wide.set(None);
    window.run_steps(3);
    assert_eq!(cards(&window), []);
}
