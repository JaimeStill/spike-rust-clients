//! How the open list of a select looks, and where it lies. Whether one is open, on which select, and what a person does in
//! it are not decided here.

use super::list::{LayRow, Laying, List, Listener, Look, Painter, Rows, Target, Wanted, show_rows};
use super::ui::Ui;
use native_interaction::{Due, LIST, Opened, Part};
use native_interface::SelectOption;
use native_surface::{Backend, Color, Laid, Point, Rect};
use std::hash::Hash;
use std::rc::Rc;

/// The least height of the list, in points, where neither side of the select has room for more.
const LEAST: f32 = 40.0;

/// How the open list of a select looks.
pub struct Popup<I> {
    /// Where the select stands, which the list lies over or under.
    pub field: Rect,
    /// How wide the list is.
    pub width: f32,
    /// How far it stands from the select, and from the window's edges.
    pub gap: f32,
    /// What its options depend on. How wide those are is in it.
    pub look: Look,
    /// What it stands on.
    pub ground: Color,
    /// How wide its edge is, and in which color.
    pub edge: (f32, Color),
    /// Lays out and paints the options.
    pub painter: Box<dyn Painter<I, Laid = Laid>>,
}

impl<I> Popup<I> {
    /// How wide an option's words may be in a list as wide as this, with an edge like this: what its look has to say. The
    /// room of a scroll bar is kept free, so that no line breaks otherwise as one comes or goes.
    pub fn option_width(width: f32, edge: f32) -> f32 {
        let inside = Rect::new(0.0, 0.0, width, LEAST).inset(edge, edge);
        List::<usize, ()>::divide(inside).0.width()
    }
}

/// The open list of a select as it was laid out, which holds from one frame to the next.
///
/// It owns how the list is scrolled and on which side of its select it lies. It keeps the options as they were laid out, to
/// tell when they are others.
pub(crate) struct OpenList {
    opening: u64,
    laid: Vec<SelectOption<()>>,
    list: List<usize, Option<Rc<Laid>>>,
    /// Whether the list lies over its select, which holds while that and the window stay as they are.
    side: Option<(Rect, Rect, bool)>,
    /// Whether the active option was in view.
    shows_active: bool,
}

impl OpenList {
    /// This one, where it is of the same opening, and else a new one.
    pub fn of(own: Option<Self>, opening: u64) -> Self {
        own.filter(|it| it.opening == opening)
            .unwrap_or_else(|| Self {
                opening,
                laid: Vec::new(),
                list: List::new(LIST, false),
                side: None,
                shows_active: false,
            })
    }
}

impl OpenList {
    /// Shows the list that is open, looking so, over all that was shown.
    pub fn show<I: Clone + PartialEq + Hash>(
        &mut self,
        opened: &Opened<'_, I>,
        popup: &Popup<I>,
        ui: &mut Ui<'_, I>,
    ) {
        let (id, options) = (opened.id, opened.options);
        let list = &mut self.list;
        if self.laid != options {
            let estimate = popup.look.scale * 30.0;
            list.sync(options.len(), |index| index, estimate, |_| (0.0, 0.0));
            self.laid = options.to_vec();
        }
        let painter = &*popup.painter;
        let (thin, edge) = popup.edge;
        let (field, gap) = (popup.field, popup.gap);
        let window = ui.window();
        let within = window.inset(gap, gap);
        let below = within.bottom - field.bottom - gap;
        let above = field.top - gap - within.top;
        // As much of it as either side has room for is measured, and no more is laid out than shows.
        // A select that is scrolled out of the window has it all.
        let most = below.max(above).max(LEAST).min(within.height());
        let most = most - 2.0 * thin;
        let whole = list.fit_rows(ui, most, &popup.look, &mut lay_by(painter)) + 2.0 * thin;
        let side = self.side.filter(|it| (it.0, it.1) == (field, window));
        // Which side it is on doesn't change as the options do, under a person's pointer.
        let is_above = side.map_or(whole > below && above > below, |it| it.2);
        self.side = Some((field, window, is_above));
        let room = if is_above { above } else { below };
        let high = whole.min(room.max(LEAST)).min(within.height());
        let top = if is_above {
            field.top - gap - high
        } else {
            field.bottom + gap
        };
        let held = |at: f32, from: f32, to: f32| at.min(to).max(from).round();
        let place = Point::new(
            held(field.left, within.left, within.right - popup.width),
            held(top, within.top, within.bottom - high),
        );
        let rect = Rect::sized(place, popup.width, high.ceil());
        ui.backend.fill(rect, 0.0, popup.ground);
        ui.backend.edge(rect, 0.0, thin, edge);
        ui.place_in_list(id, rect, Part::List);
        let inside = rect.inset(thin, thin);
        // What the person has scrolled away from stays away, however the options change.
        let is_brought = |due: &(usize, Due)| due.1 == Due::Asked || self.shows_active;
        let mut options = Options {
            list,
            id,
            painter,
            due: opened.active.zip(opened.due).filter(is_brought),
        };
        show_rows(&mut options, ui, inside, &popup.look);
        let shown = self.list.shown();
        self.shows_active = opened.active.is_some_and(|at| shown.contains(&at));
    }
}

/// Lays out an option by its place.
fn lay_by<I>(painter: &dyn Painter<I, Laid = Laid>) -> impl LayRow<usize, Option<Rc<Laid>>> {
    move |backend: &mut dyn Backend, index: &usize, laid: &mut Option<Rc<Laid>>| {
        let (own, height) = painter.lay(backend, *index);
        *laid = Some(own);
        height
    }
}

/// The options of an open list, as its rows. The select tells a tool of them.
struct Options<'a, I> {
    list: &'a mut List<usize, Option<Rc<Laid>>>,
    /// The select.
    id: &'a I,
    painter: &'a dyn Painter<I, Laid = Laid>,
    /// The active option, where it is to come into view, and why.
    due: Option<(usize, Due)>,
}

impl<I: Clone + PartialEq + Hash> Rows<I> for Options<'_, I> {
    type Key = usize;
    type Laid = Option<Rc<Laid>>;

    fn parts(
        &mut self,
    ) -> Laying<'_, usize, Option<Rc<Laid>>, impl LayRow<usize, Option<Rc<Laid>>>> {
        (self.list, lay_by(self.painter))
    }

    fn wanted(&mut self, _: &mut Ui<'_, I>) -> Option<Wanted<Target<Option<Rc<Laid>>>>> {
        self.due.map(|(row, due)| match due {
            Due::Asked => Wanted::Asked(Target::Row(row)),
            Due::Moved => Wanted::Moved(Target::Row(row)),
        })
    }

    /// Where nothing scrolls, the options have the bar's room too.
    fn area(&self, view: Rect, whole: Rect, has_bar: bool) -> Rect {
        if has_bar { view } else { whole }
    }

    fn paint(&mut self, ui: &mut Ui<'_, I>, area: Rect) {
        for index in self.list.shown() {
            let row = &self.list.rows()[index];
            let at = Point::new(area.left, self.list.top(index));
            let rect = Rect::sized(at, area.width(), row.height);
            ui.place_in_list(self.id, rect, Part::Option(index));
            if let Some(laid) = &row.laid {
                self.painter.paint(ui, index, rect, laid);
            }
        }
    }

    /// The select tells of them.
    fn describe(&mut self, _: Listener<'_, '_, I>) {}
}
