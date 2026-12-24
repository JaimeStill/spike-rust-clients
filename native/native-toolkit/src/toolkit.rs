//! A window's frame: what a person did, what the program makes of it, and what it shows.

use crate::interaction::{Changes, Interaction, Next, Round};
use crate::{Backend, Budget, Effect, Input, Page, Ui};
use std::hash::Hash;

/// A program in a window.
pub trait App {
    /// What names a control.
    type Id: Clone + PartialEq + Hash;
    /// What a person can ask for.
    type Command: Clone;

    /// Called as each frame starts, before anything a person did is looked at.
    fn begin(&mut self, _input: &Input, _backend: &mut dyn Backend) {}
    /// The controls there are now. It's asked for several times a frame, so it must be quick.
    fn page(&self) -> Page<'_, Self::Id, Self::Command>;
    /// Does what was asked for. Nothing else does anything.
    fn run(&mut self, command: Self::Command, backend: &mut dyn Backend);
    /// Shows itself.
    fn show(&mut self, ui: &mut Ui<'_, Self::Id>);

    /// Does what a control's [`Page::on_focus`] asks as the focus lands on it: what [`run`](Self::run) does,
    /// unless it says otherwise. No person asked for it.
    fn landed(&mut self, command: Self::Command, backend: &mut dyn Backend) {
        self.run(command, backend);
    }
    /// What it asks of the toolkit since it was last asked, oldest first, each once: its outbox. The toolkit asks
    /// after each frame begins and after each command.
    fn events(&mut self) -> Vec<Effect<Self::Id>> {
        Vec::new()
    }
}

/// What outlives the frames of a window: where a person is in it, and the time that a frame has. Between them it knows the
/// order of a frame, and nothing of what anything in it means.
///
/// The [`Interaction`] is the one owner of the focus, as the DOM is on the web. A program asks for it by [`Effect::Focus`],
/// and hears of it only by the command its page declares for a control as the focus lands there ([`Page::on_focus`]); a press
/// is routed from where it is. Nothing else keeps where it is.
pub struct Toolkit<I> {
    interaction: Interaction<I>,
    budget: Budget,
}

impl<I> Default for Toolkit<I> {
    fn default() -> Self {
        Self {
            interaction: Interaction::default(),
            budget: Budget::default(),
        }
    }
}

/// How often in a row the focus may move by what its control's command asked, before it stays where it is. What
/// the command of the last landing asks for then is dropped, not left for the next frame: a cycle of controls that
/// each ask for the next would otherwise move the focus in every frame without end, and a request would wait a frame,
/// which [`Effect::Focus`] says none does.
const HEARD: usize = 4;

impl<I> Toolkit<I> {
    /// Counts what each frame has for work that can wait by `budget`, from the next frame on.
    pub fn set_budget(&mut self, budget: Budget) {
        self.budget = budget;
    }
}

impl<I: Clone + PartialEq + Hash> Toolkit<I> {
    /// Where the focus is. It's nowhere only where there are no controls.
    pub fn focus(&self) -> Option<&I> {
        self.interaction.focus()
    }

    /// Shows a frame of `app`: does what a person asked for, in order, and draws what came of it.
    pub fn frame<A: App<Id = I>>(&mut self, app: &mut A, input: Input, backend: &mut dyn Backend) {
        self.budget.start_frame();
        let mut round = self.interaction.begin(input);
        app.begin(round.input(), backend);
        land(&mut round, app, backend);
        // Each thing that a person did finds the program as the one before left it.
        while let Some(next) = round.next(app.page()) {
            if let Next::Command(command) = next {
                app.run(command, backend);
            }
            land(&mut round, app, backend);
        }

        let round = round.rest(app.page());
        let round = round.show(&mut self.budget, backend, |ui| app.show(ui));
        let (mut round, written) = round.tell(app.page(), backend);

        let is_written = !written.is_empty();
        for (field, text) in written {
            let command = app.page().written(&field, text);
            if let Some(command) = command {
                app.run(command, backend);
            }
            // Others may look otherwise for it, and so does the field where the text wasn't taken.
            backend.wake();
        }
        if is_written {
            // What was written may ask for the focus. That is seen in the next frame.
            land(&mut round, app, backend);
        }
        round.end(app.page(), backend);
    }
}

/// Has the focus follow the program, and tells the program where it landed, which may send it on: [`HEARD`] times at most.
fn land<A: App, Step: Changes>(
    round: &mut Round<'_, A::Id, Step>,
    app: &mut A,
    backend: &mut dyn Backend,
) {
    for _ in 0..HEARD {
        let asked = app.events();
        let Some(command) = round.follow(app.page(), asked) else {
            return;
        };
        app.landed(command, backend);
    }
    app.events();
}
