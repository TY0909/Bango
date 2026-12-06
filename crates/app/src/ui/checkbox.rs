//! Checkbox: a labeled on / off box, wrapped from `nsh_base`.

use nsh_base::theme;
use nsh_core::geometry::px;
use nsh_core::prelude::*;

use crate::ui::{
    icon::{IconName, IconSize, IconTone, icon},
    tokens,
};

/// A labeled checkbox. The owner passes the value and receives the
/// requested one, so the checkbox never keeps a second copy of it.
pub fn checkbox(
    checked: impl Fn() -> bool + Copy + 'static,
    label: impl Into<SharedString>,
    on_change: impl Fn(bool) + 'static,
) -> impl IntoElement {
    nsh_base::checkbox()
        .checked(checked)
        .flex_row()
        .items_center()
        .gap_2()
        .focus_visible(tokens::focus_ring)
        .disabled_style(|style| style.opacity(0.45))
        .indicator_style(|style| {
            style
                .size(px(tokens::checkbox_size()))
                .rounded(tokens::radius_checkbox())
                .items_center()
                .justify_center()
                .border_1()
                .border_color(move || theme().border)
                .bg(move || theme().background)
                .checked(|style| {
                    style
                        .bg(move || theme().primary)
                        .border_color(move || theme().primary)
                })
        })
        .indicator(when(checked, || {
            icon(IconName::Check)
                .size(IconSize::Sm)
                .tone(IconTone::OnPrimary)
        }))
        .on_change(move |next: &bool| on_change(*next))
        .child(
            text(label.into())
                .text_sm()
                .text_color(move || theme().foreground),
        )
}
