//! A field: a label above a control, with a description or an error below.

use nsh_base::theme;
use nsh_core::prelude::*;

/// A field: a label above a control, with a description or an error below.
pub struct Field {
    label: SharedString,
    description: Option<SharedString>,
    error: Option<SharedString>,
}

/// A field labeled `label`.
pub fn field(label: impl Into<SharedString>) -> Field {
    Field {
        label: label.into(),
        description: None,
        error: None,
    }
}

impl Field {
    /// Explains what the field is for, under the control.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Shows a validation error instead of the description.
    pub fn error(mut self, error: impl Into<SharedString>) -> Self {
        self.error = Some(error.into());
        self
    }

    /// Lays the field out around `control`.
    pub fn control(self, control: impl IntoElement) -> impl IntoElement {
        let mut element = view()
            .flex_col()
            .gap_1()
            .child(
                text(self.label)
                    .text_sm()
                    .text_color(move || theme().foreground),
            )
            .child(control);
        if let Some(error) = self.error {
            element = element.child(
                text(error)
                    .text_xs()
                    .text_color(move || theme().destructive),
            );
        } else if let Some(description) = self.description {
            element = element.child(
                text(description)
                    .text_xs()
                    .text_color(move || theme().muted_foreground),
            );
        }
        element
    }
}
