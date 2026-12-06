//! Text input: a `nsh_base` input styled with the theme tokens.
//!
//! The value is controlled: the owner passes the current value and updates
//! it from `on_change`, so the input never keeps a second copy of it.

use std::rc::Rc;

use nsh_base::theme;
use nsh_core::element::Accessible;
use nsh_core::geometry::px;
use nsh_core::prelude::*;

use crate::ui::{
    button::{ButtonSize, icon_button},
    icon::{IconName, IconSize, IconTone, icon},
    tokens,
};

/// What the user typed, as text.
type Listener = Box<dyn Fn(&str)>;

/// Shared change handler for the input and optional clear button.
type ChangeListener = Rc<dyn Fn(&str)>;

/// A single-line text input.
pub struct TextInput {
    value: Rc<dyn Fn() -> String>,
    placeholder: SharedString,
    leading: Option<IconName>,
    clearable: bool,
    input_ref: Option<ElementRef>,
    on_change: Option<ChangeListener>,
    on_submit: Option<Listener>,
}

/// An input showing `value`, empty under `placeholder`.
pub fn input(
    value: impl Fn() -> String + 'static,
    placeholder: impl Into<SharedString>,
) -> TextInput {
    TextInput {
        value: Rc::new(value),
        placeholder: placeholder.into(),
        leading: None,
        clearable: false,
        input_ref: None,
        on_change: None,
        on_submit: None,
    }
}

impl TextInput {
    /// Adds a leading icon inside the field (e.g. a search glass).
    pub fn leading_icon(mut self, name: IconName) -> Self {
        self.leading = Some(name);
        self
    }

    /// Shows a small clear button whenever the field is non-empty.
    pub fn clearable(mut self, clearable: bool) -> Self {
        self.clearable = clearable;
        self
    }

    /// Attaches an [`ElementRef`] to the underlying `nsh_base::input` for programmatic focus.
    pub fn input_ref(mut self, el_ref: ElementRef) -> Self {
        self.input_ref = Some(el_ref);
        self
    }

    /// Reports what the user typed.
    pub fn on_change(mut self, on_change: impl Fn(&str) + 'static) -> Self {
        self.on_change = Some(Rc::new(on_change));
        self
    }

    /// Reports what the user submitted (Return), as a search field does.
    pub fn on_submit(mut self, on_submit: impl Fn(&str) + 'static) -> Self {
        self.on_submit = Some(Box::new(on_submit));
        self
    }
}

impl IntoElement for TextInput {
    fn into_element(self) -> AnyElement {
        let placeholder = self.placeholder;
        let value_for_input = self.value.clone();
        let value_for_clear = self.value;
        let on_change_for_input = self.on_change.clone();
        let on_change_for_clear = self.on_change;

        let mut field = nsh_base::input()
            .flex_1()
            .h_full()
            .text_sm()
            .text_color(move || theme().foreground)
            .caret_color(move || color(theme().foreground))
            .selection_color(move || color(theme().primary).opacity(0.2))
            .placeholder_color(move || color(theme().muted_foreground))
            .label(placeholder.clone())
            .value(move || value_for_input())
            .placeholder(placeholder.to_string());
        if let Some(el_ref) = &self.input_ref {
            field = field.element_ref(el_ref);
        }
        if let Some(on_change) = on_change_for_input {
            field = field.on_change(move |text: &str| on_change(text));
        }
        if let Some(on_submit) = self.on_submit {
            field = field.on_submit(move |text: &str| on_submit(text));
        }

        if self.leading.is_none() && !self.clearable {
            return field
                .h(px(tokens::control_md()))
                .px_3()
                .rounded(tokens::radius())
                .border_1()
                .border_color(move || theme().input)
                .bg(move || theme().card)
                .focus_visible(tokens::focus_ring)
                .into_element();
        }

        let mut frame = view()
            .w_full()
            .h(px(tokens::control_md()))
            .px_2p5()
            .gap_2()
            .flex_row()
            .items_center()
            .rounded(tokens::radius())
            .border_1()
            .border_color(move || theme().input)
            .bg(move || theme().card);

        if let Some(leading) = self.leading {
            frame = frame.child(icon(leading).size(IconSize::Sm).tone(IconTone::Muted));
        }
        frame = frame.child(field);
        if self.clearable {
            frame = frame.child(when(
                move || !value_for_clear().is_empty(),
                move || {
                    let clear_cb = on_change_for_clear.clone();
                    icon_button(IconName::Close, "清空搜索")
                        .size(ButtonSize::Sm)
                        .on_press(move || {
                            if let Some(cb) = &clear_cb {
                                cb("");
                            }
                        })
                },
            ));
        }
        frame.into_element()
    }
}
