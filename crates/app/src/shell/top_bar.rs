//! The home page's top bar and the downloads trigger every page shows.

use nsh_core::prelude::*;

use super::AppState;
use crate::ui;

/// The downloads-center button with an unobtrusive status dot while tasks are active.
pub fn downloads_trigger(state: AppState) -> impl IntoElement {
    let chrome = state.chrome();
    view()
        .relative()
        .child(
            ui::icon_button(ui::IconName::Download, "下载中心")
                .tooltip("下载中心")
                .on_press(move || chrome.set_sheet_open(true)),
        )
        .child(dynamic(move || {
            if state.downloads().active_count() == 0 {
                return view().into_element();
            }
            ui::status_dot().into_element()
        }))
}

/// The app's own top bar: subscriptions, search, downloads and settings.
pub(super) fn top_bar(state: AppState) -> impl IntoElement {
    let nav = state.nav();
    let chrome = state.chrome();
    ui::toolbar()
        .child(
            view().flex_1().flex_row().items_center().child(
                ui::button("我的订阅")
                    .variant(ui::ButtonVariant::Ghost)
                    .leading_icon(ui::IconName::List)
                    .on_press(move || nav.open_subscriptions()),
            ),
        )
        .child(
            view()
                .w_80()
                .flex_shrink(0.0)
                .child(crate::components::search_box::search_box(state)),
        )
        .child(
            view()
                .flex_1()
                .flex_row()
                .items_center()
                .justify_end()
                .gap_2()
                .child(downloads_trigger(state))
                .child(
                    ui::icon_button(ui::IconName::Settings, "设置")
                        .tooltip("设置")
                        .on_press(move || chrome.set_settings_open(true)),
                ),
        )
}
