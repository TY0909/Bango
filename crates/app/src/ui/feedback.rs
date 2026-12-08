//! Empty and loading states: the two states every list needs.

use nsh_base::theme;
use nsh_core::prelude::*;

use crate::ui::{
    icon::{IconName, IconTone, icon},
    progress_live,
};

/// A quiet block for an empty list: an icon, a title and an explanation.
pub fn empty_state(
    name: IconName,
    title: impl Into<SharedString>,
    detail: impl Into<SharedString>,
) -> impl IntoElement {
    view()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_3()
        .p_8()
        .child(icon(name).tone(IconTone::Muted))
        .child(
            text(title.into())
                .text_sm()
                .text_color(move || theme().foreground),
        )
        .child(
            text(detail.into())
                .text_xs()
                .text_color(move || theme().muted_foreground),
        )
}

/// Work in progress: a label and an indeterminate progress bar.
pub fn loading_state(label: impl Into<SharedString>) -> impl IntoElement {
    view()
        .flex_col()
        .gap_3()
        .p_8()
        .items_center()
        .justify_center()
        .child(
            text(label.into())
                .text_xs()
                .text_color(move || theme().muted_foreground),
        )
        .child(progress_live(|| 0.0, "载入中").indeterminate_when(|| true))
}
