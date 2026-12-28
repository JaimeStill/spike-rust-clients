//! The one interface that a backend has to fill, and the field that it lets a person edit.

use crate::adapter::Update;
use crate::{
    Color, Dialog, Drag, Event, Job, Laid, Paint, Path, Picture, Point, Rect, Style, WebAddress,
};
use native_interface::aria::{Node, NodeId};
use std::rc::Rc;
use std::time::Duration;

/// Lays text out, paints, edits text, and reaches the system. It is there for one frame.
pub trait Backend {
    /// Lays a text out. A component asks for the same one in every frame, so asking again has to cost next to
    /// nothing, which the contract checks.
    fn lay(&mut self, job: Job) -> Rc<Laid>;
    /// Changes whenever a text laid out earlier can't be painted any more, or would come out otherwise.
    fn fonts(&self) -> u64;

    /// How many of the display's own pixels a length of 1 takes, for what is drawn elsewhere to be drawn as sharp as they
    /// show it. It changes as the window goes to another display.
    fn scale(&self) -> f32;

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
    /// every frame, so painting it again has to cost next to nothing. Of a video each comes once, and
    /// what it took is used for the next.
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
    /// Asks the person in the system's own [dialog](Dialog) which files to take, or where to save one. The answer comes as an
    /// [`Event::Files`] that says that they were [picked](crate::Files::Picked), or the [place](crate::Files::Placed), or why
    /// there is none. Frames go on meanwhile. With no dialog, the ask is taken back, and the dialog closes where the system can close it. A second ask
    /// while one is open does nothing, and so does taking back none.
    fn pick(&mut self, dialog: Option<Dialog>);
    /// Whether such an ask waits: until the frame that hears its answer, so that a program needs no note of its own.
    fn is_picking(&self) -> bool;
    /// Whether that ask is for a place to save a file, and not for files to take.
    fn is_placing(&self) -> bool;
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
    /// nothing by it, the field is handed a line break as text.
    pub lines: bool,
    /// Whether it holds a short value, such as a number, which a person writes anew rather than mends. It stands in the middle,
    /// where it takes one line that has room, and all of it is selected by the click that brings the focus, as by Tab.
    pub is_short: bool,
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
    /// Whether the last frame didn't show it, or showed one of its name on another page. It starts with the caret at its end then, and keeps nothing of what
    /// was shown under its name before.
    pub is_new: bool,
    /// Whether all of its text is to be selected before what was typed, and after what the pointer did.
    pub is_whole: bool,
    /// Whether its text can't be changed now, as an input's that is `readonly` on the web. It is still selected and copied,
    /// and a cut copies. What would change it leaves the text, the caret and the selection as they are, and is told as
    /// [a change](Edited::is_changed) all the same.
    pub is_held: bool,
    /// What a tool is told of the field, as its control says it. The backend adds the text in it
    /// alone, over a node that [`adapter::describe`](crate::adapter::describe) began.
    pub node: &'a Node,
}
