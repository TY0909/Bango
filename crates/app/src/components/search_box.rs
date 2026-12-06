//! The app's search field, shared by the top bar and the search page.

use nsh_core::prelude::*;

use crate::{shell::AppState, ui};

/// The controlled search field: typing updates the query, Enter opens the
/// results from their first page, and `Cmd/Ctrl+K` focuses it.
pub fn search_box(state: AppState) -> impl IntoElement {
    ui::input(move || state.query(), "搜索番剧或字幕组")
        .leading_icon(ui::IconName::Search)
        .clearable(true)
        .input_ref(state.search_ref())
        .on_change(move |text| state.set_query(text))
        .on_submit(move |_| state.open_search())
}
