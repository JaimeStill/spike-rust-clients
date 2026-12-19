//! The whole screen: three regions side by side, or one at a time in a narrow window.

use std::cell::Cell;

use gpui_kit::base::{actions::Confirm, input::CursorBlink};
use gpui_kit::component::{
    ActiveTheme as _, Colorize as _, Disableable as _, IconName, StyledExt as _, Theme, ThemeMode,
    WindowExt as _,
    button::{Button, ButtonVariants as _},
    dialog::{DialogClose, DialogFooter},
    h_flex,
    input::{Input, InputEvent, InputState},
    tab::{Tab, TabBar},
    v_flex,
};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, FocusHandle, Focusable as _,
    InteractiveElement as _, IntoElement, KeyBinding, NoAction, ParentElement as _, Pixels, Render,
    Role, SharedString, StatefulInteractiveElement as _, Styled as _, Window, div,
    prelude::FluentBuilder as _, px,
};

use crate::{
    answer::{self, Answer, Live},
    contexts::{self, Contexts},
    documents::{self, Documents},
    fixture::{Region, Screen},
};

const NARROW: Pixels = px(720.);
const WIDE: Pixels = px(1280.);

/// Replaces the system's family where it is installed. On Linux the system's can be a variable
/// font, and GPUI draws those at one weight, with no bold.
const FAMILY: &str = "Liberation Sans";

/// How the program opens.
pub struct Options {
    /// The theme at the start.
    pub theme: ThemeMode,
    /// Whether the caret and animations keep still, so that a capture can tell when the picture rests.
    pub steady: bool,
    /// How `live` streams.
    pub live: Live,
}

/// Prepares the framework and the program's own keys. Enter in a dialog goes to the control in focus,
/// where the framework confirms the dialog.
pub fn init(options: &Options, cx: &mut App) {
    gpui_kit::init(cx);
    contexts::init(cx);
    documents::init(cx);
    answer::init(cx);
    cx.bind_keys([KeyBinding::new("enter", NoAction {}, Some("Dialog"))]);
    change_theme(options.theme, cx);
    let installed = cx
        .text_system()
        .all_font_names()
        .iter()
        .any(|name| name == FAMILY);
    let steady = options.steady;
    if steady {
        cx.set_reduce_motion(true);
    }
    Theme::update(cx, |theme| {
        if installed {
            theme.font_family = FAMILY.into();
        }
        if steady {
            theme.cursor_blink = CursorBlink::steady();
        }
    });
}

fn change_theme(mode: ThemeMode, cx: &mut App) {
    Theme::change(mode, None, cx);
    Theme::update(cx, |theme| {
        theme.ring = theme.muted_foreground;
        theme.list_active_border = theme.info.mix_oklab(theme.foreground, 0.8);
        theme.list_active = theme.list_active_border.opacity(0.2);
    });
}

/// How the dialog closed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// A context was named and created.
    Created(SharedString),
    /// Nothing was created.
    Cancelled,
}

/// The whole screen.
pub struct Bakeoff {
    /// The tree of contexts.
    pub contexts: Entity<Contexts>,
    /// The list of documents.
    pub documents: Entity<Documents>,
    /// The answer and its text field.
    pub answer: Entity<Answer>,
    /// How the dialog closed, each time it did.
    pub outcomes: Vec<Outcome>,
    region: Region,
    opener: FocusHandle,
}

impl Bakeoff {
    /// Builds a screen.
    pub fn new(screen: Screen, live: Live, window: &mut Window, cx: &mut Context<Self>) -> Self {
        if screen == Screen::Dialog {
            cx.defer_in(window, Self::open_dialog);
        }
        Self {
            contexts: cx.new(|cx| Contexts::new(screen, window, cx)),
            documents: cx.new(|cx| Documents::new(screen, window, cx)),
            answer: cx.new(|cx| Answer::new(screen, live, window, cx)),
            outcomes: Vec::new(),
            region: screen.region(),
            opener: cx.focus_handle(),
        }
    }

    fn header(&self, narrow: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = cx.theme().is_dark();
        h_flex()
            .id("header")
            .role(Role::Banner)
            .flex_none()
            .w_full()
            .justify_between()
            .gap_2()
            .px_3()
            .py_2()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(div().font_semibold().child("Mikoshi"))
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        Button::new("new-context")
                            .outline()
                            .icon(IconName::Plus)
                            .label("New context")
                            .track_focus(&self.opener)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.opener.focus(window, cx);
                                this.open_dialog(window, cx);
                            })),
                    )
                    .child(
                        Button::new("theme")
                            .outline()
                            .icon(if dark { IconName::Sun } else { IconName::Moon })
                            .map(|this| match (narrow, dark) {
                                (false, true) => this.label("Light theme"),
                                (false, false) => this.label("Dark theme"),
                                (true, true) => this.accessibility_label("Light theme"),
                                (true, false) => this.accessibility_label("Dark theme"),
                            })
                            .on_click(|_, _, cx| {
                                let mode = if cx.theme().is_dark() {
                                    ThemeMode::Light
                                } else {
                                    ThemeMode::Dark
                                };
                                change_theme(mode, cx);
                            }),
                    ),
            )
    }

    fn open_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let view = cx.entity();
        let name = cx.new(|cx| InputState::new(window, cx).placeholder("Shipping contracts"));
        window
            .subscribe(&name, cx, |_, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    confirm(window, cx);
                }
            })
            .detach();
        let first = Cell::new(true);
        window.open_dialog(cx, move |dialog, window, cx| {
            if first.replace(false) {
                name.focus_handle(cx).focus(window, cx);
            }
            let blank = name.read(cx).value().trim().is_empty();
            let (created, cancelled, field) = (view.clone(), view.clone(), name.clone());
            dialog
                .title("New context")
                .w(px(420.))
                .on_ok(move |_, _, cx| {
                    let name = field.read(cx).value();
                    !name.trim().is_empty() && finish(&created, Outcome::Created(name), cx)
                })
                .on_cancel(move |_, _, cx| finish(&cancelled, Outcome::Cancelled, cx))
                .child(
                    v_flex()
                        .gap_2()
                        .child(div().text_sm().font_medium().child("Name"))
                        .child(Input::new(&name).aria_label("Name")),
                )
                .footer(
                    DialogFooter::new()
                        .child(DialogClose::new().trigger(|button| {
                            button
                                .outline()
                                .w_full()
                                .label("Cancel")
                                .accessibility_label("Cancel")
                        }))
                        .child(
                            div().size_full().child(
                                Button::new("create")
                                    .primary()
                                    .w_full()
                                    .label("Create")
                                    .disabled(blank)
                                    .on_click(|_, window, cx| confirm(window, cx)),
                            ),
                        ),
                )
        });
    }

    fn switcher(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div().flex_none().px_3().pt_2().child(
            TabBar::new("regions")
                .segmented()
                .w_full()
                .selected_index(
                    Region::ALL
                        .iter()
                        .position(|region| *region == self.region)
                        .unwrap_or(0),
                )
                .children(Region::ALL.map(|region| Tab::new().flex_1().label(region.name())))
                .on_click(cx.listener(|this, index: &usize, _, cx| {
                    if let Some(region) = Region::ALL.get(*index) {
                        this.region = *region;
                        cx.notify();
                    }
                })),
        )
    }

    fn region(&self, region: Region, cx: &App) -> AnyElement {
        let content = match region {
            Region::Tree => self.contexts.clone().into_any_element(),
            Region::List => self.documents.clone().into_any_element(),
            Region::Answer => self.answer.clone().into_any_element(),
        };
        let detail = match region {
            Region::Tree => self.contexts.read(cx).opened(),
            Region::List | Region::Answer => None,
        };
        v_flex()
            .size_full()
            .min_w_0()
            .min_h_0()
            .child(
                h_flex()
                    .flex_none()
                    .gap_2()
                    .px_3()
                    .pt_2()
                    .text_sm()
                    .child(div().flex_none().font_semibold().child(region.name()))
                    .children(detail.map(|name| {
                        div()
                            .min_w_0()
                            .truncate()
                            .text_color(cx.theme().muted_foreground)
                            .child(format!("Opened {name}"))
                    })),
            )
            .child(div().flex_1().min_h_0().w_full().child(content))
            .into_any_element()
    }
}

impl Render for Bakeoff {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let narrow = window.viewport_size().width < NARROW;
        let room = ((window.viewport_size().width - NARROW) / (WIDE - NARROW)).clamp(0., 1.);
        let border = cx.theme().border;
        v_flex()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(self.header(narrow, cx))
            .map(|this| {
                if narrow {
                    this.child(self.switcher(cx)).child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .w_full()
                            .child(self.region(self.region, cx)),
                    )
                } else {
                    this.child(
                        div()
                            .flex()
                            .flex_1()
                            .min_h_0()
                            .w_full()
                            .child(
                                div()
                                    .w(px(150. + 130. * room))
                                    .flex_none()
                                    .h_full()
                                    .border_r_1()
                                    .border_color(border)
                                    .child(self.region(Region::Tree, cx)),
                            )
                            .child(
                                div()
                                    .w(px(292. + 88. * room))
                                    .flex_none()
                                    .h_full()
                                    .border_r_1()
                                    .border_color(border)
                                    .child(self.region(Region::List, cx)),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .h_full()
                                    .child(self.region(Region::Answer, cx)),
                            ),
                    )
                }
            })
    }
}

fn confirm(window: &mut Window, cx: &mut App) {
    window.dispatch_action(Box::new(Confirm { secondary: false }), cx);
}

fn finish(view: &Entity<Bakeoff>, outcome: Outcome, cx: &mut App) -> bool {
    println!("dialog: {outcome:?}");
    view.update(cx, |view, _| view.outcomes.push(outcome));
    true
}
