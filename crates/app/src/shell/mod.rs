//! The app shell: the window's content, its navigation stack and the state
//! every screen reads.
//!
//! The shell composes screens and owns app-wide state; it holds no page
//! logic. Screens read [`AppState`] through its methods and never touch the
//! signals inside it.

use nsh_base::{nav_page, nav_stack, theme};
use nsh_core::prelude::*;

use crate::{screens, ui};

mod dialogs;
mod downloads_sheet;
mod hero;
mod import;
mod state;
mod top_bar;
mod tray;

pub use hero::{
    BangumiPreview, HeroDirection, HeroFlight, HeroOrigin, HeroRect, compute_detail_poster_rect,
};
pub use import::{import_args, import_file, import_url, quit_app, show_main_window};
pub use state::{AppState, Route, UpdateStatus};
pub use top_bar::downloads_trigger;
pub use tray::setup_tray;

use dialogs::{about_dialog, settings_dialog};
use downloads_sheet::downloads_sheet;
use top_bar::top_bar;

/// The window's content: the top bar above the navigation stack.
pub fn shell(state: AppState) -> impl IntoElement {
    view()
        .relative()
        .element_ref(&state.root_ref())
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
                .child(each(
                    move || state.routes(),
                    Route::key,
                    move |route, _| route_page(state, route.get_untracked()),
                )),
        )
        .child(settings_dialog(state))
        .child(about_dialog(state))
        .child(screens::subscription_dialogs::unsubscribe_dialog(state))
        .child(screens::subscription_dialogs::auto_download_dialog(state))
        .child(downloads_sheet(state))
        .child(hero::hero_overlay(state))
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

/// Maps one pushed [`Route`] to its [`nav_page`] in the stack.
fn route_page(state: AppState, route: Route) -> impl IntoElement {
    let key = route.key();
    match route {
        Route::Subscriptions => nav_page()
            .key(key)
            .title("我的订阅")
            .header_visible(false)
            .on_dismiss(move || state.close_subscriptions())
            .child(screens::subscriptions::page(state)),
        Route::Search => nav_page()
            .key(key)
            .title("搜索")
            .header_visible(false)
            .on_dismiss(move || state.close_search())
            .child(screens::search::page(state)),
        Route::SubscriptionDownloads { .. } => nav_page()
            .key(key)
            .title("已下载")
            .header_visible(false)
            .animation(nsh_core::ScreenAnimation::None)
            .on_dismiss(move || state.close_subscription_downloads())
            .child(screens::subscription_downloads::page(state)),
        Route::Detail {
            bangumi, preview, ..
        } => nav_page()
            .key(key)
            .title("详情")
            .header_visible(false)
            .animation(nsh_core::ScreenAnimation::None)
            .on_dismiss(move || state.close_detail(bangumi))
            .child(screens::detail::page(state, bangumi, preview)),
        #[cfg(debug_assertions)]
        Route::Gallery => nav_page()
            .key(key)
            .title("设计系统")
            .header_visible(false)
            .on_dismiss(move || state.close_gallery())
            .child(screens::gallery::page(state)),
    }
}
