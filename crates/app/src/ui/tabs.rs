//! Tabs: one row of labeled sections, wrapped from `nsh_base`'s `Tabs`.

use nsh_base::theme;
use nsh_core::prelude::*;

use crate::ui::tokens;

/// One tab of a [`tabs`] row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabItem {
    /// The stable id: the key the selection is compared against.
    pub id: SharedString,
    /// What the tab shows.
    pub label: SharedString,
}

/// A tab with `id`, showing `label`.
pub fn tab(id: impl Into<SharedString>, label: impl Into<SharedString>) -> TabItem {
    TabItem {
        id: id.into(),
        label: label.into(),
    }
}

/// A row of tabs. The owner passes the active id and is told which one the
/// user asked for.
pub fn tabs(
    items: Vec<TabItem>,
    active: impl Fn() -> SharedString + Copy + 'static,
    on_select: impl Fn(&str) + Copy + 'static,
) -> impl IntoElement {
    nsh_base::tabs()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap_1()
        .p_1()
        .rounded(tokens::radius())
        .border_1()
        .border_color(move || theme().border)
        .bg(move || theme().muted)
        .children(items.into_iter().map(move |item| {
            let active_id = item.id.clone();
            let press_id = item.id.clone();
            let selected = computed(move || active() == active_id);
            nsh_base::tab()
                .selected(move || selected.get())
                .px_3()
                .py_1p5()
                .rounded(tokens::radius())
                .justify_center()
                .focus_visible(tokens::focus_ring)
                .transition_colors()
                .duration(tokens::motion_fast())
                .ease_out()
                .bg(move || {
                    if selected.get() {
                        tokens::tab_active()
                    } else {
                        theme().muted
                    }
                })
                .hover(|style| style.bg(move || theme().accent))
                .on_press(move || on_select(&press_id))
                .child(text(item.label).text_sm().text_color(move || {
                    if selected.get() {
                        theme().foreground
                    } else {
                        theme().muted_foreground
                    }
                }))
        }))
}
