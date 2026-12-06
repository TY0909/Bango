//! Avatar: a name's initials on a quiet circle.

use nsh_base::theme;
use nsh_core::element::{Accessible, FontWeight};
use nsh_core::geometry::px;
use nsh_core::prelude::*;

use crate::ui::{icon::IconTone, tokens};

/// An avatar showing the first character of `name`.
pub fn avatar(name: impl Into<SharedString>) -> impl IntoElement {
    let name = name.into();
    let initial = name
        .chars()
        .next()
        .map(|first| first.to_string())
        .unwrap_or_default();
    view()
        .size(px(tokens::avatar_size()))
        .flex_shrink(0.0)
        .rounded_full()
        .items_center()
        .justify_center()
        .bg(move || theme().muted)
        .child(
            text(initial)
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || theme().muted_foreground),
        )
        .label(name)
}

/// An icon on that circle, for a group or an account that has no name yet.
pub fn avatar_icon() -> impl IntoElement {
    view()
        .size(px(tokens::avatar_size()))
        .flex_shrink(0.0)
        .rounded_full()
        .items_center()
        .justify_center()
        .bg(move || theme().muted)
        .child(
            crate::ui::icon(crate::ui::IconName::List)
                .size(crate::ui::IconSize::Sm)
                .tone(IconTone::Muted),
        )
}
