//! The screen: the fixture's answer, and a field to type into, on our toolkit.

use eframe::egui::Context;
use eframe::egui_wgpu::WgpuSetup;
use eframe::wgpu::DeviceDescriptor;
use native_components::{Command, Grip, Inside, LinkKey, Names, Theme, Transcript};
use native_frame::{App, Effect};
use native_interface::{Control, Kind};
use native_markdown::Speaker;
use native_surface::{Backend, Field, Rect, Style};
use native_view::{Page, Ui};
use std::sync::Arc;

/// The answer every sample shows.
const ANSWER: &str = include_str!("../../fixture/answer.md");
/// The field's height.
const FIELD: f32 = 56.0;

/// The drawing that says that the screen is ready: those before it are done by then, and the field has the focus that the
/// first one asked for.
const READY: u8 = 3;

/// What there is to use.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Id {
    Whole,
    Link(LinkKey),
    Fold(u64),
    Draft,
    Grip(Grip),
}

/// What a person can ask for.
#[derive(Clone, Debug)]
pub enum Act {
    Read(Command),
    Write(String),
}

/// The window.
struct Screen {
    transcript: Transcript<Id>,
    theme: Theme,
    draft: String,
    /// Whether the field still has to take the focus, as the screen opens.
    is_new: bool,
    /// How many times the screen has been drawn, as far as [`READY`].
    drawn: u8,
    /// Where the system's bars leave room, which our toolkit doesn't know yet.
    context: Context,
}

impl App for Screen {
    type Id = Id;
    type Command = Act;

    fn page(&self) -> Page<'_, Id, Act> {
        let mut page = Page::default();
        self.transcript.declare(&mut page, Act::Read);
        let role = Kind::Area {
            submit: Act::Write(String::new()),
            urgent: Act::Write(String::new()),
        };
        page.add(Id::Draft, Control::new("Draft", role));
        page.write = Some(|_, text| Some(Act::Write(text)));
        page
    }

    fn run(&mut self, act: Act, backend: &mut dyn Backend) {
        match act {
            Act::Read(command) => {
                self.transcript.run(command, backend);
            }
            Act::Write(text) => {
                eprintln!("field: {text:?}");
                self.draft = text;
            }
        }
    }

    fn events(&mut self) -> Vec<Effect<Id>> {
        let is_new = std::mem::take(&mut self.is_new);
        is_new
            .then_some(Effect::Focus(Id::Draft))
            .into_iter()
            .collect()
    }

    fn show(&mut self, ui: &mut Ui<'_, Id>) {
        if self.drawn < READY {
            self.drawn += 1;
            if self.drawn == READY {
                eprintln!("ready");
            }
            ui.backend.wake();
        }
        let window = ui.window();
        let inside = self.context.content_rect();
        let (top, bottom) = (inside.min.y, inside.max.y.min(window.bottom));
        ui.backend.fill(window, 0.0, self.theme.bg.base);
        let field = Rect::new(
            window.left + 8.0,
            top + 8.0,
            window.right - 8.0,
            top + 8.0 + FIELD,
        );
        ui.backend.edge(field, 6.0, 1.0, self.theme.outline);
        let style = Style::new(self.theme.text, self.theme.ink);
        ui.edit(
            &Id::Draft,
            Field {
                is_centered: false,
                text: &mut self.draft.clone(),
                rect: field,
                style,
                marks: (self.theme.primary.tint, self.theme.primary.ink),
                lines: false,
            },
        );
        let rest = Rect::new(window.left, field.bottom + 8.0, window.right, bottom);
        self.transcript.show(ui, &self.theme, rest);
    }
}

/// Opens the window, and returns when it is gone.
pub fn run() -> eframe::Result {
    let mut options = eframe::NativeOptions::default();
    // egui-wgpu asks for WebGPU's default limits, and the simulator's Metal has 15 variables between stages, not
    // 16, so it would end there. What the adapter has is enough.
    if let WgpuSetup::CreateNew(setup) = &mut options.wgpu_options.wgpu_setup {
        setup.device_descriptor = Arc::new(|adapter| DeviceDescriptor {
            label: Some("egui wgpu device"),
            required_limits: adapter.limits(),
            ..DeviceDescriptor::default()
        });
    }
    eframe::run_native(
        "bakeoff-egui-ios",
        options,
        Box::new(|creation| {
            if let Some(render) = &creation.wgpu_render_state {
                eprintln!("adapter: {:?}", render.adapter.get_info());
            }
            let ctx = &creation.egui_ctx;
            let dark = ctx.theme() == eframe::egui::Theme::Dark;
            let names = Names {
                whole: Id::Whole,
                link: Id::Link,
                fold: Id::Fold,
                read: |id| match id {
                    Id::Link(link) => Some(Inside::Link(*link)),
                    Id::Fold(message) => Some(Inside::Fold(*message)),
                    Id::Whole | Id::Draft | Id::Grip(_) => None,
                },
                touch: Id::Grip,
            };
            let mut transcript = Transcript::new("answer", names);
            let message = transcript.add(Speaker::Answer);
            transcript.push(message, ANSWER);
            let screen = Screen {
                transcript,
                theme: {
                    let sets = native_components::tokens::Sets::shipped()
                        .unwrap_or_else(|notice| panic!("the shipped default: {notice}"));
                    let scheme = if dark {
                        native_components::tokens::Scheme::Dark
                    } else {
                        native_components::tokens::Scheme::Light
                    };
                    let choice = native_components::tokens::Choice::default();
                    Theme::new(&sets.resolve(&choice, scheme), Theme::TEXT, 1280.0)
                },
                draft: String::new(),
                is_new: true,
                drawn: 0,
                context: ctx.clone(),
            };
            // The shipped default's stacks, resolved among the system's faces.
            let letters = native_components::tokens::Sets::shipped().map(|sets| {
                sets.resolve(
                    &native_components::tokens::Choice::default(),
                    native_components::tokens::Scheme::Light,
                )
                .letters
            });
            let stacks = letters
                .map(|it| vec![it.ui, it.body, it.code])
                .unwrap_or_default();
            let fonts =
                native_catalog::Fonts::read(&[], native_catalog::Desktop::default()).feed(stacks);
            Ok(Box::new(native_egui::Program::new(
                ctx, screen, false, &fonts,
            )))
        }),
    )
}
