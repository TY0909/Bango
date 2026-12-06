//! Tooltip: the hint a control shows on hover or keyboard focus.

use nsh_base::theme;
use nsh_core::prelude::*;

use crate::ui::tokens;

/// A tooltip bubble saying `text`, to pass to an element's `.tooltip(..)`.
pub fn tooltip(label: impl Into<SharedString>) -> impl IntoElement {
    nsh_base::tooltip().child(
        view()
            .px_2()
            .py_1()
            .rounded(tokens::radius())
            .border_1()
            .border_color(move || theme().border)
            .bg(move || theme().popover)
            .child(
                text(label.into())
                    .text_xs()
                    .text_color(move || theme().popover_foreground),
            ),
    )
}
