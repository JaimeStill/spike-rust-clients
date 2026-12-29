//! A window without a screen, for tests.

use crate::fonts::{self, Families};
use crate::shaped::Text;
use crate::window::note_meta;
use crate::{Program, bridge, files, lines};
use eframe::egui::accesskit::{self, ActionRequest, TreeId};
use eframe::egui::os::OperatingSystem;
use eframe::egui::{
    self, Color32, Context, CursorIcon, Event, FullOutput, ImeEvent, Modifiers, MouseWheelSource,
    MouseWheelUnit, OutputCommand, Plugin, PointerButton, Pos2, Shape, TextureId, TouchDeviceId,
    TouchId, TouchPhase, Ui, Vec2, ViewportCommand, ViewportId,
    epaint::{TextShape, Vertex},
};
use egui_kittest::Harness;
use native_catalog::{Feed, Fonts};
use native_contract::{Area, Driver, Heard, Ink, Letters, Out, Touch, Watched};
use native_frame::{App, Memory};
use native_interface::Key;
use native_interface::aria::{Action, NodeId};
use native_surface::adapter::{Update, accesskit_action, accesskit_id};
use native_surface::{
    Ask, AskId, Color, Dialog, FileList, Files, Laid, NoFiles, Point, Rect, Wheel,
};
use native_view::Budget;
use std::sync::{Arc, LazyLock};
use std::time::Duration;
use winit::event::WindowEvent;
use winit::keyboard::ModifiersState;

/// The shipped faces alone, the same on every machine; a stack is drawn in the shipped face of its kind.
fn shipped() -> Feed {
    static SHIPPED: LazyLock<Feed> = LazyLock::new(|| Fonts::shipped().feed([]));
    SHIPPED.clone()
}

/// A program that tests show, and drive with egui's events.
pub type Window<A> = Harness<'static, Option<Program<A>>>;

/// Opens one. Its program is there once this returns.
pub fn open<A: App + 'static>(size: (f32, f32), app: A) -> Window<A> {
    let mut app = Some(app);
    let show = move |ui: &mut Ui, program: &mut Option<Program<A>>| {
        if let Some(app) = app.take() {
            let mut shown = Program::new(ui.ctx(), app, true, &shipped());
            shown.set_budget(native_contract::budget());
            *program = Some(shown);
            ui.ctx().add_plugin(Ears::default());
            // The fonts are there from the next frame on.
            ui.ctx().request_repaint();
        } else if let Some(program) = program {
            program.show(ui);
        }
    };
    let mut window = Harness::builder()
        .with_size(Vec2::from(size))
        .with_step_dt(native_contract::FRAME_TIME.as_secs_f32())
        .with_max_steps(5000)
        .allow_missing_glyphs()
        .build_ui_state(show, None);
    window.run_steps(3);
    window
}

/// Reaches the program in a [`Window`].
pub trait Shown<A: App> {
    /// The program, and where its focus is.
    ///
    /// # Panics
    ///
    /// If the window isn't one that [`open`] made.
    fn program(&self) -> &Program<A>;
    /// The program, to change.
    ///
    /// # Panics
    ///
    /// If the window isn't one that [`open`] made.
    fn app(&mut self) -> &mut A;
}

impl<A: App> Shown<A> for Window<A> {
    fn program(&self) -> &Program<A> {
        let program = self.state().as_ref();
        program.unwrap_or_else(|| panic!("the program starts in the first frame"))
    }

    fn app(&mut self) -> &mut A {
        let program = self.state_mut().as_mut();
        let program = program.unwrap_or_else(|| panic!("the program starts in the first frame"));
        &mut program.app
    }
}

/// A [`Window`] that the toolkit's contract is kept in, driven with the events that egui-winit sends.
/// It takes the keys of the system that it runs on, or with `MAC` those of a Mac.
pub struct Contract<A: App, const MAC: bool = { cfg!(target_os = "macos") }> {
    /// The window.
    pub window: Window<Watched<A>>,
    copied: Option<String>,
    visited: Option<String>,
    is_closed: bool,
    /// What the program asked of the system's dialog, as the window's loop takes it, and every ask that opened one.
    picks: Vec<Option<Dialog>>,
    asks: Vec<AskId>,
    /// The finger that is a pointer too.
    finger: Option<u64>,
}

/// Hears what egui hands on to accessibility tools.
#[derive(Default)]
struct Ears(Heard);

impl Plugin for Ears {
    fn debug_name(&self) -> &'static str {
        "ears"
    }

    fn output_hook(&mut self, _ctx: &Context, output: &mut FullOutput) {
        if let Some(update) = &output.platform_output.accesskit_update {
            let Some(tree) = &update.tree else {
                panic!("egui names the tree's root in every update");
            };
            let (nodes, focus) = (update.nodes.clone(), update.focus);
            self.0
                .hear(&Update::from_accesskit(nodes, focus, tree.root));
        }
    }
}

fn pos(at: Point) -> Pos2 {
    Pos2::new(at.x, at.y)
}

/// egui's name for a key.
///
/// # Panics
///
/// For one that it has no name for. Its text alone would take the modifiers and the repeat of the key before it.
fn known(key: Key) -> egui::Key {
    match key {
        Key::Enter => egui::Key::Enter,
        Key::Space => egui::Key::Space,
        Key::Escape => egui::Key::Escape,
        Key::Up => egui::Key::ArrowUp,
        Key::Down => egui::Key::ArrowDown,
        Key::Left => egui::Key::ArrowLeft,
        Key::Right => egui::Key::ArrowRight,
        Key::Home => egui::Key::Home,
        Key::End => egui::Key::End,
        Key::PageUp => egui::Key::PageUp,
        Key::PageDown => egui::Key::PageDown,
        // egui has no key for this one, and egui-winit then names the key at its place, here a US keyboard's.
        Key::Char('~') => egui::Key::Backtick,
        Key::Char(typed) => {
            egui::Key::from_name(&typed.to_uppercase().to_string()).unwrap_or_else(|| {
                panic!("egui has no key for {typed:?}: name here the one that egui-winit tells")
            })
        }
    }
}

/// What is held, as egui-winit says it.
fn modifiers<const MAC: bool>(held: native_interface::Modifiers) -> Modifiers {
    Modifiers {
        alt: held.alt,
        ctrl: held.control,
        shift: held.shift,
        mac_cmd: MAC && held.meta,
        command: if MAC { held.meta } else { held.control },
    }
}

impl<A: App, const MAC: bool> Contract<A, MAC> {
    /// Adds to what the next frame gets. egui's harness would show a frame for each event.
    fn event(&mut self, event: Event) {
        self.window.input_mut().events.push(event);
    }

    /// Meta goes down or up, as the window's own loop is told of it and then egui.
    pub fn hold_meta(&mut self, is_held: bool, modifiers: Modifiers) {
        let state = if is_held {
            ModifiersState::SUPER
        } else {
            ModifiersState::empty()
        };
        note_meta(
            &self.window.ctx,
            &WindowEvent::ModifiersChanged(state.into()),
        );
        self.event(Event::ModifiersChanged(modifiers));
    }
}

impl<A: App + 'static, const MAC: bool> Driver<A> for Contract<A, MAC> {
    const MAC: bool = MAC;

    fn open(size: (f32, f32), app: Watched<A>) -> Self {
        let window = open(size, app);
        let system = if MAC {
            OperatingSystem::Mac
        } else {
            OperatingSystem::Nix
        };
        window.ctx.set_os(system);
        bridge::with(&window.ctx, |bridge| bridge.door.has_picker = true);
        Self {
            window,
            copied: None,
            visited: None,
            is_closed: false,
            picks: Vec::new(),
            asks: Vec::new(),
            finger: None,
        }
    }

    fn frame(&mut self) {
        self.window.step();
        self.window.input_mut().time = None;
        match bridge::with(&self.window.ctx, |bridge| bridge.door.picking.due()) {
            Some(Ask::Open(dialog, ask)) => {
                self.asks.push(ask);
                self.picks.push(Some(dialog));
            }
            Some(Ask::Close) => self.picks.push(None),
            None => {}
        }
        let output = self.window.output();
        for command in &output.platform_output.commands {
            match command {
                OutputCommand::CopyText(text) => self.copied = Some(text.clone()),
                OutputCommand::OpenUrl(page) => self.visited = Some(page.url.clone()),
                _ => {}
            }
        }
        let root = output.viewport_output.get(&ViewportId::ROOT);
        self.is_closed |= root.is_some_and(|root| root.commands.contains(&ViewportCommand::Close));
    }

    fn idle(&mut self, time: Duration) {
        // Until the next frame, which forgets it: egui counts on from there by itself.
        let input = self.window.input();
        let next = input.time.unwrap_or_else(|| {
            self.window.ctx.input(|now| now.time) + native_contract::FRAME_TIME.as_secs_f64()
        });
        self.window.input_mut().time = Some(next + time.as_secs_f64());
    }

    fn resize(&mut self, size: (f32, f32)) {
        self.window.set_size(size.into());
    }

    fn key(&mut self, key: Key, held: native_interface::Modifiers, is_down: bool) {
        // As egui-winit says it.
        let is_command = if MAC { held.meta } else { held.control };
        let modifiers = modifiers::<MAC>(held);
        let meant = match key {
            Key::Char('c') if is_command => Some(Event::Copy),
            Key::Char('x') if is_command => Some(Event::Cut),
            _ => None,
        };
        if let Some(meant) = meant {
            // It says what the keys mean, and not which they were.
            if is_down {
                self.event(meant);
            }
            return;
        }
        let has_meta = held.meta && !MAC;
        if has_meta {
            self.hold_meta(true, modifiers);
        }
        self.event(Event::Key {
            key: known(key),
            physical_key: None,
            pressed: is_down,
            // It never says that a key repeats.
            repeat: false,
            modifiers,
        });
        let typed = match key {
            Key::Char(typed) => Some(typed),
            Key::Space => Some(' '),
            _ => None,
        };
        let is_typing = is_down && !held.control && !held.alt && !is_command;
        if let Some(typed) = typed.filter(|_| is_typing) {
            self.event(Event::Text(typed.to_string()));
        }
        if has_meta {
            self.hold_meta(false, Modifiers::NONE);
        }
    }

    fn tab(&mut self, back: bool) {
        let modifiers = if back {
            Modifiers::SHIFT
        } else {
            Modifiers::NONE
        };
        for pressed in [true, false] {
            self.event(Event::Key {
                key: egui::Key::Tab,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers,
            });
        }
    }

    fn travel(&mut self, back: bool, by_key: bool) {
        let (key, button, modifiers) = match (MAC, back) {
            (true, true) => (
                egui::Key::OpenBracket,
                PointerButton::Extra1,
                Modifiers::COMMAND,
            ),
            (true, false) => (
                egui::Key::CloseBracket,
                PointerButton::Extra2,
                Modifiers::COMMAND,
            ),
            (false, true) => (egui::Key::ArrowLeft, PointerButton::Extra1, Modifiers::ALT),
            (false, false) => (egui::Key::ArrowRight, PointerButton::Extra2, Modifiers::ALT),
        };
        for pressed in [true, false] {
            self.event(if by_key {
                Event::Key {
                    key,
                    physical_key: None,
                    pressed,
                    repeat: false,
                    modifiers,
                }
            } else {
                Event::PointerButton {
                    pos: Pos2::new(1.0, 1.0),
                    button,
                    pressed,
                    modifiers: Modifiers::NONE,
                }
            });
        }
    }

    fn text(&mut self, text: &str) {
        self.event(Event::Text(text.to_owned()));
    }

    fn compose(&mut self, text: &str) {
        for text in [text, ""] {
            self.event(Event::Ime(ImeEvent::Preedit {
                text: text.to_owned(),
                active_range_chars: None,
            }));
        }
        self.event(Event::Ime(ImeEvent::Commit(text.to_owned())));
        for is_down in [true, false] {
            self.key(Key::Enter, native_interface::Modifiers::NONE, is_down);
        }
    }

    fn point(&mut self, at: Point) {
        self.event(Event::PointerMoved(pos(at)));
    }

    fn button(&mut self, at: Point, shift: bool, is_down: bool) {
        self.event(Event::PointerButton {
            pos: pos(at),
            button: PointerButton::Primary,
            pressed: is_down,
            modifiers: if shift {
                Modifiers::SHIFT
            } else {
                Modifiers::NONE
            },
        });
    }

    fn lose(&mut self) {
        self.event(Event::WindowFocused(false));
    }

    fn touch(&mut self, finger: u64, touch: Touch) {
        let (phase, at) = match touch {
            Touch::Down(at) => (TouchPhase::Start, at),
            Touch::Moved(at) => (TouchPhase::Move, at),
            Touch::Up(at) => (TouchPhase::End, at),
        };
        self.event(Event::Touch {
            device_id: TouchDeviceId(0),
            id: TouchId(finger),
            phase,
            pos: pos(at),
            force: None,
        });
        // It sends what a pointer would do beside it, for one finger: the first, or once that is up whichever does something.
        if self.finger.is_some_and(|it| it != finger) {
            return;
        }
        match touch {
            Touch::Down(_) => {
                self.finger = Some(finger);
                self.point(at);
                self.button(at, false, true);
            }
            Touch::Moved(_) => self.point(at),
            Touch::Up(_) => {
                self.finger = None;
                self.button(at, false, false);
                self.event(Event::PointerGone);
            }
        }
    }

    fn wheel_with(&mut self, by: Wheel, held: native_interface::Modifiers) {
        let modifiers = modifiers::<MAC>(held);
        for (unit, by) in [
            (MouseWheelUnit::Line, by.lines),
            (MouseWheelUnit::Point, by.points),
        ] {
            self.event(Event::MouseWheel {
                unit,
                delta: Vec2::new(0.0, by),
                phase: TouchPhase::Move,
                source: MouseWheelSource::Wheel,
                modifiers,
            });
        }
    }

    fn ask(&mut self, action: Action, node: NodeId) {
        self.event(Event::AccessKitActionRequest(ActionRequest {
            action: accesskit_action(action),
            target_tree: TreeId::ROOT,
            target_node: accesskit_id(node),
            data: None,
        }));
    }

    fn ask_value(&mut self, node: NodeId, value: f64) {
        self.event(Event::AccessKitActionRequest(ActionRequest {
            action: accesskit::Action::SetValue,
            target_tree: TreeId::ROOT,
            target_node: accesskit_id(node),
            data: Some(accesskit::ActionData::NumericValue(value)),
        }));
    }

    fn erase(&mut self, back: bool, word: bool) {
        for pressed in [true, false] {
            self.event(Event::Key {
                key: if back {
                    egui::Key::Backspace
                } else {
                    egui::Key::Delete
                },
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: match (word, MAC) {
                    (true, true) => Modifiers::ALT,
                    (true, false) => Modifiers::CTRL | Modifiers::COMMAND,
                    (false, _) => Modifiers::NONE,
                },
            });
        }
    }

    fn app(&self) -> &Watched<A> {
        &self.window.program().app
    }

    fn memory(&self) -> &Memory<A::Id> {
        &self.window.program().memory
    }

    fn app_mut(&mut self) -> &mut Watched<A> {
        self.window.app()
    }

    fn told<T>(&self, read: impl FnOnce(&Heard) -> T) -> T {
        read(&self.window.ctx.plugin::<Ears>().lock().0)
    }

    fn screen(&self) -> Vec<Out> {
        let mut screen = Vec::new();
        let families = fonts::families(&self.window.ctx);
        let window = self.window.ctx.content_rect();
        for shown in &self.window.output().shapes {
            // egui is handed what is out of view too, and leaves that out as it draws: none of it is on the screen.
            let seen = shown.clip_rect.intersect(window);
            if !seen.intersects(place_of(&shown.shape)) {
                continue;
            }
            let clip = rect(shown.clip_rect);
            let mut add = |what| screen.push(Out { clip, what });
            read(&shown.shape, &families, &mut add);
        }
        screen
    }

    fn set_budget(&mut self, budget: Budget) {
        let program = self.window.state_mut().as_mut();
        program
            .unwrap_or_else(|| panic!("the program starts in the first frame"))
            .set_budget(budget);
    }

    fn is_kept(one: &Laid, other: &Laid) -> bool {
        // What it hands on is made anew each time, around the galley that egui keeps.
        let galley = |laid: &Laid| {
            let text = laid.shaped().downcast_ref::<Text>();
            text.map(|text| Arc::as_ptr(&text.galley))
        };
        galley(one).is_some() && galley(one) == galley(other)
    }

    fn wakes(&self) -> Option<Duration> {
        let output = self.window.output();
        let root = output.viewport_output.get(&ViewportId::ROOT);
        let delay = root.map(|root| root.repaint_delay);
        delay.filter(|delay| *delay < Duration::MAX)
    }

    fn shape(&self) -> Option<native_surface::Shape> {
        match self.window.output().platform_output.cursor_icon {
            CursorIcon::PointingHand => Some(native_surface::Shape::Hand),
            CursorIcon::Text => Some(native_surface::Shape::Text),
            _ => None,
        }
    }

    fn copied(&mut self) -> Option<String> {
        self.copied.take()
    }

    fn files(&mut self, files: Files) {
        files::tell(&self.window.ctx, |door| door.take(files));
    }

    fn answer(&mut self, ask: usize, files: Result<FileList, NoFiles>) {
        let ask = self.asks[ask];
        files::tell(&self.window.ctx, |door| door.picking.answer(ask, files));
    }

    fn picks(&mut self) -> Vec<Option<Dialog>> {
        std::mem::take(&mut self.picks)
    }

    fn visited(&mut self) -> Option<String> {
        self.visited.take()
    }

    fn is_closed(&self) -> bool {
        self.is_closed
    }
}

fn rect(it: egui::Rect) -> Rect {
    Rect::new(it.min.x, it.min.y, it.max.x, it.max.y)
}

fn ink(color: Color32) -> Color {
    let [red, green, blue, alpha] = color.to_srgba_unmultiplied();
    Color::rgba(red, green, blue, alpha)
}

/// Whether a box of a mesh, as a path's are, is all in one color.
fn is_one_color(corners: &[Vertex]) -> bool {
    corners
        .windows(2)
        .all(|pair| pair[0].color == pair[1].color)
}

/// Says what one of egui's shapes is.
fn read(shape: &Shape, families: &Families, add: &mut impl FnMut(Ink)) {
    match shape {
        Shape::Vec(all) => all.iter().for_each(|shape| read(shape, families, add)),
        // The shade at the end of what a field scrolls: egui's own, and no path, whose triangles have one color each.
        Shape::Mesh(mesh) if !mesh.vertices.chunks(4).all(is_one_color) => {}
        // A video's picture, by the card.
        Shape::Callback(it) => add(Ink::Picture(rect(it.rect))),
        // Letters and paths are drawn from the texture that egui keeps for them.
        Shape::Mesh(mesh) if mesh.texture_id != TextureId::default() => {
            add(Ink::Picture(rect(mesh.calc_bounds())));
        }
        // A path, filled or stroked: its triangles.
        Shape::Mesh(mesh) => {
            let at = |index: u32| {
                let vertex = mesh.vertices.get(index as usize);
                let (place, color) = vertex.map_or_else(Default::default, |it| (it.pos, it.color));
                (Point::new(place.x, place.y), ink(color))
            };
            let (triangles, _) = mesh.indices.as_chunks::<3>();
            let triangles = triangles.iter().map(|corners| {
                let [(a, color), (b, _), (c, _)] = corners.map(at);
                ([a, b, c], color)
            });
            add(Ink::Path(Area {
                triangles: triangles.collect(),
            }));
        }
        Shape::Rect(it) => {
            if it.fill != Color32::TRANSPARENT {
                add(Ink::Fill(rect(it.rect), ink(it.fill)));
            }
            if it.stroke.width > 0.0 {
                add(Ink::Edge(
                    rect(it.rect),
                    it.stroke.width,
                    ink(it.stroke.color),
                ));
            }
        }
        // The caret.
        Shape::LineSegment { points, stroke } => {
            let line = egui::Rect::from_points(points);
            let line = line.expand2(Vec2::new(stroke.width / 2.0, 0.0));
            add(Ink::Fill(rect(line), ink(stroke.color)));
        }
        Shape::Text(it) => letters(it, families, add),
        Shape::Noop => {}
        // Let be, it would hide what the contract asks about.
        other => panic!("the contract can't tell what this is: {other:?}"),
    }
}

/// Where a shape stands. A text has all of its lines, as a page that places it goes by, and not its ink alone.
fn place_of(shape: &Shape) -> egui::Rect {
    let ink = shape.visual_bounding_rect();
    match shape {
        Shape::Text(it) => ink.union(it.galley.rect.translate(it.pos.to_vec2())),
        _ => ink,
    }
}

/// Reads a text's letters: where and in which color from the mesh that is drawn, and their font from what egui
/// laid out.
fn letters(it: &TextShape, families: &Families, add: &mut impl FnMut(Ink)) {
    let sections = &it.galley.job.sections;
    let mut section = 0;
    let mut all: Vec<Letters> = Vec::new();
    for (from, text, placed) in lines::rows(&it.galley) {
        let vertices = &placed.row.visuals.mesh.vertices;
        for (at, letter, glyph) in lines::letters(text, placed) {
            while sections
                .get(section)
                .is_some_and(|own| own.byte_range.end.0 <= from + at)
            {
                section += 1;
            }
            let Some(format) = sections.get(section).map(|own| &own.format) else {
                continue;
            };
            // Its corners: two at the top, and two at the bottom. What has no ink has none.
            let first = glyph.first_vertex as usize;
            let corners = vertices.get(first..first + 4);
            let Some([top, _, bottom, _]) = corners.filter(|_| !glyph.uv_rect.is_nothing()) else {
                continue;
            };
            let corner = Pos2::new(bottom.pos.x, top.pos.y) - glyph.uv_rect.offset;
            let start = it.pos + placed.pos.to_vec2() + corner.to_vec2();
            let color = it.override_text_color.unwrap_or(top.color);
            let face = families.face(&format.font_id.family);
            let (family, weight) = face.cloned().unwrap_or_default();
            let axis = format
                .coords
                .as_ref()
                .iter()
                .find(|(tag, _)| *tag == "wght");
            let own = Letters {
                all: vec![(Some(letter), Point::new(start.x, start.y))],
                size: format.font_id.size,
                color: ink(color),
                family,
                weight: axis.map_or(weight, |(_, it)| *it as u16),
                italic: top.pos.x > bottom.pos.x + 0.1,
            };
            match all.last_mut() {
                Some(last) if is_alike(last, &own) => last.all.extend(own.all),
                _ => all.push(own),
            }
        }
    }
    for letters in all {
        add(Ink::Letters(letters));
    }
}

fn is_alike(one: &Letters, other: &Letters) -> bool {
    let looks = |it: &Letters| (it.color, it.family.clone(), it.weight, it.italic);
    looks(one) == looks(other) && one.size.to_bits() == other.size.to_bits()
}
