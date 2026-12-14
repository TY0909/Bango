//! The app shell: the window's content, its navigation stack and the state
//! every screen reads.
//!
//! The shell composes screens and owns app-wide state; it holds no page
//! logic. Screens read [`AppState`] through its methods and never touch the
//! signals inside it.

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
    let nav = state.nav();
    ui::window_surface(&nav.root_ref())
        .child(when(
            move || nav.is_home(),
            move || {
                view()
                    .flex_col()
                    .child(top_bar(state))
                    .child(ui::separator())
            },
        ))
        .child(ui::nav_stack(
            ui::nav_page("home", "新番", screens::home::page(state)),
            each(
                move || nav.routes(),
                Route::key,
                move |route, _| route_page(state, route.get_untracked()),
            ),
        ))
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

/// Maps one pushed [`Route`] to its [`ui::NavPage`] in the stack.
fn route_page(state: AppState, route: Route) -> impl IntoElement {
    let key = route.key();
    let nav = state.nav();
    match route {
        Route::Subscriptions => ui::nav_page(key, "我的订阅", screens::subscriptions::page(state))
            .on_dismiss(move || nav.close_subscriptions()),
        Route::Search => ui::nav_page(key, "搜索", screens::search::page(state))
            .on_dismiss(move || nav.close_search()),
        Route::SubscriptionDownloads { .. } => {
            ui::nav_page(key, "已下载", screens::subscription_downloads::page(state))
                .animated(false)
                .on_dismiss(move || state.close_subscription_downloads())
        }
        Route::Detail {
            bangumi, preview, ..
        } => ui::nav_page(key, "详情", screens::detail::page(state, bangumi, preview))
            .animated(false)
            .on_dismiss(move || nav.close_detail(bangumi)),
        #[cfg(debug_assertions)]
        Route::Gallery => ui::nav_page(key, "设计系统", screens::gallery::page(state))
            .on_dismiss(move || nav.close_gallery()),
    }
}
