//! One of the toolkit's programs, shown by egui.

use crate::bridge::{self, Bridge};
use crate::frame::{Frame, blend_for};
use crate::{fonts, window};
use eframe::egui::{self, Context, Id, RawInput, Ui};
use native_catalog::Feed;
use native_frame::{App, Memory};
use native_surface::{DOUBLE_CLICK, Input};
use native_view::Budget;
use std::num::NonZeroUsize;

/// A program and what is kept of its window.
pub struct Program<A: App> {
    /// The program.
    pub app: A,
    pub(crate) memory: Memory<A::Id>,
}

impl<A: App> Program<A> {
    /// Takes over egui's input, fonts, and accessibility tree, and draws text in the faces of `fonts`. A still one's
    /// caret doesn't blink.
    pub fn new(ctx: &Context, app: A, is_still: bool, fonts: &Feed) -> Self {
        fonts::install(ctx, fonts);
        ctx.add_plugin(Bridge::default());
        ctx.options_mut(|options| {
            // A frame does what was asked for, so it can't be thrown away and shown again.
            options.max_passes = NonZeroUsize::MIN;
            // A window's text has the size that a person set. Ctrl with plus and minus is the program's to hear, also in a field.
            // Ctrl+Q still closes the window, as the systems' own programs do, and the program is told as by its button.
            options.zoom_with_keyboard = false;
            options.input_options.surrender_focus_on = egui::SurrenderFocusOn::Never;
            options.input_options.max_double_click_delay = DOUBLE_CLICK;
        });
        ctx.all_styles_mut(|style| {
            style.visuals.text_cursor.blink = !is_still;
            // The toolkit says what the pointer is on, by where it is placed and no farther: egui would show a field's
            // pointer from 5 pixels beside it.
            style.interaction.interact_radius = 0.0;
        });
        Self {
            app,
            memory: Memory::default(),
        }
    }

    /// Counts what each frame has for work that can wait by `budget`, as a test's window does.
    pub fn set_budget(&mut self, budget: Budget) {
        self.memory.set_budget(budget);
    }

    /// Where the focus is.
    pub fn focus(&self) -> Option<&A::Id> {
        self.memory.focus()
    }

    /// Shows a frame.
    pub fn show(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let is_heard = ctx.accesskit_node_builder(Id::unique("toolkit"), |_| {});
        let listener = is_heard.map(|()| window::times_tree_requested(&ctx));
        let (events, [wheel, across]) = bridge::with(&ctx, |bridge| bridge.start_frame(&ctx));
        let input = ctx.input(|input| Input {
            events,
            wheel,
            across,
            held: input.pointer.primary_down(),
            time: input.time,
            step: input.stable_dt.min(0.1),
            size: input.content_rect().size().into(),
            listener,
        });
        self.memory.frame(&mut self.app, input, &mut Frame::new(ui));
    }
}

impl<A: App> eframe::App for Program<A> {
    /// Asks the program for its ground before each pass, as egui takes the blending of the letters as that begins. Else it would
    /// blend the first for a dark window, and a light one would have its letters too bold until the second is laid out, which on a
    /// long page takes seconds.
    fn raw_input_hook(&mut self, ctx: &Context, _raw_input: &mut RawInput) {
        if let Some(ground) = self.app.ground() {
            blend_for(ctx, ground);
        }
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }
}
