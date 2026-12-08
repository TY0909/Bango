//! The home page's top bar and the downloads trigger every page shows.

use nsh_base::theme;
use nsh_core::geometry::px;
use nsh_core::prelude::*;

use super::AppState;
use crate::ui;

/// The downloads-center button with an overlaid active-task count badge so
/// appearing or changing counts never shift adjacent top-bar controls.
pub fn downloads_trigger(state: AppState) -> impl IntoElement {
    view()
        .relative()
        .child(
            ui::icon_button(ui::IconName::Download, "下载中心")
                .tooltip("下载中心")
                .on_press(move || state.set_sheet_open(true)),
        )
        .child(dynamic(move || {
            let count = state.downloads().active_count();
            if count == 0 {
                return view().into_element();
            }
            view()
                .absolute()
                .top_0()
                .right_0()
                .pointer_events(PointerEvents::None)
                .rounded_full()
                .px_1()
                .bg(move || theme().primary)
                .child(
                    text(count.to_string())
                        .text_xs()
                        .text_color(move || theme().primary_foreground),
                )
                .into_element()
        }))
}

/// The app's own top bar: subscriptions, search, downloads and settings.
pub(super) fn top_bar(state: AppState) -> impl IntoElement {
    view()
        .w_full()
        .min_h(px(ui::tokens::topbar_min()))
        .px_4()
        .py_2()
        .flex_row()
        .items_center()
        .gap_3()
        .child(
            view().flex_1().flex_row().items_center().child(
                ui::button("我的订阅")
                    .variant(ui::ButtonVariant::Ghost)
                    .leading_icon(ui::IconName::List)
                    .on_press(move || state.open_subscriptions()),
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
                        .on_press(move || state.set_settings_open(true)),
                ),
        )
}
