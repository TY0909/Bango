//! Menu: a list of actions anchored to a trigger.

use nsh_base::theme;
use nsh_core::geometry::px;
use nsh_core::prelude::*;

use crate::ui::tokens;

/// One entry of a [`menu`].
enum Entry {
    Item {
        label: SharedString,
        destructive: bool,
        disabled: bool,
        on_select: Option<Box<dyn Fn()>>,
    },
    Separator,
}

/// A menu anchored to `trigger`.
pub struct Menu {
    trigger: AnyElement,
    entries: Vec<Entry>,
}

/// A menu opened from `trigger` (a button or an icon button).
pub fn menu(trigger: impl IntoElement) -> Menu {
    Menu {
        trigger: trigger.into_element(),
        entries: Vec::new(),
    }
}

impl Menu {
    /// Adds an action.
    pub fn item(mut self, label: impl Into<SharedString>, on_select: impl Fn() + 'static) -> Self {
        self.entries.push(Entry::Item {
            label: label.into(),
            destructive: false,
            disabled: false,
            on_select: Some(Box::new(on_select)),
        });
        self
    }

    /// Adds an action that destroys or is hard to undo.
    pub fn destructive_item(
        mut self,
        label: impl Into<SharedString>,
        on_select: impl Fn() + 'static,
    ) -> Self {
        self.entries.push(Entry::Item {
            label: label.into(),
            destructive: true,
            disabled: false,
            on_select: Some(Box::new(on_select)),
        });
        self
    }

    /// Adds an action the user cannot pick right now.
    pub fn disabled_item(mut self, label: impl Into<SharedString>) -> Self {
        self.entries.push(Entry::Item {
            label: label.into(),
            destructive: false,
            disabled: true,
            on_select: None,
        });
        self
    }

    /// Draws a dividing line between groups of actions.
    pub fn separator(mut self) -> Self {
        self.entries.push(Entry::Separator);
        self
    }
}

impl IntoElement for Menu {
    fn into_element(self) -> AnyElement {
        let mut menu = nsh_base::menu()
            .trigger(self.trigger)
            .popup_style(move |s| {
                s.min_w_36()
                    .p(px(tokens::menu_pad()))
                    .flex_col()
                    .rounded(tokens::radius_card())
                    .border_1()
                    .border_color(theme().border)
                    .bg(theme().popover)
                    .text_color(theme().popover_foreground)
                    .shadow_md()
            });
        for entry in self.entries {
            menu = match entry {
                Entry::Item {
                    label,
                    destructive,
                    disabled,
                    on_select,
                } => {
                    let foreground = move || {
                        if destructive {
                            theme().destructive
                        } else {
                            theme().foreground
                        }
                    };
                    let mut item = nsh_base::menu_item()
                        .min_h(px(tokens::menu_item_height()))
                        .px_2()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .rounded(tokens::radius())
                        .destructive(destructive)
                        .disabled(disabled)
                        .hover(|style| style.bg(move || theme().accent))
                        .focus_visible(tokens::focus_ring)
                        .child(text(label).text_sm().text_color(foreground));
                    if let Some(on_select) = on_select {
                        item = item.on_select(on_select);
                    }
                    menu.child(item)
                }
                Entry::Separator => menu.child(
                    nsh_base::menu_separator()
                        .my_1()
                        .h(px(1.0))
                        .bg(move || theme().border),
                ),
            };
        }
        menu.into_element()
    }
}
