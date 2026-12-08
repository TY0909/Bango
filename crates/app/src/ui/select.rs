//! Select: one value out of a list, in a popup anchored to its trigger.
//!
//! The trigger is the app's look; the popup, its placement, the keyboard,
//! typeahead and closing come from `nsh_base`'s `Select`.

use std::rc::Rc;

use nsh_base::{SelectItem, SelectValue, select as base_select, theme};
use nsh_core::geometry::px;
use nsh_core::prelude::*;

use crate::ui::{
    icon::{IconName, IconSize, IconTone, icon},
    tokens,
};

/// One choice of a [`select`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectOption {
    /// The stable value the owner stores.
    pub value: SharedString,
    /// What the row and the trigger show.
    pub label: SharedString,
}

/// A choice with `value`, showing `label`.
pub fn select_option(
    value: impl Into<SharedString>,
    label: impl Into<SharedString>,
) -> SelectOption {
    SelectOption {
        value: value.into(),
        label: label.into(),
    }
}

/// A select over `options`. The owner passes the current value and receives
/// the chosen one.
pub fn select(
    options: Vec<SelectOption>,
    value: impl Fn() -> SharedString + Copy + 'static,
    placeholder: &'static str,
    on_change: impl Fn(&str) + Copy + 'static,
) -> impl IntoElement {
    let items = options
        .iter()
        .map(|option| SelectItem::new(option.value.clone(), option.label.clone()))
        .collect::<Vec<_>>();
    let labels = Rc::new(
        options
            .into_iter()
            .map(|option| (option.value, option.label))
            .collect::<Vec<_>>(),
    );
    let trigger_labels = labels.clone();
    let trigger = view()
        .w_full()
        .h(px(tokens::control_md()))
        .px_3()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_2()
        .rounded(tokens::radius())
        .border_1()
        .border_color(move || theme().input)
        .bg(move || theme().card)
        .hover(|style| style.bg(move || theme().accent))
        .child(
            text(move || {
                let current = value();
                trigger_labels
                    .iter()
                    .find(|(candidate, _)| *candidate == current)
                    .map(|(_, label)| label.clone())
                    .unwrap_or_else(|| SharedString::from(placeholder))
            })
            .text_sm()
            .text_color(move || theme().foreground),
        )
        .child(
            icon(IconName::ChevronDown)
                .size(IconSize::Sm)
                .tone(IconTone::Muted),
        );
    base_select()
        .items(items)
        .value(move || SelectValue::Controlled(Some(value())))
        .placeholder(Some(placeholder.into()))
        .accessibility_label(placeholder)
        .focus_visible(tokens::focus_ring)
        .trigger(trigger)
        .popup_style(move |s| {
            s.p(px(tokens::menu_pad()))
                .flex_col()
                .rounded(tokens::radius_card())
                .border_1()
                .border_color(theme().border)
                .bg(theme().popover)
                .text_color(theme().popover_foreground)
                .shadow_md()
        })
        .on_change(move |chosen: &Option<SharedString>| {
            if let Some(chosen) = chosen {
                on_change(chosen);
            }
        })
}
