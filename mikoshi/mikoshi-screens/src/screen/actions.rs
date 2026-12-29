//! What can be done with the context, the item or the chat that shows: one bar beside its name, whose look and whose menu are
//! [`Actions`]' alone.
//!
//! The state says which actions there are, in which order, and why one can't be done now. Here each gets its icon and its word.
//! How many of them show is decided as a frame begins, from the room there is then, so that the page that is declared and the
//! picture that is drawn have the same ones.

use super::names::name;
use super::page::Leave;
use super::session::{Piece, is_tab};
use super::{Command, Id, Screen};
use crate::Feed;
use mikoshi_state::command::Task;
use mikoshi_state::focus::{Focus, InView, Part as Of};
use mikoshi_state::state::Opens;
use mikoshi_state::view::View;
use native_components::glyph::octicons;
use native_components::layout::Part;
use native_components::{Action, Actions, Theme, tab_size};
use native_frame::Effect;
use native_interface::{Control, Kind, SelectOption};
use native_surface::{Backend, Job, Point, Rect, Segment};
use native_view::{Page, width_inside};

/// What the button of the menu is called.
const MORE: &str = "More actions";

/// How an action looks while a press on it does one thing: its icon, and its word where that isn't its name.
type Face = (&'static [Segment], Option<&'static str>);

/// Every control that is an action on what shows, and there is no other list of them. Each has a face for each thing that its
/// button does by turns ([`Screen::face`]).
static ALL: [(InView, &[Face]); 12] = [
    (
        InView::Begin(Task::RenameContext),
        &[(octicons::PENCIL, None)],
    ),
    (InView::Begin(Task::MoveContext), &[(octicons::MOVE, None)]),
    (InView::Begin(Task::EditRules), &[(octicons::SHIELD, None)]),
    (
        InView::OpenCopy,
        &[
            (octicons::OPEN, Some("Open a copy")),
            (octicons::STOP, Some("Stop opening")),
            (octicons::OPEN, Some("Open again")),
        ],
    ),
    (InView::Details, &[(octicons::INFO, None)]),
    (InView::Citations, &[(octicons::QUOTE, None)]),
    (InView::Answers, &[(octicons::NOTE, None)]),
    (InView::Rename, &[(octicons::PENCIL, None)]),
    (
        InView::Begin(Task::DeleteContext),
        &[(octicons::TRASH, None)],
    ),
    (InView::Delete, &[(octicons::TRASH, None)]),
    (
        InView::Begin(Task::CreateContext),
        &[(octicons::PLUS, None)],
    ),
    (
        InView::Save,
        &[
            (octicons::DOWNLOAD, Some("Download")),
            (octicons::STOP, Some("Stop saving")),
        ],
    ),
];

/// Whether no menu holds it: what most people come to its view for, which is its first, and after that what else there is to
/// know of a file, which is a press away in every window.
fn is_kept(at: &InView) -> bool {
    matches!(
        at,
        InView::Begin(Task::CreateContext) | InView::Save | InView::Details
    )
}

fn faces(id: &Id) -> Option<&'static [Face]> {
    let Id::View(id) = id else {
        return None;
    };
    let own = ALL.iter().find(|it| it.0 == *id);
    own.map(|it| it.1)
}

/// Whether it is one of the actions on what shows, or their menu.
pub(super) fn is_action(id: &Id) -> bool {
    faces(id).is_some() || *id == Id::More
}

/// Where the focus goes from one of these that is gone: to the menu, which it went into as its room became less, and from that
/// to the first of those that it may have held.
pub(super) fn instead_of(id: &Id) -> Vec<Id> {
    if *id == Id::More {
        let held = ALL.iter().filter(|it| !is_kept(&it.0));
        held.map(|it| Id::View(it.0.clone())).collect()
    } else {
        vec![Id::More]
    }
}

impl<F: Feed> Screen<F> {
    /// Decides what shows of each bar and how, and what there is room for beside an item's content, in a window as wide as this
    /// frame's, by the settings there are now.
    pub(super) fn fit_bars(&mut self, backend: &mut dyn Backend) {
        self.restyle(self.wide);
        self.fit_header(backend);
        self.fit_actions(backend);
        self.come_back();
    }

    fn fit_actions(&mut self, backend: &mut dyn Backend) {
        let window = Rect::sized(Point::ZERO, self.wide, self.high);
        let room = self.inside_view(self.rooms(backend, window).view).width();
        // Only what scrolls takes the head along, so where the last row of a list has just gone it stands as before.
        let lacks_rows = self.is_for_rows() && !self.has_rows();
        let head = &mut self.here.head;
        head.scrolls = head.is_to_scroll && !lacks_rows;
        // By whether the head scrolls in this frame, for the next one may never come.
        self.fit_details(room);
        let head = &self.here.head;
        // It stands beside the content's scroll bar then. Another view has the bar at its own edge.
        let is_item = matches!(self.feed.state().view(), View::Item(_));
        let room = if head.scrolls && is_item {
            width_inside(room)
        } else {
            room
        };
        let own = self.feed.state().order_in(Of::View);
        let all: Vec<_> = own.iter().filter_map(|at| self.action(at)).collect();
        let is_kept = |it: &&Action<Id>| matches!(&it.id, Id::View(at) if is_kept(at));
        let always = all.iter().take_while(is_kept).count();
        // A context's stand beside its tabs, where it has those, and all others beside the name of what they are on.
        let is_of_context = matches!(
            self.feed.state().view(),
            View::Context(_) | View::Sessions(_)
        );
        let tabs = own
            .iter()
            .filter(|at| is_of_context && name(at).is_some_and(|it| is_tab(&it)));
        let tabs = tabs.filter_map(|at| self.control(at));
        let wide = tabs.map(|it| tab_size(backend, &self.theme, &it.name).0 + self.theme.space.xs);
        let all = (all, always);
        self.actions = match wide.reduce(|one, other| one + other) {
            Some(tabs) => Actions::fit(backend, &self.theme, all, room - tabs),
            None => Actions::with_name(backend, &self.theme, all, room),
        };
    }

    /// Takes in that the focus is on this control now, and what it fell from.
    pub(super) fn note_action(&mut self, id: &Id, from: Option<&Id>) {
        let from = from.filter(|it| match id {
            Id::More => faces(it).is_some(),
            Id::HeaderMenu => matches!(it, Id::Header(_)),
            _ => false,
        });
        self.left_for_menu = from.map(|it| (id.clone(), it.clone()));
    }

    /// Gives the focus back from the menu to the action that went into it, once that shows again. Whoever has the focus elsewhere by
    /// then keeps it there, which the toolkit sees to, and what is remembered goes all the same: they chose another place.
    fn come_back(&mut self) {
        let (own, head) = (&self.actions, &self.head.actions);
        let is_shown = |(menu, left): &mut (Id, Id)| {
            let is_it = |it: &Action<Id>| it.id == *left;
            match menu {
                Id::HeaderMenu => !head.in_menu().iter().any(is_it),
                _ => own.shown().iter().any(is_it),
            }
        };
        if let Some((from, to)) = self.left_for_menu.take_if(is_shown) {
            self.goes_to = Some(Effect::Return { from, to });
        }
    }

    fn action(&self, at: &Focus) -> Option<Action<Id>> {
        let id = name(at)?;
        let faces = faces(&id)?;
        let own = self.control(at)?;
        let (icon, word) = faces[self.face(at)];
        Some(Action {
            destroys: is_grave(&id),
            others: faces
                .iter()
                .filter_map(|it| it.1)
                .map(str::to_owned)
                .collect(),
            icon,
            name: word.map_or_else(|| own.name.to_string(), str::to_owned),
            id,
        })
    }

    /// Which face an action has now.
    fn face(&self, at: &Focus) -> usize {
        match at {
            Focus::View(InView::Save) => usize::from(self.is_saving()),
            Focus::View(InView::OpenCopy) => match self.opens() {
                None | Some(Opens::First) => 0,
                Some(Opens::Stops) => 1,
                Some(Opens::Again) => 2,
            },
            _ => 0,
        }
    }

    /// Declares the actions among these `controls`, in their order: those that show, and the menu with the rest. One that nobody
    /// has found room for yet, as before the first frame, is no less there, and is declared as if it showed.
    pub(super) fn declare_actions(
        &self,
        page: &mut Page<'_, Id, Command>,
        controls: &[Focus],
        leave: Leave<'_>,
    ) {
        let hidden = self.actions.in_menu();
        for at in controls {
            if !hidden.iter().any(|it| name(at).as_ref() == Some(&it.id)) {
                self.declare_control(page, at, leave);
            }
        }
        let options = self.menu_of(hidden, controls);
        if !options.is_empty() {
            page.add(Id::More, Control::new(MORE, Kind::Menu { options }));
        }
    }

    /// What the menu of a bar offers: those of its `controls` that are `hidden`, in their order.
    pub(super) fn menu_of(
        &self,
        hidden: &[Action<Id>],
        controls: &[Focus],
    ) -> Vec<SelectOption<Command>> {
        let options = controls.iter().filter_map(|at| {
            let id = name(at)?;
            let action = hidden.iter().find(|it| it.id == id)?;
            let control = self.control(at)?;
            let (Kind::Button(sends) | Kind::Link(sends)) = control.kind else {
                return None;
            };
            Some(SelectOption {
                refused: control.refused,
                about: control.about,
                ..action.option(sends)
            })
        });
        options.collect()
    }

    /// The bar of the actions, beside the `name` of what they are on. Its first line is level with them.
    pub(super) fn lay_actions(
        &self,
        theme: &Theme,
        name: Option<Job>,
        under: Option<Piece>,
    ) -> Piece {
        let name = name.map(|job| {
            let line = job.styles.first().map_or(0.0, |(_, style)| style.line);
            // Level with them, where they stand beside it.
            let beside = (self.actions.high() - line) / 2.0;
            let is_beneath = self.actions.is_beneath();
            let down = if is_beneath {
                0.0
            } else {
                beside.max(0.0).round()
            };
            let name = Part::words(job).key(Id::View(InView::Top));
            Part::column().with([name.margin_top(down)]).with(under)
        });
        self.actions.bar(theme, name, Id::More)
    }
}

/// Whether an action destroys something.
fn is_grave(id: &Id) -> bool {
    matches!(
        id,
        Id::View(InView::Delete | InView::Begin(Task::DeleteContext))
    )
}
