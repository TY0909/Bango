//! Dialogs over the whole window: settings and about.

use nsh_core::prelude::*;

use super::AppState;
use crate::{screens, ui};

/// The settings dialog: an infrequent, medium form, so it floats over the
/// content instead of taking a page of its own.
pub(super) fn settings_dialog(state: AppState) -> impl IntoElement {
    let chrome = state.chrome();
    when(
        move || chrome.settings_open(),
        move || screens::settings::dialog(state),
    )
}

/// The about dialog, shown over the whole window.
pub(super) fn about_dialog(state: AppState) -> impl IntoElement {
    let chrome = state.chrome();
    when(
        move || chrome.about_open(),
        move || {
            ui::dialog("关于 Bango")
                .description("轻量的开源追番与 BitTorrent 自动下载工具，所有数据保存在本机。")
                .content(
                    view()
                        .flex_col()
                        .gap_1()
                        .child(
                            ui::text(concat!("版本 ", env!("CARGO_PKG_VERSION")))
                                .tone(ui::TextTone::Muted),
                        )
                        .child(ui::text("基于 Native Shell 0.9").tone(ui::TextTone::Muted)),
                )
                .footer(
                    ui::button("关闭")
                        .variant(ui::ButtonVariant::Secondary)
                        .on_press(move || chrome.set_about_open(false)),
                )
                .on_cancel(move || chrome.set_about_open(false))
        },
    )
}
