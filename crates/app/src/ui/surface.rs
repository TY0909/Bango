//! Cards and grouped surfaces.

use nsh_base::theme;
use nsh_core::geometry::px;
use nsh_core::prelude::*;

use crate::ui::tokens;

/// A card: a grouped surface with the app's border, radius and padding.
pub struct Card {
    children: Vec<AnyElement>,
    gap: f32,
}

/// An empty card; add its content with [`Card::child`].
pub fn card() -> Card {
    Card {
        children: Vec::new(),
        gap: 12.0,
    }
}

impl Card {
    /// Adds a child.
    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.children.push(child.into_element());
        self
    }

    /// Sets the space between the children, in points.
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }
}

impl IntoElement for Card {
    fn into_element(self) -> AnyElement {
        let mut element = view()
            .flex_col()
            .gap(px(self.gap))
            .p(px(tokens::pad_card()))
            .rounded(tokens::radius_card())
            .border_1()
            .border_color(move || theme().border)
            .bg(move || theme().card)
            .text_color(move || theme().card_foreground);
        for child in self.children {
            element = element.child(child);
        }
        element.into_element()
    }
}

/// A one-point divider in the border color.
pub fn separator() -> impl IntoElement {
    view()
        .w_full()
        .h(px(1.0))
        .flex_shrink(0.0)
        .bg(move || theme().border)
}
