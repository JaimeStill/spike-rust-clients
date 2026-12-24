//! The choice of the agent whose side of a session shows. A session may have started any number of sub-agents, so the choice
//! has a part of the view at the most, and scrolls by itself where it needs more: the conversation is what a person came for.

use super::body::AGENTS;
use super::page::Leave;
use super::session::Placed;
use super::{Command, Id, Region, Screen};
use crate::Feed;
use mikoshi_state::focus::{Focus, InView};
use native_components::{Theme, chosen_place};
use native_toolkit::{List, Page, Rect, Ui};

/// The most of the view's height that the choice takes.
const SHARE: f32 = 0.25;
/// How many lines of it show all the same. The half one says that there are more.
const LINES: f32 = 4.5;
/// How many show where the message to send would lie out of view otherwise.
const LEAST: f32 = 2.5;

pub(super) const AGENT: Id = Id::View(InView::Agent);

impl<F: Feed> Screen<F> {
    /// Declares the choice, in the group that scrolls it.
    pub(super) fn declare_agents(
        &self,
        page: &mut Page<'_, Id, Command>,
        at: &Focus,
        leave: Leave<'_>,
    ) {
        let group = Region::Agents;
        page.open(Id::Region(group), self.region(group), Vec::new());
        page.scrolls(AGENTS);
        self.declare_control(page, at, leave);
        page.close();
    }

    /// The place of the options, beside the scroll bar.
    pub(super) fn agents_within(view: Rect) -> Rect {
        List::<u8, ()>::divide(view).0
    }

    /// How high the choice shows, of the `whole` that it needs, in a view this high.
    pub(super) fn agents_height(theme: &Theme, whole: f32, view: f32) -> f32 {
        let least = theme.reading(theme.ink).line * LINES;
        whole.min((view * SHARE).max(least).floor())
    }

    /// How much of its `height` the choice can do without.
    pub(super) fn agents_give(theme: &Theme, height: f32) -> f32 {
        let least = theme.reading(theme.ink).line * LEAST;
        (height - least).floor().max(0.0)
    }

    /// Shows the choice where it has scrolled to, with the agent whose side shows in view as that comes to show, and as the
    /// choice gets another height, wherever the focus is.
    pub(super) fn show_agents(
        &mut self,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        placed: &Placed,
        (left, top): (f32, f32),
    ) {
        let Some((place, whole)) = placed.agents else {
            return;
        };
        let view = place.moved(left, top);
        let region = Id::Region(Region::Agents);
        ui.place(&region, view);
        let reach = theme.focus_reach;
        let within = Self::agents_within(view);
        let chosen = chosen_place(ui, theme, &AGENT, within.width());
        let chosen = chosen.map(|it| (it.top - reach, it.bottom + reach));
        let focus = chosen.filter(|_| ui.focus() == Some(&AGENT));
        let now = (self.here.side, view.height());
        let has_turned = std::mem::replace(&mut self.chosen_side, now) != now;
        let came = chosen.filter(|_| has_turned);
        let top = self.agents.settle(ui, theme, view, whole, focus, came);
        // The ring around an option reaches over the edge at the side, where nothing is cut.
        let shown = view.inset(-reach, 0.0);
        ui.within(shown, |ui| {
            let all = Rect {
                top,
                bottom: top + whole,
                ..within
            };
            self.put(ui, &AGENT, all);
        });
        self.agents.frame(ui, theme, &region, (view, 0.0));
    }
}
