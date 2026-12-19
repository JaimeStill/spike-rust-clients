//! What a region shows in place of its content.

use gpui_kit::component::{
    ActiveTheme as _, Icon, IconName, Sizable as _,
    empty::{Empty, EmptyDescription, EmptyHeader, EmptyMedia, EmptyTitle},
};
use gpui_kit::{
    App, Div, InteractiveElement as _, IntoElement, ParentElement as _, Role, Stateful,
    StatefulInteractiveElement as _, Styled as _, div,
};

use crate::fixture::REFUSAL;

/// Says that a region has nothing in it.
pub fn nothing(title: &'static str, description: &'static str) -> impl IntoElement {
    notice("nothing", Role::Status, title, description).child(body(
        IconName::Inbox,
        title,
        description,
    ))
}

/// Says that the service refused a region's content.
pub fn refusal(cx: &App) -> impl IntoElement {
    let color = cx.theme().danger;
    notice("refusal", Role::Alert, "Refused", REFUSAL).child(body(
        Icon::new(IconName::TriangleAlert).text_color(color),
        "Refused",
        REFUSAL,
    ))
}

fn notice(
    id: &'static str,
    role: Role,
    title: &'static str,
    description: &'static str,
) -> Stateful<Div> {
    div()
        .id(id)
        .role(role)
        .aria_label(title)
        .aria_description(description)
        .flex()
        .size_full()
        .p_4()
}

fn body(icon: impl Into<Icon>, title: &'static str, description: &'static str) -> Empty {
    Empty::new().header(
        EmptyHeader::new()
            .media(EmptyMedia::new().child(icon.into().large()))
            .title(EmptyTitle::new().child(title))
            .description(EmptyDescription::new().child(description)),
    )
}
