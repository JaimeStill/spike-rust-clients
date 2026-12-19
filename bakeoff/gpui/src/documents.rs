//! The list of documents, which builds only the rows in view.

use gpui_kit::base::actions::{
    SelectDown, SelectFirst, SelectLast, SelectPageDown, SelectPageUp, SelectUp,
};
use gpui_kit::component::{
    ActiveTheme as _, Colorize as _, IndexPath, StyledExt as _, h_flex,
    list::{List, ListDelegate, ListItem, ListState},
};
use gpui_kit::{
    App, AppContext as _, Context, Entity, FocusHandle, Focusable, Hsla, InteractiveElement as _,
    IntoElement, KeyBinding, ParentElement as _, Pixels, Render, Role, ScrollStrategy,
    SharedString, StatefulInteractiveElement as _, Styled as _, Window, div,
    prelude::FluentBuilder as _, px,
};

use crate::{
    fixture::{self, Document, Screen, Status},
    notice,
};

const KEYS: &str = "Documents > List";

/// The height of each row.
pub const ROW_HEIGHT: Pixels = px(32.);

/// Binds the keys the framework's list leaves unbound.
pub fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("home", SelectFirst, Some(KEYS)),
        KeyBinding::new("end", SelectLast, Some(KEYS)),
        KeyBinding::new("pageup", SelectPageUp, Some(KEYS)),
        KeyBinding::new("pagedown", SelectPageDown, Some(KEYS)),
    ]);
}

/// What the framework's list asks for each row.
pub struct Rows {
    count: usize,
    selected: Option<IndexPath>,
    built: usize,
    focus: Option<FocusHandle>,
}

impl ListDelegate for Rows {
    type Item = ListItem;

    fn items_count(&self, _: usize, _: &App) -> usize {
        self.count
    }

    fn render_item(
        &mut self,
        index: IndexPath,
        window: &mut Window,
        cx: &mut Context<ListState<Self>>,
    ) -> Option<ListItem> {
        self.built += 1;
        let selected = self.selected == Some(index);
        let focused = self
            .focus
            .as_ref()
            .is_some_and(|focus| focus.is_focused(window));
        Some(row(index.row, selected, focused, cx))
    }

    fn item_accessibility_label(&self, index: IndexPath, _: &App) -> Option<SharedString> {
        let document = Document::at(index.row);
        Some(
            format!(
                "{}, {} KB, {}",
                document.name,
                document.kilobytes,
                document.status.name()
            )
            .into(),
        )
    }

    fn set_selected_index(
        &mut self,
        index: Option<IndexPath>,
        _: &mut Window,
        _: &mut Context<ListState<Self>>,
    ) {
        self.selected = index;
    }
}

/// The list of documents.
pub struct Documents {
    screen: Screen,
    list: Entity<ListState<Rows>>,
    focus: FocusHandle,
}

impl Documents {
    /// Builds the list a screen shows.
    pub fn new(screen: Screen, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let count = match screen {
            Screen::Empty | Screen::Error => 0,
            _ => fixture::ROWS,
        };
        let list = cx.new(|cx| {
            let rows = Rows {
                count,
                selected: None,
                built: 0,
                focus: None,
            };
            ListState::new(rows, window, cx)
        });
        let focus = list.focus_handle(cx).tab_stop(true);
        list.update(cx, |list, _| {
            list.delegate_mut().focus = Some(focus.clone())
        });
        cx.observe_window_bounds(window, |this, window, cx| {
            if let Some(row) = this.selected(cx) {
                this.select(row, window, cx);
            }
        })
        .detach();
        let mut documents = Self {
            screen,
            list,
            focus,
        };
        if count > 0 {
            let row = if screen == Screen::ListEnd {
                count - 1
            } else {
                0
            };
            documents.select(row, window, cx);
        }
        documents
    }

    /// The position of the selected row.
    pub fn selected(&self, cx: &App) -> Option<usize> {
        Some(self.list.read(cx).selected_index()?.row)
    }

    /// How many rows were built since the last call.
    pub fn take_built(&self, cx: &mut App) -> usize {
        self.list
            .update(cx, |list, _| std::mem::take(&mut list.delegate_mut().built))
    }

    /// Scrolls by a distance, as a wheel does.
    pub fn scroll_by(&self, distance: Pixels, cx: &mut App) {
        self.list.update(cx, |list, cx| {
            let handle = list.scroll_handle().base_handle();
            let mut offset = handle.offset();
            offset.y = (offset.y - distance).max(-handle.max_offset().y);
            handle.set_offset(offset);
            cx.notify();
        });
    }

    fn select(&mut self, row: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.list.update(cx, |list, cx| {
            let index = IndexPath::default().row(row);
            list.set_selected_index(Some(index), window, cx);
            list.scroll_to_item(index, ScrollStrategy::Nearest, window, cx);
        });
    }

    fn step(&mut self, distance: isize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(last) = self.list.read(cx).delegate().count.checked_sub(1) else {
            return;
        };
        let row = self.selected(cx).unwrap_or(0);
        self.select(row.saturating_add_signed(distance).min(last), window, cx);
    }

    fn page(&self, cx: &App) -> isize {
        let height = self
            .list
            .read(cx)
            .scroll_handle()
            .base_handle()
            .bounds()
            .size
            .height;
        ((height / ROW_HEIGHT) as isize - 1).max(1)
    }

    /// Keeps the selection from wrapping past the first row, as the framework's list does.
    fn on_up(&mut self, _: &SelectUp, window: &mut Window, cx: &mut Context<Self>) {
        cx.stop_propagation();
        self.step(-1, window, cx);
    }

    /// Keeps the selection from wrapping past the last row, as the framework's list does.
    fn on_down(&mut self, _: &SelectDown, window: &mut Window, cx: &mut Context<Self>) {
        cx.stop_propagation();
        self.step(1, window, cx);
    }

    fn on_first(&mut self, _: &SelectFirst, window: &mut Window, cx: &mut Context<Self>) {
        self.step(isize::MIN, window, cx);
    }

    fn on_last(&mut self, _: &SelectLast, window: &mut Window, cx: &mut Context<Self>) {
        self.step(isize::MAX, window, cx);
    }

    fn on_page_up(&mut self, _: &SelectPageUp, window: &mut Window, cx: &mut Context<Self>) {
        self.step(-self.page(cx), window, cx);
    }

    fn on_page_down(&mut self, _: &SelectPageDown, window: &mut Window, cx: &mut Context<Self>) {
        self.step(self.page(cx), window, cx);
    }
}

impl Focusable for Documents {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Documents {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("documents")
            .role(Role::Group)
            .aria_label("Documents")
            .key_context("Documents")
            .size_full()
            .capture_action(cx.listener(Self::on_up))
            .capture_action(cx.listener(Self::on_down))
            .on_action(cx.listener(Self::on_first))
            .on_action(cx.listener(Self::on_last))
            .on_action(cx.listener(Self::on_page_up))
            .on_action(cx.listener(Self::on_page_down))
            .map(|this| match self.screen {
                Screen::Empty => this.child(notice::nothing(
                    "No documents",
                    "Documents in this context show here.",
                )),
                Screen::Error => this.child(notice::refusal(cx)),
                _ => this.child(List::new(&self.list).p_1()),
            })
    }
}

fn row(index: usize, selected: bool, focused: bool, cx: &App) -> ListItem {
    let document = Document::at(index);
    let theme = cx.theme();
    ListItem::new(index)
        .h(ROW_HEIGHT)
        .py_0()
        .px_2()
        .text_sm()
        .rounded(theme.radius)
        .border_1()
        .border_color(if selected && focused {
            theme.ring
        } else {
            theme.transparent
        })
        .child(
            h_flex()
                .gap_3()
                .child(div().flex_1().min_w_0().truncate().child(document.name))
                .child(
                    div()
                        .flex_none()
                        .text_color(if selected {
                            theme.foreground
                        } else {
                            theme.muted_foreground
                        })
                        .child(format!("{} KB", document.kilobytes)),
                )
                .child(
                    div()
                        .flex_none()
                        .w(px(56.))
                        .font_medium()
                        .text_color(status_color(document.status, cx))
                        .child(document.status.name()),
                ),
        )
        .when(selected, |this| {
            this.child(
                div()
                    .absolute()
                    .left(px(-8.))
                    .top_1()
                    .bottom_1()
                    .w(px(3.))
                    .rounded_full()
                    .bg(cx.theme().list_active_border),
            )
        })
}

fn status_color(status: Status, cx: &App) -> Hsla {
    let theme = cx.theme();
    let color = match status {
        Status::Ready => theme.success,
        Status::Running => theme.info,
        Status::Failed => theme.danger,
    };
    color.mix_oklab(theme.foreground, 0.6)
}
