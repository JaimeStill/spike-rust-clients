//! A window's frame: what a person did, what the program makes of it, and what it shows.
//!
//! An [`App`] declares its controls as a [`Page`], runs commands, and shows itself. Nothing else is asked of it. A [`Memory`]
//! outlives the frames, and a backend calls it for each: it has no loop. It turns Tab, keys, clicks, and what an accessibility
//! tool asks for into the commands that the page's controls declare. An app asks for the focus by its outbox, [`App::events`],
//! and hears of it only by the command a control declares for when the focus lands there; the page declares the rest: its
//! layers, fallbacks, and generations.
//!
//! This crate knows the order of a frame, and nothing of what anything means: so it names no key, kind, role or rectangle. What
//! an event means is decided by [`native_interaction`], whose steps can only be taken in their order, and what shows a frame is
//! [`native_view`]'s. What is typed into a field is a command too, which [`Page::write`] makes, and so are the files that a person
//! drops or picks, by [`Page::files`].
//!
//! Components and an app's state never name this crate: they show themselves, and hold what is so.

use native_interaction::{End, Interaction, Next, Pressing, Wrote};
use native_surface::adapter::Update;
use native_surface::{Backend, Color, Input};
use native_view::{Budget, Page, Ui, View};
use std::hash::Hash;

/// What a program asks of its window, by [`App::events`].
pub use native_interaction::Effect;

/// A program in a window.
pub trait App {
    /// What names a control.
    type Id: Clone + PartialEq + Hash;
    /// What a person can ask for.
    type Command: Clone;

    /// The color that it fills its window with, where it knows that before it shows a frame. A backend that draws letters
    /// otherwise on a dark color than on a light one asks for it before each, the first among them. It is the
    /// color that [`show`](Self::show) fills the window with, which `native-contract` holds it to.
    fn ground(&self) -> Option<Color> {
        None
    }

    /// Called as each frame starts, before anything a person did is looked at, with how a press [stands](Pressing) by then.
    fn begin(&mut self, _input: &Input, _pressing: Pressing, _backend: &mut dyn Backend) {}
    /// The controls there are now. It's asked for twice in a frame in which nothing is done, and again after each thing that is,
    /// so it must be quick.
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
    /// What it asks of its window since it was last asked, oldest first, each once: its outbox. [`Memory::frame`] asks
    /// after each frame begins and after each command.
    fn events(&mut self) -> Vec<Effect<Self::Id>> {
        Vec::new()
    }
}

/// Drives the frames of one window, by what it keeps of that from one to the next: where a person is in it, and what shows it
/// to them. It knows the
/// order of a frame, and nothing of what anything in it means. It alone hands on what the interaction gives back: what a tool
/// is told, and when another frame is wanted.
///
/// The interaction is the one owner of the focus, as the DOM is on the web. A program asks for it by [`Effect::Focus`],
/// and hears of it only by the command its page declares for a control as the focus lands there ([`Page::on_focus`]); a press
/// is routed from where it is. Nothing else keeps where it is.
pub struct Memory<I> {
    interaction: Interaction<I>,
    view: View,
}

impl<I> Default for Memory<I> {
    fn default() -> Self {
        Self {
            interaction: Interaction::default(),
            view: View::default(),
        }
    }
}

impl<I> Memory<I> {
    /// Counts what each frame has for work that can wait by `budget`, from the next frame on.
    pub fn set_budget(&mut self, budget: Budget) {
        self.view.set_budget(budget);
    }
}

impl<I: Clone + PartialEq + Hash> Memory<I> {
    /// Where the focus is. It's nowhere only where there are no controls.
    pub fn focus(&self) -> Option<&I> {
        self.interaction.focus()
    }

    /// The page as a person uses it by now, for the rules to expect by.
    #[cfg(feature = "contract")]
    pub fn used<'p, C: Clone>(&self, page: Page<'p, I, C>) -> native_view::Used<'p, I, C> {
        self.interaction.used(page)
    }

    /// The control whose hint the last frame showed, for the rules to know a hint from anything else that comes to show.
    #[cfg(feature = "contract")]
    pub fn hinted(&self) -> Option<&I> {
        self.interaction.hinted()
    }

    /// Shows a frame of `app`: does what a person asked for, in order, and draws what came of it.
    pub fn frame<A: App<Id = I>>(&mut self, app: &mut A, input: Input, backend: &mut dyn Backend) {
        let mut changed = self.interaction.begin(input);
        app.begin(changed.input(), changed.pressing(), backend);
        // Each thing that a person did finds the program as the one before left it. The focus follows the program first, and
        // tells it where it landed, which may send it on.
        let rested = loop {
            let asked = app.events();
            match changed.next(app.page(), asked) {
                Next::Landed(command, round) => {
                    app.landed(command, backend);
                    changed = round;
                }
                Next::Command(command, round) => {
                    app.run(command, backend);
                    changed = round;
                }
                Next::Focus(round) => changed = round,
                Next::Rest(round) => break round,
            }
        };
        let view = &mut self.view;
        let seen = rested.show(|lent, scene| view.show((lent, scene), backend, |ui| app.show(ui)));
        let wrote = seen.tell(app.page(), |nodes, focus| {
            backend.update(Update::new(nodes, focus));
        });
        let again = match wrote {
            Wrote::Fields(fields, mut changed) => {
                for (id, text) in fields {
                    let command = app.page().write.and_then(|write| write(&id, text));
                    if let Some(command) = command {
                        app.run(command, backend);
                    }
                }
                // It may ask for the focus. That is seen in the next frame, which each field that was written in has: others may
                // look otherwise for it, and so does the field where the text wasn't taken.
                loop {
                    let asked = app.events();
                    match changed.finish(app.page(), asked) {
                        End::Landed(command, round) => {
                            app.landed(command, backend);
                            changed = round;
                        }
                        End::Rest(again) => break again,
                    }
                }
            }
            Wrote::Nothing(again) => again,
        };
        if let Some(time) = again {
            backend.wake_after(time);
        }
    }
}
