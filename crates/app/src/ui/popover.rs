//! Popover: a panel anchored to its trigger.

use nsh_base::theme;
use nsh_core::prelude::*;

use crate::ui::tokens;

/// A popover showing `content` next to `trigger`. The element owns the open
/// state (Escape and presses outside close it); the app only draws.
pub fn popover(trigger: impl IntoElement, content: impl IntoElement) -> impl IntoElement {
    nsh_base::popover()
        .trigger(trigger)
        .popup_style(move |s| {
            s.p_3()
                .rounded(tokens::radius_card())
                .border_1()
                .border_color(theme().border)
                .bg(theme().popover)
                .text_color(theme().popover_foreground)
                .shadow_md()
        })
        .child(content)
}
