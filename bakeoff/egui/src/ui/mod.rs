//! The interface, in egui.

mod answer;
mod bench;
mod composer;
mod dialog;
mod enter;
mod fonts;
mod list;
mod skipping;
mod theme;
mod tree;

use eframe::egui::{
    self, Button, CentralPanel, Context, Event, Frame, Id, Key, Margin, Panel, RichText, Role,
    Theme, Ui, UiBuilder,
};

use crate::model::screen::{Region, Screen};
use crate::model::stream::Stream;
use crate::model::{ANSWER, REFUSAL};

pub use bench::Measure;

const WIDE: f32 = 720.0;
const FULL: f32 = 1280.0;

/// What a run starts with.
#[derive(Clone, Debug)]
pub struct Options {
    /// The screen to open.
    pub screen: Screen,
    /// Light or dark. The system's, if unset.
    pub theme: Option<Theme>,
    /// Whether the text cursor blinks, which keeps the picture from resting.
    pub blink: bool,
    /// Uses the system's fonts alone, to show how they look.
    pub system_fonts_only: bool,
    /// The locale that picks between Chinese and Japanese fonts. The system's, if unset.
    pub locale: Option<String>,
    /// Stops a live answer at this many characters, until a key or a button is let go.
    pub hold: Option<usize>,
    /// How many copies of the answer stand before the one shown.
    pub earlier: usize,
    /// Makes each of those copies a message of its own.
    pub split: bool,
    /// Skips the answer's blocks that are off screen. A prototype: see `ui/skipping.rs`.
    pub skip: bool,
    /// What to measure, if anything.
    pub measure: Option<Measure>,
}

/// The sample.
pub struct Sample {
    screen: Screen,
    region: Region,
    tree: tree::Tree,
    list: list::List,
    stream: Stream,
    composer: composer::Composer,
    dialog: dialog::Dialog,
    skipping: Option<skipping::Skipping>,
    bench: Option<bench::Bench>,
    actions_width: f32,
    composer_height: f32,
}

impl Sample {
    /// Builds the interface on a fresh context.
    pub fn new(ctx: &Context, options: Options) -> Self {
        fonts::install(ctx, options.system_fonts_only, options.locale.as_deref());
        theme::install(ctx, options.theme, options.blink);
        let screen = options.screen;
        let mut stream = match screen {
            Screen::Streaming => Stream::stopped(ANSWER, 598),
            Screen::Empty | Screen::Error => Stream::default(),
            Screen::Live => Stream::live(
                [ANSWER.trim_end(); 5].join("\n\n"),
                ctx.input(|input| input.time),
            ),
            _ => Stream::stopped(ANSWER, usize::MAX),
        };
        if options.earlier > 0 {
            stream = stream.after(options.earlier, ANSWER, options.split);
        }
        if let Some(characters) = options.hold {
            stream.hold(characters);
        }
        Self {
            screen,
            region: screen.region(),
            tree: tree::Tree::new(screen),
            list: list::List::new(screen),
            stream,
            composer: composer::Composer::default(),
            dialog: dialog::Dialog::new(screen == Screen::Dialog),
            skipping: options.skip.then(skipping::Skipping::default),
            bench: options.measure.map(bench::Bench::new),
            actions_width: 0.0,
            composer_height: 0.0,
        }
    }

    /// The last message sent.
    pub fn sent(&self) -> Option<&str> {
        self.composer.sent()
    }

    /// The name the dialog last created.
    pub fn created(&self) -> Option<&str> {
        self.dialog.created()
    }

    /// The answer, as far as it has arrived.
    pub fn stream(&self) -> &Stream {
        &self.stream
    }

    /// The list's selected row, counted from zero.
    pub fn selected_document(&self) -> Option<usize> {
        self.list.selected()
    }

    fn bar(&mut self, ui: &mut Ui, wide: bool) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Mikoshi").variation("wght", 650.0).size(16.0));
            ui.add_space((ui.available_width() - self.actions_width).max(0.0));
            let actions = ui.horizontal(|ui| {
                self.dialog.button(ui);
                let dark = ui.visuals().dark_mode;
                let label = if dark { "Light" } else { "Dark" };
                if ui.button(label).clicked() {
                    ui.ctx()
                        .set_theme(if dark { Theme::Light } else { Theme::Dark });
                }
            });
            let width = actions.response.rect.width();
            if (width - self.actions_width).abs() > 0.5 {
                self.actions_width = width;
                ui.ctx()
                    .request_discard("the header's buttons changed width");
            }
        });
        if !wide {
            ui.horizontal(|ui| {
                for region in Region::ALL {
                    let chosen = self.region == region;
                    let button = Button::selectable(chosen, region.title());
                    if ui.add(button).clicked() {
                        self.region = region;
                    }
                }
            });
        }
    }

    /// The answer above the message field, drawn in that order because Tab follows it.
    fn conversation(&mut self, ui: &mut Ui, pane: Frame) {
        let mut above = ui.available_rect_before_wrap();
        above.max.y -= self.composer_height;
        let mut answer = ui.new_child(UiBuilder::new().id_salt("conversation").max_rect(above));
        CentralPanel::default()
            .frame(pane)
            .show(&mut answer, |ui| self.region(ui, Region::Answer));
        let composer = Panel::bottom("composer")
            .resizable(false)
            .frame(pane)
            .show(ui, |ui| self.composer.show(ui));
        let height = composer.response.rect.height();
        if (height - self.composer_height).abs() > 0.5 {
            self.composer_height = height;
            ui.ctx().request_discard("the message field changed height");
        }
    }

    fn region(&mut self, ui: &mut Ui, region: Region) {
        let named = UiBuilder::new()
            .id_salt(region.title())
            .accessibility_role(Role::Region)
            .accessibility_label(region.title());
        ui.scope_builder(named, |ui| {
            if self.screen == Screen::Error {
                refusal(ui);
                return;
            }
            match region {
                Region::Contexts => self.tree.show(ui),
                Region::Documents => {
                    let offset = self.bench.as_ref().and_then(bench::Bench::list_offset);
                    self.list.show(ui, self.tree.opened(), offset);
                }
                Region::Answer => answer::show(ui, &self.stream, self.skipping.as_mut()),
            }
        });
    }
}

impl eframe::App for Sample {
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        ui.input_mut(|input| input.events.retain(|event| !repeats_command(event)));
        let now = ui.input(|input| input.time);
        self.stream.poll(now);
        let released = ui.input(|input| {
            input.pointer.any_released()
                || input
                    .events
                    .iter()
                    .any(|event| matches!(event, Event::Key { pressed: false, .. }))
        });
        if released {
            self.stream.resume(now);
        }
        if self.stream.is_live() && !self.stream.is_held() {
            ui.ctx().request_repaint();
        }
        if let Some(bench) = &mut self.bench {
            bench.frame(ui.ctx(), frame, self.stream.is_live());
        }

        let width = ui.available_width();
        let wide = width >= WIDE;
        let pane = Frame::new()
            .fill(ui.visuals().panel_fill)
            .inner_margin(Margin::same(12));
        Panel::top("bar")
            .frame(pane.inner_margin(Margin::symmetric(12, 8)))
            .show(ui, |ui| self.bar(ui, wide));

        let composes = wide || self.region == Region::Answer;
        if wide {
            let share = ((width - WIDE) / (FULL - WIDE)).min(1.0);
            for (region, least, most) in [
                (Region::Contexts, 148.0, 280.0),
                (Region::Documents, 320.0, 400.0),
            ] {
                let width = egui::lerp(least..=most, share).round();
                Panel::left(region.title())
                    .exact_size(width)
                    .resizable(false)
                    .frame(pane)
                    .show(ui, |ui| self.region(ui, region));
            }
        }
        if composes {
            self.conversation(ui, pane);
        } else {
            CentralPanel::default()
                .frame(pane)
                .show(ui, |ui| self.region(ui, self.region));
        }
        self.dialog.show(ui.ctx());
    }
}

/// Whether a held key would press a button again, perhaps one that has only just taken the focus.
fn repeats_command(event: &Event) -> bool {
    matches!(
        event,
        Event::Key {
            key: Key::Enter | Key::Space,
            repeat: true,
            modifiers,
            ..
        } if modifiers.is_none()
    )
}

fn refusal(ui: &mut Ui) {
    let color = ui.visuals().error_fg_color;
    let label = ui.label(RichText::new(REFUSAL).color(color));
    ui.ctx().accesskit_node_builder(label.id, |node| {
        node.set_role(Role::Alert);
        node.clear_value();
        node.set_label(REFUSAL);
    });
}

fn has_focus(ui: &Ui, id: Id) -> bool {
    ui.memory(|memory| memory.has_focus(id))
}

fn hold_arrows(ui: &Ui, id: Id) {
    ui.memory_mut(|memory| {
        memory.set_focus_lock_filter(
            id,
            egui::EventFilter {
                vertical_arrows: true,
                horizontal_arrows: true,
                ..Default::default()
            },
        );
    });
}

fn ring(ui: &Ui, rect: egui::Rect) {
    ui.painter().rect_stroke(
        rect,
        4.0,
        ui.visuals().widgets.active.bg_stroke,
        egui::StrokeKind::Inside,
    );
}
