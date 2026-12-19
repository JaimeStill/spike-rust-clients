//! One window's interface.

use crate::focus::{Presses, Trail, tab_order};
use crate::layers::Layers;
use crate::widget::{ErasedAction, Ime, NewWidget, Widget, WidgetId, WidgetMut};
use accesskit::{ActionRequest, NodeId, TreeUpdate};
use cursor_icon::CursorIcon;
use imaging::record::Scene;
use kurbo::{Affine, Rect, Size};
use masonry_core::app::{
    RenderRoot, RenderRootOptions, RenderRootSignal, VisualLayerKind, WindowSizePolicy,
};
use masonry_core::core::keyboard::{Key, KeyState, KeyboardEvent, NamedKey};
use masonry_core::core::{FromDynWidget, PointerEvent, TextEvent, WidgetRef, WindowEvent};
use masonry_core::dpi::PhysicalSize;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

/// What the interface asks of the program around it.
#[derive(Debug)]
pub enum Request {
    /// Draw it soon.
    Draw,
    /// Let an input method compose, or stop it.
    Composing(bool),
    /// The caret is here, in logical units of the window.
    Caret(Rect),
    /// Put this text on the clipboard.
    Copy(String),
    /// Copy whatever is selected: the widget with the focus had nothing of its own to copy.
    CopySelection,
    /// Give the clipboard's text to [`Ui::paste`].
    Paste,
    /// Change the pointer's shape.
    Cursor(CursorIcon),
    /// A component reports what the person did with it.
    Action(WidgetId, ErasedAction),
}

/// The widgets of one window, and their state.
pub struct Ui {
    root: RenderRoot,
    requests: Rc<RefCell<Vec<Request>>>,
    title: String,
    trail: Trail,
    presses: Presses,
    /// Where the focus was when the modal opened, if one is open.
    modal: Option<Trail>,
    animated: Option<Instant>,
}

impl Ui {
    /// Lays out the content for a window of a size in pixels, at a number of pixels to a unit.
    pub fn new(
        title: &str,
        content: NewWidget<impl Widget + ?Sized>,
        (width, height): (u32, u32),
        scale: f64,
    ) -> Self {
        let requests = Rc::new(RefCell::new(Vec::new()));
        let sink = requests.clone();
        let root = RenderRoot::new(
            Layers::new(content.erased()).prepare(),
            move |signal| sink.borrow_mut().extend(request(signal)),
            RenderRootOptions {
                default_properties: Arc::default(),
                // The text layer brings its own fonts, and nothing here asks the tree for any.
                use_system_fonts: false,
                size_policy: WindowSizePolicy::User,
                size: PhysicalSize::new(width, height),
                scale_factor: scale,
                test_font: None,
            },
        );
        Self {
            root,
            requests,
            title: title.to_owned(),
            trail: Trail::default(),
            presses: Presses::default(),
            modal: None,
            animated: None,
        }
    }

    /// Takes what was asked since the last call.
    pub fn requests(&mut self) -> Vec<Request> {
        self.requests.take()
    }

    /// Takes the window's new size in pixels.
    pub fn resize(&mut self, width: u32, height: u32) {
        let size = PhysicalSize::new(width, height);
        self.root.handle_window_event(WindowEvent::Resize(size));
    }

    /// Takes the window's new number of pixels to a unit.
    pub fn rescale(&mut self, scale: f64) {
        self.root.handle_window_event(WindowEvent::Rescale(scale));
        let PhysicalSize { width, height } = self.root.size();
        self.resize(width, height);
    }

    /// Paints every widget again, after the colors changed.
    pub fn repaint(&mut self) {
        let scale = self.root.scale_factor();
        self.root.handle_window_event(WindowEvent::Rescale(scale));
    }

    /// Hands a key to the widget with the focus.
    pub fn key(&mut self, key: KeyboardEvent) {
        // The tree's own debugging keys have no place in a program.
        if matches!(key.key, Key::Named(NamedKey::F11 | NamedKey::F12)) {
            return;
        }
        if !self.presses.admits(&key, self.root.focused_widget()) {
            return;
        }
        if key.state == KeyState::Down && is_command(&key, "v") {
            self.requests.borrow_mut().push(Request::Paste);
            return;
        }
        self.root.handle_text_event(TextEvent::Keyboard(key));
        self.settle();
    }

    /// Gives the widget with the focus the clipboard's text.
    pub fn paste(&mut self, text: String) {
        self.root.handle_text_event(TextEvent::ClipboardPaste(text));
        self.settle();
    }

    /// Hands on what an input method does.
    pub fn compose(&mut self, event: Ime) {
        self.root.handle_text_event(TextEvent::Ime(event));
        self.settle();
    }

    /// Says whether the window has the keyboard.
    pub fn focus_window(&mut self, focused: bool) {
        self.root
            .handle_text_event(TextEvent::WindowFocusChange(focused));
        self.settle();
    }

    /// Hands a movement or a button of the pointer to the widget under it.
    pub fn pointer(&mut self, event: PointerEvent) {
        self.root.handle_pointer_event(event);
        self.settle();
    }

    /// Starts or stops describing the interface to accessibility tools.
    pub fn describe(&mut self, active: bool) {
        self.root.handle_window_event(if active {
            WindowEvent::EnableAccessTree
        } else {
            WindowEvent::DisableAccessTree
        });
    }

    /// Does what an accessibility tool asks, if it is of a widget: the nodes within one take nothing.
    pub fn access(&mut self, request: ActionRequest) {
        if has_node(&self.root.get_subwindow_root(0), request.target_node) {
            self.root.handle_access_event(request);
            self.settle();
        }
    }

    /// When [`Self::tick`] is next due.
    pub fn deadline(&self) -> Option<Instant> {
        self.root.next_timer_deadline()
    }

    /// Runs the timers that are due.
    pub fn tick(&mut self) {
        self.root.handle_timers();
        self.settle();
    }

    /// Draws the window, in pixels, and says what changed for accessibility tools.
    pub fn draw(&mut self) -> (Scene, Option<TreeUpdate>) {
        if self.root.needs_anim() {
            let now = Instant::now();
            let passed = self.animated.map(|last| now - last).unwrap_or_default();
            self.animated = Some(now);
            self.root
                .handle_window_event(WindowEvent::AnimFrame(passed));
        } else {
            self.animated = None;
        }
        let (layers, mut update) = self.root.redraw();
        let scale = Affine::scale(self.root.scale_factor());
        let mut scenes = layers
            .layers
            .into_iter()
            .filter_map(|layer| match layer.kind {
                VisualLayerKind::Scene(scene) => Some((scene, scale * layer.transform)),
                VisualLayerKind::External { .. } => None,
            });
        let scene = match scenes.next() {
            Some((scene, Affine::IDENTITY)) => scene,
            Some((scene, transform)) => {
                let mut scaled = Scene::new();
                scaled.append_transformed(&scene, transform);
                scaled
            }
            None => Scene::new(),
        };
        if let Some(update) = &mut update
            && let Some(window) = update.tree.as_ref().map(|tree| tree.root)
            && let Some((_, node)) = update.nodes.iter_mut().find(|(id, _)| *id == window)
        {
            node.set_label(self.title.clone());
        }
        (scene, update)
    }

    /// Changes a widget.
    ///
    /// # Panics
    ///
    /// When no widget has this id, or it is of another type.
    pub fn edit<W: Widget, R>(
        &mut self,
        id: WidgetId,
        change: impl FnOnce(WidgetMut<'_, W>) -> R,
    ) -> R {
        let result = self
            .root
            .edit_widget(id, |mut widget| change(widget.downcast()));
        self.settle();
        result
    }

    /// Looks at a widget, if there is one with this id and type.
    pub fn get<W: Widget + FromDynWidget>(&self, id: WidgetId) -> Option<WidgetRef<'_, W>> {
        self.root.get_widget(id)?.downcast()
    }

    /// The widget with the focus.
    pub fn focused(&self) -> Option<WidgetId> {
        self.root.focused_widget()
    }

    /// Gives a widget the focus.
    pub fn focus(&mut self, id: WidgetId) {
        self.root.focus_on(Some(id));
        self.settle();
    }

    /// Every widget Tab reaches, in order.
    pub fn tab_order(&self) -> Vec<WidgetId> {
        tab_order(&self.root)
    }

    /// Puts a widget over the content, in place of any other, and the focus on one within it. Until
    /// [`Self::close_modal`], neither the pointer nor the keyboard reaches the content.
    pub fn open_modal(&mut self, modal: NewWidget<impl Widget + ?Sized>, focus: WidgetId) {
        let before = self.trail.clone();
        self.modal.get_or_insert(before);
        self.set_modal(Some(modal.erased()));
        self.focus(focus);
    }

    /// Takes the modal off, and returns the focus to where it was, or near it if that has gone.
    pub fn close_modal(&mut self) {
        if let Some(before) = self.modal.take() {
            self.set_modal(None);
            self.root.focus_on(before.nearest(&self.root));
            self.trail.note(&self.root);
        }
    }

    /// Whether a modal is open.
    pub fn has_modal(&self) -> bool {
        self.modal.is_some()
    }

    fn set_modal(&mut self, modal: Option<NewWidget<dyn Widget>>) {
        self.root
            .edit_main_subwindow(|mut root| Layers::set_modal(&mut root.downcast(), modal));
    }

    /// Puts the focus somewhere if the widget that had it is gone. A modal never goes without: a
    /// press beside its controls would otherwise leave Escape with nobody to hear it.
    fn settle(&mut self) {
        let lost = self.root.focused_widget().is_none();
        if lost && (self.modal.is_some() || self.trail.is_cut(&self.root)) {
            let next = self
                .trail
                .nearest(&self.root)
                .or_else(|| self.tab_order().first().copied());
            self.root.focus_on(next);
        }
        self.trail.note(&self.root);
    }
}

fn request(signal: RenderRootSignal) -> Option<Request> {
    Some(match signal {
        RenderRootSignal::RequestRedraw | RenderRootSignal::RequestAnimFrame => Request::Draw,
        RenderRootSignal::StartIme => Request::Composing(true),
        RenderRootSignal::EndIme => Request::Composing(false),
        RenderRootSignal::ImeMoved(at, size) => {
            let size = Size::new(size.width, size.height);
            Request::Caret(Rect::from_origin_size((at.x, at.y), size))
        }
        RenderRootSignal::ClipboardStore(text) => Request::Copy(text),
        RenderRootSignal::SetCursor(cursor) => Request::Cursor(cursor),
        RenderRootSignal::Action(action, id) => Request::Action(id, action),
        RenderRootSignal::UnhandledTextEvent(TextEvent::Keyboard(key))
            if key.state == KeyState::Down && is_command(&key, "c") =>
        {
            Request::CopySelection
        }
        // The rest moves windows or opens more, which no component here does.
        _ => return None,
    })
}

fn has_node(widget: &WidgetRef<'_, dyn Widget>, node: NodeId) -> bool {
    widget.id() == node || widget.children().iter().any(|child| has_node(child, node))
}

/// Whether a key is a letter pressed as a command: with Command on a Mac, and Control elsewhere.
pub fn is_command(key: &KeyboardEvent, letter: &str) -> bool {
    let held = if cfg!(target_os = "macos") {
        key.modifiers.meta()
    } else {
        key.modifiers.ctrl()
    };
    held && matches!(&key.key, Key::Character(found) if found.eq_ignore_ascii_case(letter))
}
