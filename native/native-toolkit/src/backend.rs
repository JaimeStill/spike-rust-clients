//! What lies beneath the toolkit: the one interface that a backend has to fill.

use crate::adapter::Update;
use crate::{Color, Drag, Files, Job, Laid, Paint, Path, Picture, Point, Rect, Style, WebAddress};
use native_controls::Press;
use native_controls::aria::{Action, Node, NodeId};
use std::any::Any;
use std::fmt;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

/// Lays text out, paints, edits text, and reaches the system. It is there for one frame.
pub trait Backend {
    /// Lays a text out. A component asks for the same one in every frame, so asking again has to cost next to
    /// nothing, which the contract checks.
    fn lay(&mut self, job: Job) -> Rc<Laid>;
    /// Changes whenever a text laid out earlier can't be painted any more, or would come out otherwise.
    fn fonts(&self) -> u64;

    /// Keeps all that is painted from here on inside a box.
    fn clip(&mut self, rect: Rect);
    /// Fills a box, with its corners rounded.
    fn fill(&mut self, rect: Rect, round: f32, color: Color);
    /// Draws a box's edge, inside it.
    fn edge(&mut self, rect: Rect, round: f32, width: f32, color: Color);
    /// Fills a vector path by its rule, then strokes it, over the fill. Each of the two colors a physical pixel once,
    /// by its color's opacity times how much of that pixel it covers, as a browser draws SVG: a line keeps its width and
    /// a hole its size, and where an outline crosses or joins itself, translucent ink is no darker. An open outline is
    /// filled as if closed, and stroked as it is.
    fn path(&mut self, path: &Path, paint: Paint);
    /// Paints a text with its top left corner at a place, all in one color where one is given.
    fn text(&mut self, at: Point, laid: &Laid, color: Option<Color>);

    /// Paints a picture over all of a box, stretched where the box has another shape. A component paints the same one in
    /// every frame, so painting it again has to cost next to nothing.
    fn picture(&mut self, rect: Rect, picture: &Picture);

    /// Shows a field and lets the person edit it, and returns what became of it. The backend tells `node` itself, with
    /// the text in it.
    fn edit(&mut self, node: NodeId, field: Field<'_>, doing: Doing<'_>) -> Edited;

    /// Changes the pointer's shape, for this frame.
    fn point(&mut self, shape: Shape);
    /// Puts a text on the clipboard.
    fn copy(&mut self, text: String);
    /// Opens a page of the web in the person's own browser: [`WebAddress::as_str`] and nothing else, since that is what
    /// they were shown. The system does it, and says nothing of how it went.
    fn visit(&mut self, page: &WebAddress);
    /// Asks the person to pick files, several at once, in the system's own dialog, which this title names. The answer
    /// comes as an [`Event::Files`] that says that they were [picked](Files::Picked), or why none were. Frames go on
    /// meanwhile. With no title, the ask is taken back, and the dialog closes where the system can close it. A second ask
    /// while one is open does nothing, and so does taking back none.
    fn pick(&mut self, title: Option<&str>);
    /// Whether such an ask waits: until the frame that hears its answer, so that a program needs no note of its own.
    fn is_picking(&self) -> bool;
    /// Asks for another frame after a time, or earlier.
    fn wake_after(&mut self, time: Duration);
    /// Asks for another frame.
    fn wake(&mut self) {
        self.wake_after(Duration::ZERO);
    }
    /// Closes the window.
    fn close(&mut self);
    /// Hands an accessibility tree update to the system: the nodes that have changed, and the one with the focus.
    fn update(&mut self, update: Update);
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
    /// The text.
    pub text: &'a mut String,
    /// Where it is.
    pub rect: Rect,
    /// How its letters look.
    pub style: Style,
    /// Behind selected letters, and the caret.
    pub marks: (Color, Color),
    /// Whether it takes several lines, and Shift with Enter starts one. Enter alone is the program's; where that sends
    /// nothing by it, the toolkit hands the field a line break as text.
    pub lines: bool,
    /// Whether its text stands in the middle, as a short number's does, where it takes one line that has room.
    pub is_centered: bool,
}

/// What became of a field in a frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct Edited {
    /// Whether its text has changed.
    pub is_changed: bool,
    /// Whether what was typed moved its caret. What the pointer moves is under the pointer already.
    pub has_caret_moved: bool,
}

/// What a person does to a field.
#[derive(Clone, Copy, Debug)]
pub struct Doing<'a> {
    /// What happened since the field got the focus, while it has it. The field takes these events, and none that
    /// it finds elsewhere, since what comes after them may not be for it.
    pub typed: Option<&'a [Event]>,
    /// What the pointer did to it, with the press that gave it the focus, for a backend whose field doesn't follow
    /// the pointer itself.
    pub drags: &'a [Drag],
    /// Whether something covers it, or the pointer is over it and on something that lies over it, so that a field that
    /// follows the pointer itself must not. It says nothing of the keyboard: a field that is [typed](Self::typed) in takes
    /// every key, wherever the pointer rests.
    pub is_under: bool,
    /// Whether the last frame didn't show it. It starts with the caret at its end then, and keeps nothing of what
    /// was shown under its name before.
    pub is_new: bool,
    /// Whether all of its text is to be selected before what was typed.
    pub is_whole: bool,
    /// Whether its text can't be changed now, as an input's that is `readonly` on the web. It is still selected and copied,
    /// and a cut copies. What would change it leaves the text, the caret and the selection as they are, and is told as
    /// [a change](Edited::is_changed) all the same.
    pub is_held: bool,
    /// What a tool is told of the field, as [its control](crate::Control::node) says it. The backend adds the text in it
    /// alone, over a node that [`adapter::describe`](crate::adapter::describe) began.
    pub node: &'a Node,
}

/// What happened since the last frame, and how things stand.
#[derive(Clone, Debug, Default)]
pub struct Input {
    /// What happened, in order.
    pub events: Vec<Event>,
    /// How far the wheel turned, or two fingers moved.
    pub wheel: Wheel,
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

/// How far what is under the pointer is asked to move since the last frame, as the system says it and not
/// smoothed. Down the page is less than 0.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wheel {
    /// In the lines that a wheel's notches stand for. A list glides over them.
    pub lines: f32,
    /// In logical units, where fingers move it. A list moves with them at once.
    pub points: f32,
}

/// One thing that happened.
#[derive(Clone, Debug)]
pub enum Event {
    /// A key went down, or goes on being held. One that types a letter is followed by its [`Event::Text`].
    Key(Press),
    /// Text was typed, or pasted.
    Text(String),
    /// Something for a field that only its backend understands.
    Own(Own),
    /// Tab, or with Shift.
    Tab {
        /// Whether it goes back.
        back: bool,
    },
    /// The system's own way to go back or forward among the places a person has been, as a browser has it: Alt with an
    /// arrow, a key or a mouse's button made for that, or a gesture.
    Travel {
        /// Whether it goes back.
        back: bool,
        /// Whether a key asked for it.
        by_key: bool,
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
    /// Whether the button is still down can't be known any more, such as since another window is in front. What
    /// it did ends without a click.
    Lost,
    /// Files come from outside, by a drop or as the answer to [`Backend::pick`].
    Files(Files),
    /// An accessibility tool acts on a node.
    Asked(Action, NodeId),
}

/// Something that a backend keeps for its own field, such as Backspace, or text that is being composed. It comes
/// back to it in [`Backend::edit`], in its place among what was typed.
#[derive(Clone)]
pub struct Own(Arc<dyn Any + Send + Sync>);

impl Own {
    /// Wraps it.
    pub fn new(what: impl Any + Send + Sync) -> Self {
        Self(Arc::new(what))
    }

    /// What it is, for the backend that made it.
    pub fn get<T: Any>(&self) -> Option<&T> {
        self.0.downcast_ref()
    }
}

impl fmt::Debug for Own {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Own")
    }
}
