//! The app's screens, one file per page.

pub mod detail;
#[cfg(debug_assertions)]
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
    secondary_header_slots(state, on_back, on_home, None, None)
}

/// The pinned header of a secondary page with an optional centered slot
/// (such as the search box on the search results page).
pub fn secondary_header_with_center(
    state: AppState,
    on_back: impl Fn() + 'static,
    on_home: Option<Box<dyn Fn()>>,
    center: Option<AnyElement>,
) -> impl IntoElement {
    secondary_header_slots(state, on_back, on_home, center, None)
}

/// The pinned header of a secondary page with an extra action placed before
/// the downloads-center trigger on the right.
pub fn secondary_header_with_trailing(
    state: AppState,
    on_back: impl Fn() + 'static,
    on_home: Option<Box<dyn Fn()>>,
    trailing: AnyElement,
) -> impl IntoElement {
    secondary_header_slots(state, on_back, on_home, None, Some(trailing))
}

fn secondary_header_slots(
    state: AppState,
    on_back: impl Fn() + 'static,
    on_home: Option<Box<dyn Fn()>>,
    center: Option<AnyElement>,
    trailing: Option<AnyElement>,
) -> impl IntoElement {
    let mut left = view()
        .flex_1()
        .flex_row()
        .items_center()
        .gap_2()
        .child(ui::icon_button(ui::IconName::ChevronLeft, "返回").on_press(on_back));
    if let Some(home) = on_home {
        left = left.child(ui::icon_button(ui::IconName::Home, "回到主页").on_press(home));
    }
    let mut row = view()
        .w_full()
        .min_h(px(tokens::topbar_min()))
        .px_4()
        .py_2()
        .flex_row()
        .items_center()
        .gap_3()
        .child(left);
    if let Some(center) = center {
        row = row.child(center);
    }
    let mut right = view()
        .flex_1()
        .flex_row()
        .items_center()
        .justify_end()
        .gap_2();
    if let Some(trailing) = trailing {
        right = right.child(trailing);
    }
    row = row.child(right.child(downloads_trigger(state)));
    view().w_full().flex_col().child(row).child(ui::separator())
}
