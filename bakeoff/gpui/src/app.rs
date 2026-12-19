//! The whole screen: three regions side by side, or one at a time in a narrow window.

use std::{cell::Cell, time::Duration};

use gpui_kit::base::input::CursorBlink;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, IconName, StyledExt as _, Theme, ThemeMode, WindowExt as _,
    button::{Button, ButtonVariants as _},
    dialog::{DialogAction, DialogClose, DialogFooter},
    h_flex,
    input::{Input, InputState},
    tab::{Tab, TabBar},
    v_flex,
};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, FocusHandle, Focusable as _,
    InteractiveElement as _, IntoElement, ParentElement as _, Pixels, Render, Role,
    StatefulInteractiveElement as _, Styled as _, Window, div, prelude::FluentBuilder as _, px,
};

use crate::{
    answer::{self, Answer},
    contexts::{self, Contexts},
    documents::{self, Documents},
    fixture::{Region, Screen},
};

const NARROW: Pixels = px(720.);

/// Replaces the system's family where it is installed. On Linux the system's can be a variable
/// font, and GPUI draws those at one weight, with no bold.
const FAMILY: &str = "Liberation Sans";

/// How the program opens.
pub struct Options {
    /// The theme at the start.
    pub theme: ThemeMode,
    /// Whether the caret and animations keep still, so that a capture can tell when the picture rests.
    pub steady: bool,
    /// How long `live` rests where `streaming` stops.
    pub hold: Duration,
}

/// Prepares the framework and the program's own keys.
pub fn init(options: &Options, cx: &mut App) {
    gpui_kit::init(cx);
    contexts::init(cx);
    documents::init(cx);
    answer::init(cx);
    Theme::change(options.theme, None, cx);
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

/// The whole screen.
pub struct Bakeoff {
    /// The tree of contexts.
    pub contexts: Entity<Contexts>,
    /// The list of documents.
    pub documents: Entity<Documents>,
    /// The answer and its text field.
    pub answer: Entity<Answer>,
    region: Region,
    opener: FocusHandle,
}

impl Bakeoff {
    /// Builds a screen.
    pub fn new(
        screen: Screen,
        hold: Duration,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        if screen == Screen::Dialog {
            cx.defer_in(window, |_, window, cx| open_dialog(window, cx));
        }
        Self {
            contexts: cx.new(|cx| Contexts::new(screen, window, cx)),
            documents: cx.new(|cx| Documents::new(screen, window, cx)),
            answer: cx.new(|cx| Answer::new(screen, hold, window, cx)),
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
                                open_dialog(window, cx);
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
                                Theme::change(mode, None, cx);
                            }),
                    ),
            )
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
                                    .w(px(280.))
                                    .flex_none()
                                    .h_full()
                                    .border_r_1()
                                    .border_color(border)
                                    .child(self.region(Region::Tree, cx)),
                            )
                            .child(
                                div()
                                    .w(px(380.))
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

fn open_dialog(window: &mut Window, cx: &mut App) {
    let name = cx.new(|cx| InputState::new(window, cx).placeholder("Shipping contracts"));
    let first = Cell::new(true);
    window.open_dialog(cx, move |dialog, window, cx| {
        if first.replace(false) {
            name.focus_handle(cx).focus(window, cx);
        }
        dialog
            .title("New context")
            .w(px(420.))
            .child(
                v_flex()
                    .gap_2()
                    .child(div().text_sm().font_medium().child("Name"))
                    .child(Input::new(&name).aria_label("Name")),
            )
            .footer(
                DialogFooter::new()
                    .child(
                        DialogClose::new().child(Button::new("cancel").outline().label("Cancel")),
                    )
                    .child(
                        DialogAction::new().child(
                            Button::new("create")
                                .primary()
                                .label("Create")
                                .disabled(name.read(cx).value().trim().is_empty()),
                        ),
                    ),
            )
    });
}
