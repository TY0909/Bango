//! The card a failed request leaves in place of its content.

use nsh_base::theme;
use nsh_core::element::FontWeight;
use nsh_core::prelude::*;

use crate::ui;

/// A card saying what failed, with a retry action.
pub fn error_card(
    message: impl Fn() -> String + 'static,
    on_retry: impl Fn() + 'static,
) -> impl IntoElement {
    ui::card()
        .gap(12.0)
        .child(
            view()
                .flex_col()
                .gap_1()
                .child(text("载入失败").text_sm().font_weight(FontWeight::SEMIBOLD))
                .child(
                    text(message)
                        .text_xs()
                        .text_color(move || theme().muted_foreground),
                ),
        )
        .child(
            ui::button("重试")
                .variant(ui::ButtonVariant::Outline)
                .on_press(on_retry),
        )
}
