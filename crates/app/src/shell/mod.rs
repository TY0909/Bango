//! The app shell: the window's content, its navigation stack and the state
//! every screen reads.
//!
//! The shell composes screens and owns app-wide state; it holds no page
//! logic. Screens read [`AppState`] through its methods and never touch the
//! signals inside it.

use bango_core::BangumiId;
use nsh_base::{nav_page, nav_stack, theme};
use nsh_core::prelude::*;

use crate::{screens, ui};

mod dialogs;
mod downloads_sheet;
mod import;
mod state;
mod top_bar;

pub use import::{import_args, import_file, import_url, quit_app, show_main_window};
pub use state::{AppState, UpdateStatus};
pub use top_bar::downloads_trigger;

use dialogs::{about_dialog, settings_dialog};
use downloads_sheet::downloads_sheet;
use top_bar::top_bar;

/// The window's content: the top bar above the navigation stack.
pub fn shell(state: AppState) -> impl IntoElement {
    view()
        .size_full()
        .flex_col()
        .bg(move || theme().background)
        .text_color(move || theme().foreground)
        .child(when(
            move || state.is_home(),
            move || {
                view()
                    .flex_col()
                    .child(top_bar(state))
                    .child(ui::separator())
            },
        ))
        .child(
            nav_stack()
                .flex_1()
                .w_full()
                .child(
                    nav_page()
                        .key("home")
                        .title("新番")
                        .header_visible(false)
                        .child(screens::home::page(state)),
                )
                .child(when(
                    move || state.subscriptions_open(),
                    move || {
                        nav_page()
                            .key("subscriptions")
                            .title("我的订阅")
                            .header_visible(false)
                            .on_dismiss(move || state.close_subscriptions())
                            .child(screens::subscriptions::page(state))
                    },
                ))
                .child(when(
                    move || state.gallery_open(),
                    move || {
                        nav_page()
                            .key("gallery")
                            .title("设计系统")
                            .header_visible(false)
                            .on_dismiss(move || state.close_gallery())
                            .child(screens::gallery::page(state))
                    },
                ))
                .child(when(
                    move || state.search().is_some(),
                    move || {
                        nav_page()
                            .key("search")
                            .title("搜索")
                            .header_visible(false)
                            .on_dismiss(move || state.close_search())
                            .child(screens::search::page(state))
                    },
                ))
                .child(when(
                    move || state.subscription_downloads_open(),
                    move || {
                        let key = state
                            .subscription_downloads()
                            .map(|subscription| {
                                format!(
                                    "downloads-{}-{}",
                                    subscription.bangumi_id.get(),
                                    subscription.group_id.get()
                                )
                            })
                            .unwrap_or_else(|| "downloads".to_owned());
                        nav_page()
                            .key(key)
                            .title("已下载")
                            .header_visible(false)
                            .on_dismiss(move || state.close_subscription_downloads())
                            .child(screens::subscription_downloads::page(state))
                    },
                ))
                .child(when(
                    move || state.detail().is_some(),
                    move || {
                        let id = state.detail().unwrap_or(BangumiId::new(0));
                        nav_page()
                            .key(format!("detail-{}", id.get()))
                            .title("详情")
                            .header_visible(false)
                            .on_dismiss(move || state.close_detail())
                            .child(screens::detail::page(state, id))
                    },
                )),
        )
        .child(settings_dialog(state))
        .child(about_dialog(state))
        .child(screens::subscription_dialogs::unsubscribe_dialog(state))
        .child(screens::subscription_dialogs::auto_download_dialog(state))
        .child(downloads_sheet(state))
        .child(
            view()
                .absolute()
                .bottom_4()
                .left_0()
                .right_0()
                .items_center()
                .child(state.toasts().host()),
        )
}
