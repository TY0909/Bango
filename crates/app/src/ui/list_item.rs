//! List rows: one line of a list, with leading, title, subtitle and
//! trailing slots.

use std::rc::Rc;

use nsh_base::{button as press_target, theme};
use nsh_core::element::AdaptiveColor;
use nsh_core::geometry::px;
use nsh_core::prelude::*;

use crate::ui::tokens;

/// A row of a list. Built on `nsh_base`'s button, so the row is a keyboard
/// focus stop with a press target, never a bare pressable view.
pub struct ListItem {
    title: SharedString,
    subtitle: Option<SharedString>,
    leading: Option<AnyElement>,
    trailing: Vec<AnyElement>,
    selected: Option<Rc<dyn Fn() -> bool>>,
    key: Option<SharedString>,
    on_press: Option<Box<dyn Fn()>>,
}

/// A row labeled `title`.
pub fn list_item(title: impl Into<SharedString>) -> ListItem {
    ListItem {
        title: title.into(),
        subtitle: None,
        leading: None,
        trailing: Vec::new(),
        selected: None,
        key: None,
        on_press: None,
    }
}

impl ListItem {
    /// A second line under the title.
    pub fn subtitle(mut self, subtitle: impl Into<SharedString>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    /// Content before the text: an avatar or an icon.
    pub fn leading(mut self, leading: impl IntoElement) -> Self {
        self.leading = Some(leading.into_element());
        self
    }

    /// Content after the text: a badge, an icon button; several sit in a
    /// row, in the order they were added.
    pub fn trailing(mut self, trailing: impl IntoElement) -> Self {
        self.trailing.push(trailing.into_element());
        self
    }

    /// Draws the row as the selected one of its list.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = Some(Rc::new(move || selected));
        self
    }

    /// Draws it selected while `selected` reads true, without rebuilding
    /// the row.
    pub fn selected_when(mut self, selected: impl Fn() -> bool + 'static) -> Self {
        self.selected = Some(Rc::new(selected));
        self
    }

    /// The stable key of the row in a list.
    pub fn key(mut self, key: impl Into<SharedString>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Runs `on_press` when the row is activated.
    pub fn on_press(mut self, on_press: impl Fn() + 'static) -> Self {
        self.on_press = Some(Box::new(on_press));
        self
    }
}

impl IntoElement for ListItem {
    fn into_element(self) -> AnyElement {
        let selected = self.selected;
        let selected_now = selected.clone();
        let mut row = press_target()
            .w_full()
            .min_h(px(tokens::list_row_min()))
            .px_3()
            .py_2()
            .flex_row()
            .items_center()
            .gap_3()
            .rounded(tokens::radius())
            .selected(move || selected.as_ref().is_some_and(|selected| selected()))
            .bg(move || {
                if selected_now.as_ref().is_some_and(|selected| selected()) {
                    theme().accent
                } else {
                    AdaptiveColor::TRANSPARENT
                }
            })
            .hover(|style| style.bg(move || theme().accent))
            .transition_colors()
            .duration(tokens::motion_fast())
            .ease_out()
            .focus_visible(tokens::focus_ring);
        if let Some(leading) = self.leading {
            row = row.child(leading);
        }
        let mut text_column = view()
            .flex_col()
            .flex_1()
            .flex_shrink(1.0)
            .min_w(px(0.0))
            .child(
                text(self.title)
                    .text_sm()
                    .truncate()
                    .text_color(move || theme().foreground),
            );
        if let Some(subtitle) = self.subtitle {
            text_column = text_column.child(
                text(subtitle)
                    .text_xs()
                    .truncate()
                    .text_color(move || theme().muted_foreground),
            );
        }
        row = row.child(text_column);
        for trailing in self.trailing {
            row = row.child(trailing);
        }
        if let Some(key) = self.key {
            row = row.key(key);
        }
        if let Some(on_press) = self.on_press {
            row = row.on_press(on_press);
        }
        row.into_element()
    }
}
