//! What scrolls as one row, such as an open thing beside its list, or a dialog's middle.

use crate::layout::{Measure, Part, Room};
use crate::pieces::{Each, Edges, Pieces};
use crate::{Contents, Theme, look, ring};
use native_interface::Kind;
use native_surface::{Job, Laid, Rect};
use native_view::{List, Page, Seen, Ui, width_inside};
use std::fmt::Debug;
use std::hash::Hash;
use std::rc::Rc;

/// What scrolls as one row. It holds how far that is scrolled, and what came to it last.
///
/// What has the focus comes into view as the focus goes there, and is kept in view, as
/// [`Around::focus`](native_view::Around::focus) has it. What a person sees stays where it is as something above it opens,
/// closes or goes, but at the very top: see [`Scrolled::pieces`].
pub struct Body<I> {
    list: List<(), ()>,
    /// What came to it last, which the list has brought into view, or keeps until it can.
    came: Vec<I>,
    pieces: Pieces<I>,
}

/// How high all that scrolls in a body is, and what of it, from its top, may come into view.
pub struct Scrolled<'a, I> {
    /// How high it is.
    pub height: f32,
    /// The place of what has the focus, where that is in it.
    pub focus: Option<Edges>,
    /// What has just come, said once: whatever of this is there is seen together, wherever the focus is. It waits while the
    /// person scrolls.
    pub came: Option<Vec<I>>,
    /// Where what comes to it is.
    pub find: &'a dyn Fn(&I) -> Option<Edges>,
    /// Says each piece of it, by its name and its edges. By these the first that shows stays where it is, or what the person
    /// has just pressed, as something above it changes.
    pub pieces: &'a Each<'a, I>,
    /// What the page has in the region and doesn't scroll in it, since it stands at an edge of the view: whoever shows the body
    /// shows it there.
    pub apart: &'a [I],
}

impl<'a, I> Scrolled<'a, I> {
    /// Of a body that nothing comes to.
    pub fn still(height: f32, focus: Option<Edges>, pieces: &'a Each<'a, I>) -> Self {
        Self {
            height,
            focus,
            came: None,
            find: &|_| None,
            pieces,
            apart: &[],
        }
    }
}

/// How large a part is that isn't text, in this much room.
pub type SizeOf<'a, I> = dyn Fn(&mut Ui<'_, I>, &I, Room) -> Option<(f32, f32)> + 'a;

/// What a body shows by a layout of what the page declared in its region.
pub struct Layout<'a, I> {
    /// Its parts, held to the [page](Contents).
    pub parts: Part<I>,
    /// How large each control is, in this much room: `None` for what the layout names and nobody knows, which is a fault.
    pub size: &'a SizeOf<'a, I>,
    /// Paints a part in its place that isn't text, and of a control says where it is. Where a part that does nothing is, such as
    /// a picture's, is said by the body.
    pub paint: &'a dyn Fn(&mut Ui<'_, I>, &I, Rect),
}

impl<I: Clone + PartialEq + Hash> Body<I> {
    /// One with nothing in it yet. `name` tells it from other lists in the same window.
    pub fn new(name: &'static str) -> Self {
        Self {
            list: List::new(name, false),
            came: Vec::new(),
            pieces: Pieces::default(),
        }
    }

    /// What tells it from others.
    pub fn name(&self) -> &'static str {
        self.list.name()
    }

    /// Declares that it shows the region that is open.
    pub fn declare<C: Clone>(&self, page: &mut Page<'_, I, C>) {
        self.list.declare(page);
    }

    /// Goes back to its top, as where it shows another thing.
    pub fn restart(&mut self) {
        self.list.scroll_to(0.0);
    }

    /// Has what shows stay where it is in the window, where the view stands higher or lower as it is shown next:
    /// [`List::outstay`].
    pub fn outstay(&mut self) {
        self.list.outstay();
    }

    /// Has the wheel turn it here too, over what stands beneath it and scrolls nothing itself.
    pub fn turn_over(&self, ui: &mut Ui<'_, I>, place: Rect) {
        self.list.turn_over(ui, place);
    }

    /// Shows it in its view, scrolled to what is to be seen of it. `paint` is given where its top is. While the body itself has
    /// the keyboard, as `id`, a ring stands around it, this far inside at its sides, and at its top and bottom.
    ///
    /// # Panics
    ///
    /// In a debug build, where the page has something in that region that is no [piece](Scrolled::pieces), nor in one, nor
    /// [apart](Scrolled::apart).
    pub fn show(
        &mut self,
        ui: &mut Ui<'_, I>,
        theme: &Theme,
        (id, view, inside): (&I, Rect, (f32, f32)),
        Scrolled {
            height,
            focus,
            came,
            find,
            pieces,
            apart,
        }: Scrolled<'_, I>,
        paint: impl FnOnce(&mut Ui<'_, I>, f32),
    ) where
        I: Debug,
    {
        if let Some(came) = came {
            self.came = came;
            self.list.bring_part();
        }
        let both = |one: Edges, other: Edges| (one.0.min(other.0), one.1.max(other.1));
        let came = self.came.iter().filter_map(find).reduce(both);
        let look = look(theme, view.width());
        let Self {
            list, pieces: held, ..
        } = self;
        let went = |ui: &Ui<'_, I>, seen: &Seen| held.follow(ui, (seen, false), pieces);
        list.show_one(ui, view, &look, (height, focus), (came, went), paint);
        let page = ui.inside(id).map(|(id, _)| id);
        let page = page.filter(|id| !apart.contains(id));
        self.pieces.hold_to(self.list.name(), ui, page);
        if ui.is_marked(id) {
            ring(ui, theme, view.inset(inside.0, inside.1));
        }
    }

    /// Shows what the page has in its region, `id`, by a layout as wide as the view beside the scroll bar. The texts are
    /// painted by this, and every other part by the layout's `paint`. Whoever shows it places the region.
    ///
    /// # Panics
    ///
    /// In a debug build, where the layout leaves out what the page has there: see [`Contents::lay`].
    pub fn lay(
        &mut self,
        ui: &mut Ui<'_, I>,
        theme: &Theme,
        (id, view): (&I, Rect),
        Layout { parts, size, paint }: Layout<'_, I>,
    ) where
        I: Debug,
    {
        let width = width_inside(view.width());
        let places = Contents::of(ui, id).lay(parts, &mut Sizes(ui, size), width);
        let reach = theme.focus_reach;
        let focused = ui
            .focus()
            .and_then(|own| places.keyed().find(|(id, _)| *id == own));
        let focus = focused.map(|(_, it)| (it.top - reach, it.bottom + reach));
        let pieces = |each: &mut dyn FnMut(&I, Edges)| {
            let all = places.keyed();
            all.for_each(|(id, it)| each(id, (it.top, it.bottom)));
        };
        let scrolled = Scrolled::still(places.height(), focus, &pieces);
        self.show(
            ui,
            theme,
            (id, view, (reach, reach)),
            scrolled,
            |ui, top| {
                for (at, words) in places.words() {
                    ui.backend.text(at.moved(view.left, top), &words, None);
                }
                // Each is placed whether it shows or not: the page has it, and Tab goes there.
                for (id, place, is_text) in places.keyed_texts() {
                    let place = place.moved(view.left, top);
                    let does_nothing =
                        |id| matches!(ui.control(id), Some(it) if matches!(it.kind, Kind::Inert));
                    if does_nothing(id) {
                        ui.place(id, place);
                    }
                    if !is_text {
                        paint(ui, id, place);
                    }
                }
            },
        );
    }
}

/// What lays out a layout's texts, and says how large its other parts are.
struct Sizes<'a, 'u, 's, I>(&'a mut Ui<'u, I>, &'s SizeOf<'s, I>);

impl<I> Measure<I> for Sizes<'_, '_, '_, I> {
    fn lay(&mut self, job: Job) -> Rc<Laid> {
        self.0.backend.lay(job)
    }

    fn size(&mut self, id: &I, room: Room) -> Option<(f32, f32)> {
        self.1(self.0, id, room)
    }
}
