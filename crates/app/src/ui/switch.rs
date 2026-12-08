//! Switch: on / off, wrapped from `nsh_base`'s element.

use nsh_base::theme;
use nsh_core::geometry::px;
use nsh_core::prelude::*;

use crate::ui::tokens;

/// A labeled on / off switch. The owner passes the value and receives the
/// requested one, so the switch never keeps a second copy of it.
pub fn switch(
    checked: impl Fn() -> bool + Copy + 'static,
    label: impl Into<SharedString>,
    on_change: impl Fn(bool) + 'static,
) -> impl IntoElement {
    let (width, height, thumb, pad) = (
        tokens::switch_width(),
        tokens::switch_height(),
        tokens::switch_thumb(),
        tokens::switch_pad(),
    );
    nsh_base::switch()
        .checked(checked)
        .accessibility_label(label.into())
        .flex_row()
        .items_center()
        .gap_2()
        .focus_visible(tokens::focus_ring)
        .disabled_style(|style| style.opacity(0.45))
        .track_style(move |style| {
            style
                .w(px(width))
                .h(px(height))
                .p(px(pad))
                .rounded_full()
                .flex_row()
                .items_center()
                .bg(move || theme().muted)
                .transition_colors()
                .duration(tokens::motion_fast())
                .ease_out()
                .checked(|style| style.bg(move || theme().primary))
        })
        .thumb_style(move |style| {
            style
                .size(px(thumb))
                .rounded_full()
                .bg(move || theme().background)
                .transition()
                .duration(tokens::motion_fast())
                .ease_out()
                .checked(move |style| style.translate_x(px(width - thumb - pad * 2.0)))
        })
        .on_change(move |next: &bool| on_change(*next))
}
