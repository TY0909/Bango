//! The app's search field, shared by the top bar and the search page.

use nsh_core::prelude::*;

use crate::{shell::AppState, ui};

/// The controlled search field: typing updates the query, Enter opens the
/// results from their first page, and `Cmd/Ctrl+K` focuses it.
pub fn search_box(state: AppState) -> impl IntoElement {
    let nav = state.nav();
    ui::input(move || nav.query(), "搜索番剧")
        .leading_icon(ui::IconName::Search)
        .clearable(true)
        .input_ref(nav.search_ref())
        .on_change(move |text| nav.set_query(text))
        .on_submit(move |_| nav.open_search())
}
