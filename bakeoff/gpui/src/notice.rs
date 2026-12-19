//! What a region shows in place of its content.

use gpui_kit::component::{
    ActiveTheme as _, Icon, IconName, Sizable as _,
    empty::{Empty, EmptyDescription, EmptyHeader, EmptyMedia, EmptyTitle},
};
use gpui_kit::{
    App, InteractiveElement as _, IntoElement, ParentElement as _, Role,
    StatefulInteractiveElement as _, Styled as _, div,
};

/// Says that a region has nothing in it.
pub fn nothing(title: &'static str, description: &'static str) -> impl IntoElement {
    notice("nothing", Role::Status, title, description).child(body(
        IconName::Inbox,
        title,
        description,
    ))
}

/// Says that the service refused a region's content.
pub fn refusal(title: &'static str, description: &'static str, cx: &App) -> impl IntoElement {
    notice("refusal", Role::Alert, title, description)
        .text_color(cx.theme().danger)
        .child(body(IconName::TriangleAlert, title, description))
}

fn notice(
    id: &'static str,
    role: Role,
    title: &'static str,
    description: &'static str,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    div()
        .id(id)
        .role(role)
        .aria_label(title)
        .aria_description(description)
        .flex()
        .size_full()
        .p_4()
}

fn body(icon: IconName, title: &'static str, description: &'static str) -> Empty {
    Empty::new().header(
        EmptyHeader::new()
            .media(EmptyMedia::new().child(Icon::new(icon).large()))
            .title(EmptyTitle::new().child(title))
            .description(EmptyDescription::new().child(description)),
    )
}
