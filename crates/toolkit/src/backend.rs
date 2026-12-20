//! What lies beneath the toolkit: the one interface that a backend has to fill.

use crate::{Color, Job, Laid, Point, Rect, Style};
use accesskit::{Action, Node, NodeId};
use native_router::Press;
use std::rc::Rc;

/// Lays text out, paints, edits text, and reaches the system. It is there for one frame.
pub trait Backend {
    /// Lays a text out. Asking for the text of the last frame again has to be quick, since a component does.
    fn lay(&mut self, job: Job) -> Rc<Laid>;
    /// Changes whenever a text laid out earlier can't be painted any more, or would come out otherwise.
    fn fonts(&self) -> u64;

    /// Says whether what follows is light on dark. Letters are blended by it, so all of a window is one or the
    /// other.
    fn darken(&mut self, is_dark: bool);
    /// Keeps all that is painted from here on inside a box.
    fn clip(&mut self, rect: Rect);
    /// Fills a box, with its corners rounded.
    fn fill(&mut self, rect: Rect, round: f32, color: Color);
    /// Draws a box's edge, inside it.
    fn edge(&mut self, rect: Rect, round: f32, width: f32, color: Color);
    /// Paints a text with its top left corner at a place, all in one color where one is given.
    fn text(&mut self, at: Point, laid: &Laid, color: Option<Color>);

    /// Shows a field and lets the person edit it. Returns whether the text has changed.
    fn edit(&mut self, field: Field<'_>) -> bool;

    /// Changes the pointer's shape, for this frame.
    fn point(&mut self, shape: Shape);
    /// Puts a text on the clipboard.
    fn copy(&mut self, text: String);
    /// Asks for another frame.
    fn wake(&mut self);
    /// Closes the window.
    fn close(&mut self);
    /// Hands on the nodes of the accessibility tree that have changed, and the one with the focus.
    fn tell(&mut self, nodes: Vec<(NodeId, Node)>, focus: NodeId);
}

/// The shape of the pointer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// Over something to press.
    Hand,
    /// Over text to select.
    Text,
}

/// A field of text to edit.
#[derive(Debug)]
pub struct Field<'a> {
    /// What names it in the accessibility tree. The backend tells its node.
    pub node: NodeId,
    /// Its name there.
    pub name: &'a str,
    /// The text.
    pub text: &'a mut String,
    /// Where it is.
    pub rect: Rect,
    /// How its letters look.
    pub style: Style,
    /// Behind selected letters, and the caret.
    pub marks: (Color, Color),
    /// Whether it has the focus.
    pub focused: bool,
    /// Whether it takes several lines, and Shift with Enter starts one. Enter alone is the program's.
    pub lines: bool,
}

/// What happened since the last frame, and how things stand.
#[derive(Clone, Debug, Default)]
pub struct Input {
    /// What happened, in order.
    pub events: Vec<Event>,
    /// How far the wheel, or two fingers, moved what is under the pointer. Down is less than 0.
    pub wheel: f32,
    /// Whether the pointer's main button is down.
    pub held: bool,
    /// The time, in seconds.
    pub time: f64,
    /// What a frame takes, in seconds.
    pub step: f32,
    /// How wide and high the window is.
    pub size: (f32, f32),
    /// How often an accessibility tool has asked for the whole tree, where one is listening.
    pub listener: Option<u64>,
}

/// One thing that happened.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// A key went down, or goes on being held. A letter that goes to a field is one too.
    Key(Press),
    /// Tab, or with Shift.
    Tab {
        /// Whether it goes back.
        back: bool,
    },
    /// The pointer moved.
    Moved(Point),
    /// The pointer's main button went down, or a finger.
    Down {
        /// Where.
        at: Point,
        /// Whether Shift is held.
        shift: bool,
        /// Whether it's a finger.
        touch: bool,
    },
    /// It went up.
    Up(Point),
    /// The pointer left the window.
    Left,
    /// An accessibility tool acts on a node.
    Asked(Action, NodeId),
}
