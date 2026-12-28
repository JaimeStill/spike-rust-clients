//! What can be done with the context, the item or the chat that shows: one bar beside its name, whose look and whose menu are
//! [`Actions`]' alone.
//!
//! The state says which actions there are, in which order, and why one can't be done now. Here each gets its icon and its word.
//! How many of them show is decided as a frame begins, from the room there is then, so that the page that is declared and the
//! picture that is drawn have the same ones.

use super::names::name;
use super::page::Leave;
use super::session::Piece;
use super::{Command, Id, PANE, Screen};
use crate::Feed;
use mikoshi_state::command::Task;
use mikoshi_state::focus::{DETAILS, Focus, InView, Part as Of};
use mikoshi_state::state::Opens;
use mikoshi_state::view::View;
use native_components::glyph::octicons;
use native_components::layout::Part;
use native_components::{Action, Actions, Theme};
use native_interface::{Control, Kind, SelectOption};
use native_surface::{Backend, Job, Segment};
use native_view::Page;

/// What the button of the menu is called.
const MORE: &str = "More actions";
const DOWNLOADS: [&str; 2] = ["Download", "Stop saving"];
const OPENS: [&str; 3] = ["Open a copy", "Stop opening", "Open again"];

/// How an action looks: its icon, its word where that isn't its name, and all the words that it may come to say there.
struct Look {
    icon: &'static [Segment],
    word: Option<&'static str>,
    all: &'static [&'static str],
}

impl Look {
    fn of(icon: &'static [Segment]) -> Self {
        Self {
            icon,
            word: None,
            all: &[],
        }
    }
}

/// Whether it is one of the actions on what shows, or their menu.
pub(super) fn is_action(id: &Id) -> bool {
    let is_own = matches!(
        id,
        Id::View(
            InView::Begin(_)
                | InView::Save
                | InView::Details
                | InView::OpenCopy
                | InView::Citations
                | InView::Answers
                | InView::Delete
        )
    );
    is_own || *id == Id::More
}

impl<F: Feed> Screen<F> {
    /// How wide the side pane is where it is docked, in a window this wide.
    pub(super) fn docked(&self, window: f32) -> f32 {
        let state = self.feed.state();
        if state.shows_contexts() && !state.has_drawer() {
            self.theme.em(PANE).min(window * 0.45).round()
        } else {
            0.0
        }
    }

    /// How wide what shows has it, beside the ways to the areas and the side pane.
    pub(super) fn room(&self, backend: &mut dyn Backend) -> f32 {
        let beside = self.beside_areas(backend) + self.docked(self.wide);
        self.wide - beside - 2.0 * self.margin()
    }

    /// Decides what there is room for beside an item's content, and which actions show and how, in a window as wide as this
    /// frame's, by the settings there are now.
    pub(super) fn fit_actions(&mut self, backend: &mut dyn Backend) {
        self.restyle(self.wide);
        self.fit_details(backend);
        let own = self.feed.state().order_in(Of::View).into_iter();
        let all: Vec<_> = own.filter_map(|at| self.action(&at)).collect();
        // The one that is what most people come for stays in sight.
        let always = match self.feed.state().view() {
            View::Context(_) | View::Sessions(_) => 1,
            // What else there is to know of a file is a press away in every window, too.
            View::Item(_) => 2,
            _ => 0,
        };
        let room = self.room(backend);
        self.actions = Actions::fit(backend, &self.theme, (all, always), room);
    }

    fn action(&self, at: &Focus) -> Option<Action<Id>> {
        let id = name(at)?;
        let look = self.look_of(&id)?;
        let name = match look.word {
            Some(word) => word.to_owned(),
            None => self.control(at)?.name.to_string(),
        };
        Some(Action {
            destroys: is_grave(&id),
            others: look.all.iter().map(ToString::to_string).collect(),
            icon: look.icon,
            name,
            id,
        })
    }

    fn look_of(&self, id: &Id) -> Option<Look> {
        let Id::View(id) = id else {
            return None;
        };
        Some(match id {
            InView::Begin(Task::CreateContext) => Look::of(octicons::PLUS),
            InView::Begin(Task::RenameContext) => Look::of(octicons::PENCIL),
            InView::Begin(Task::MoveContext) => Look::of(octicons::MOVE),
            InView::Begin(Task::EditRules) => Look::of(octicons::SHIELD),
            InView::Begin(Task::DeleteContext) | InView::Delete => Look::of(octicons::TRASH),
            InView::Details => Look {
                word: Some(DETAILS),
                ..Look::of(octicons::INFO)
            },
            InView::Citations => Look::of(octicons::QUOTE),
            InView::Answers => Look::of(octicons::NOTE),
            InView::Save => {
                let goes_on = self.is_saving();
                Look {
                    icon: if goes_on {
                        octicons::STOP
                    } else {
                        octicons::DOWNLOAD
                    },
                    word: Some(DOWNLOADS[usize::from(goes_on)]),
                    all: &DOWNLOADS,
                }
            }
            InView::OpenCopy => {
                let does = self.opens()?;
                Look {
                    icon: if does == Opens::Stops {
                        octicons::STOP
                    } else {
                        octicons::OPEN
                    },
                    word: Some(match does {
                        Opens::First => OPENS[0],
                        Opens::Stops => OPENS[1],
                        Opens::Again => OPENS[2],
                    }),
                    all: &OPENS,
                }
            }
            _ => return None,
        })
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
        let of = |id: &Id| controls.iter().find(|at| name(at).as_ref() == Some(id));
        let hidden = hidden.iter().filter_map(|action| {
            let control = self.control(of(&action.id)?)?;
            let Kind::Button(sends) = control.kind else {
                return None;
            };
            Some(SelectOption {
                refused: control.refused,
                about: control.about,
                ..SelectOption::new(action.name.clone(), sends)
            })
        });
        let options: Vec<_> = hidden.collect();
        if !options.is_empty() {
            page.add(Id::More, Control::new(MORE, Kind::Menu { options }));
        }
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
            let down = ((self.actions.high() - line) / 2.0).max(0.0).round();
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
