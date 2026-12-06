//! The app's screens, one file per page.

pub mod detail;
pub mod gallery;
pub mod home;
pub mod search;
pub mod settings;
pub mod subscription_dialogs;
pub mod subscription_downloads;
pub mod subscriptions;

use nsh_core::geometry::px;
use nsh_core::prelude::*;

use crate::{
    shell::{AppState, downloads_trigger},
    ui,
    ui::tokens,
};

/// The pinned header of a secondary page: back, optional home, and the
/// downloads-center trigger. It stays while the content below scrolls.
pub fn secondary_header(
    state: AppState,
    on_back: impl Fn() + 'static,
    on_home: Option<Box<dyn Fn()>>,
) -> impl IntoElement {
    let mut left = view()
        .flex_row()
        .items_center()
        .gap_2()
        .child(ui::icon_button(ui::IconName::ChevronLeft, "返回").on_press(on_back));
    if let Some(home) = on_home {
        left = left.child(ui::icon_button(ui::IconName::Home, "回到主页").on_press(home));
    }
    let row = view()
        .w_full()
        .min_h(px(tokens::topbar_min()))
        .px_4()
        .py_2()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_2()
        .child(left)
        .child(downloads_trigger(state));
    view().w_full().flex_col().child(row).child(ui::separator())
}
