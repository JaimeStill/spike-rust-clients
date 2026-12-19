//! The answer, rendered while it streams, and the text field below it.

use std::time::Duration;

use gpui_kit::component::{
    ActiveTheme as _, IconName, WindowExt as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::{InputEvent, Textarea, TextareaState},
    message_scroller::{MessageScroller, MessageScrollerState},
    text::{TextView, TextViewState},
    v_flex,
};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, FocusHandle, Focusable,
    InteractiveElement as _, IntoElement, KeyBinding, ParentElement as _, Render, Role,
    SharedString, StatefulInteractiveElement as _, Styled as _, Task, Window, actions, div,
};

use crate::{
    fixture::{self, Screen},
    notice,
};

const CHUNK_DELAY: Duration = Duration::from_millis(16);
const KEYS: &str = "Composer > Input";

actions!(
    answer,
    [
        /// Moves focus past the text field.
        LeaveForward,
        /// Moves focus before the text field.
        LeaveBack
    ]
);

/// Binds Tab to leave the text field, where the framework indents the line.
pub fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("tab", LeaveForward, Some(KEYS)),
        KeyBinding::new("shift-tab", LeaveBack, Some(KEYS)),
    ]);
}

/// The answer and its text field.
pub struct Answer {
    screen: Screen,
    text: Entity<TextViewState>,
    sent: Vec<SharedString>,
    scroller: Entity<MessageScrollerState>,
    field: Entity<TextareaState>,
    _stream: Task<()>,
}

impl Answer {
    /// Builds the answer a screen shows, and starts its stream if it has one.
    pub fn new(screen: Screen, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut chunks = fixture::chunks();
        let shown = match screen {
            Screen::Streaming => chunks.drain(..chunks.len() / 2).collect(),
            Screen::Live | Screen::Empty | Screen::Error => String::new(),
            _ => fixture::ANSWER.to_owned(),
        };
        let text = cx.new(|cx| TextViewState::markdown(&shown, cx));
        let scroller = cx.new(|cx| MessageScrollerState::new(1, cx));
        cx.observe(&text, |this, _, cx| {
            this.scroller.update(cx, |scroller, cx| {
                scroller.remeasure_items(0..1, cx);
            });
        })
        .detach();
        cx.observe(&scroller, |_, _, cx| cx.notify()).detach();

        let field = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(2, 6)
                .submit_on_enter(true)
                .placeholder("Ask about these documents")
        });
        cx.subscribe_in(&field, window, |this, _, event, window, cx| {
            if let InputEvent::PressEnter {
                secondary: false,
                shift: false,
            } = event
            {
                this.send(window, cx);
            }
        })
        .detach();

        let stream = if screen == Screen::Live {
            cx.spawn(async move |this, cx| {
                for chunk in chunks {
                    cx.background_executor().timer(CHUNK_DELAY).await;
                    let pushed = this.update(cx, |this, cx| {
                        this.text.update(cx, |text, cx| text.push_str(&chunk, cx));
                    });
                    if pushed.is_err() {
                        break;
                    }
                }
            })
        } else {
            Task::ready(())
        };
        Self {
            screen,
            text,
            sent: Vec::new(),
            scroller,
            field,
            _stream: stream,
        }
    }

    /// The messages sent so far.
    pub fn sent(&self) -> &[SharedString] {
        &self.sent
    }

    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let message = self.field.read(cx).value();
        if message.trim().is_empty() {
            return;
        }
        self.sent.push(message);
        self.field
            .update(cx, |field, cx| field.set_value("", window, cx));
        self.scroller.update(cx, |scroller, cx| {
            scroller.append(1, cx);
            scroller.scroll_to_end(cx);
        });
        cx.notify();
    }

    fn messages(&self, cx: &mut Context<Self>) -> AnyElement {
        let text = self.text.clone();
        let sent = self.sent.clone();
        MessageScroller::new(
            "messages",
            self.scroller.clone(),
            move |index, _, cx| match index.checked_sub(1).and_then(|index| sent.get(index)) {
                Some(message) => question(message.clone(), cx),
                None => TextView::new(&text)
                    .text_sm()
                    .on_link_click(|target, _, window, cx| {
                        window.push_notification(format!("Open {target}"), cx);
                    })
                    .into_any_element(),
            },
        )
        .with_bottom_fade(cx.theme().background)
        .into_any_element()
    }
}

impl Focusable for Answer {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.field.focus_handle(cx)
    }
}

impl Render for Answer {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = match self.screen {
            Screen::Empty => notice::nothing(
                "No answer yet",
                "Ask a question, and the answer shows here.",
            )
            .into_any_element(),
            Screen::Error => notice::refusal(
                "The question was refused",
                "You can't ask about this context. Ask its owner for access.",
                cx,
            )
            .into_any_element(),
            _ => self.messages(cx),
        };
        v_flex()
            .id("answer")
            .role(Role::Group)
            .aria_label("Answer")
            .size_full()
            .child(div().flex_1().min_h_0().w_full().child(content))
            .child(
                h_flex()
                    .key_context("Composer")
                    .on_action(|_: &LeaveForward, window, cx| window.focus_next(cx))
                    .on_action(|_: &LeaveBack, window, cx| window.focus_prev(cx))
                    .flex_none()
                    .w_full()
                    .items_end()
                    .gap_2()
                    .p_3()
                    .border_t_1()
                    .border_color(cx.theme().border)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(Textarea::new(&self.field).aria_label("Question")),
                    )
                    .child(
                        Button::new("send")
                            .primary()
                            .icon(IconName::ArrowUp)
                            .accessibility_label("Send")
                            .tooltip("Send")
                            .on_click(cx.listener(|this, _, window, cx| this.send(window, cx))),
                    ),
            )
    }
}

fn question(message: SharedString, cx: &App) -> AnyElement {
    div()
        .flex()
        .justify_end()
        .child(
            div()
                .id("question")
                .role(Role::Note)
                .aria_label(message.clone())
                .max_w_full()
                .px_3()
                .py_2()
                .text_sm()
                .rounded(cx.theme().radius_lg)
                .bg(cx.theme().muted)
                .child(message),
        )
        .into_any_element()
}
