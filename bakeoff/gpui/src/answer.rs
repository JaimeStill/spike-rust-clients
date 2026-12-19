//! The answer, rendered while it streams, and the text field below it.

use std::time::Duration;

use gpui_kit::component::{
    ActiveTheme as _, IconName,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::{InputEvent, Textarea, TextareaState},
    message_scroller::{MessageScroller, MessageScrollerState},
    text::{TextView, TextViewState, TextViewStyle},
    v_flex,
};
use gpui_kit::{
    AnyElement, App, AppContext as _, AsyncApp, Context, Entity, FocusHandle, Focusable,
    InteractiveElement as _, IntoElement, KeyBinding, ParentElement as _, Render, Role,
    SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled as _, Task, WeakEntity,
    Window, actions, div,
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

/// How `live` streams.
#[derive(Clone, Copy, Debug, Default)]
pub struct Live {
    /// How long it rests where `streaming` stops.
    pub hold: Duration,
    /// How many whole answers stand before the stream.
    pub earlier: usize,
    /// Whether each of those is a message of its own, and not the start of the one that streams.
    pub split: bool,
}

/// The answer and its text field.
pub struct Answer {
    screen: Screen,
    earlier: Vec<Entity<TextViewState>>,
    text: Entity<TextViewState>,
    sent: Vec<SharedString>,
    scroller: Entity<MessageScrollerState>,
    field: Entity<TextareaState>,
    _stream: Task<()>,
}

impl Answer {
    /// Builds the answer a screen shows, and starts its stream if it has one,
    /// as `live` says.
    pub fn new(screen: Screen, live: Live, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let shown = match screen {
            Screen::Streaming => fixture::ANSWER.chars().take(fixture::STREAMING).collect(),
            Screen::Live if !live.split => fixture::ANSWER.repeat(live.earlier),
            Screen::Live | Screen::Empty | Screen::Error => String::new(),
            _ => fixture::ANSWER.to_owned(),
        };
        let text = cx.new(|cx| TextViewState::markdown(&shown, cx));
        let separate = if live.split { live.earlier } else { 0 };
        let earlier: Vec<_> = (0..separate)
            .map(|_| cx.new(|cx| TextViewState::markdown(fixture::ANSWER, cx)))
            .collect();
        let scroller = cx.new(|cx| MessageScrollerState::new(separate + 1, cx));
        cx.observe(&text, move |this, _, cx| {
            this.scroller.update(cx, |scroller, cx| {
                scroller.remeasure_items(separate..separate + 1, cx);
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
            cx.spawn(async move |this, cx| stream(this, live.hold, cx).await)
        } else {
            Task::ready(())
        };
        Self {
            screen,
            earlier,
            text,
            sent: Vec::new(),
            scroller,
            field,
            _stream: stream,
        }
    }

    /// The text field's content.
    pub fn draft(&self, cx: &App) -> SharedString {
        self.field.read(cx).value()
    }

    /// The part of the answer that is selected, as plain text.
    pub fn selection(&self, cx: &App) -> String {
        self.text.read(cx).selected_text()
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
        let mut texts = self.earlier.clone();
        texts.push(self.text.clone());
        let sent = self.sent.clone();
        MessageScroller::new(
            "messages",
            self.scroller.clone(),
            move |index, _, cx| match texts.get(index) {
                None => match sent.get(index - texts.len()) {
                    Some(message) => question(message.clone(), cx),
                    None => div().into_any_element(),
                },
                Some(text) => TextView::new(text)
                    .text_sm()
                    .style(TextViewStyle::default().table_head(
                        StyleRefinement::default().text_color(cx.theme().muted_foreground),
                    ))
                    .on_link_click(|target, _, _, _| println!("{target}"))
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
            Screen::Error => notice::refusal(cx).into_any_element(),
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

async fn stream(this: WeakEntity<Answer>, hold: Duration, cx: &mut AsyncApp) {
    let mut arrived = 0;
    for chunk in fixture::chunks() {
        let held = arrived < fixture::STREAMING && arrived + fixture::CHUNK >= fixture::STREAMING;
        let delay = if held {
            CHUNK_DELAY + hold
        } else {
            CHUNK_DELAY
        };
        cx.background_executor().timer(delay).await;
        let pushed = this.update(cx, |this, cx| {
            this.text.update(cx, |text, cx| text.push_str(&chunk, cx));
        });
        if pushed.is_err() {
            break;
        }
        arrived += fixture::CHUNK;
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
