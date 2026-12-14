//! Cards, grouped surfaces, layout shells, and interactive card targets.

use nsh_base::{button as press_target, theme};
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

/// The root window surface with the app's background and foreground roles.
pub fn window_surface(root_ref: &ElementRef) -> View {
    view()
        .relative()
        .element_ref(root_ref)
        .size_full()
        .flex_col()
        .bg(move || theme().background)
        .text_color(move || theme().foreground)
}

/// Top bar and secondary header container sized to `topbar-min`.
pub fn toolbar() -> View {
    view()
        .w_full()
        .min_h(px(tokens::topbar_min()))
        .px_4()
        .py_2()
        .flex_row()
        .items_center()
        .gap_3()
}

/// Subtle primary indicator dot overlaid on an icon button (e.g. active downloads).
pub fn status_dot() -> impl IntoElement {
    view()
        .absolute()
        .top_1()
        .right_1()
        .w_2()
        .h_2()
        .pointer_events(PointerEvents::None)
        .rounded_full()
        .border_1()
        .border_color(move || theme().background)
        .bg(move || theme().primary)
}

/// Centered page width container bounded by `grid-max`.
pub fn page_container() -> View {
    view().w_full().max_w(px(tokens::grid_max())).flex_col()
}

/// Flex column that expands to fill remaining row width without overflowing.
pub fn growing_column() -> View {
    view().flex_1().min_w(px(0.0)).flex_col()
}

/// Readable prose column bounded by `prose-max`.
pub fn prose(child: impl IntoElement) -> impl IntoElement {
    view().max_w(px(tokens::prose_max())).child(child)
}

/// Compact list row separated by a bottom border.
pub fn divided_row() -> View {
    view()
        .w_full()
        .flex_col()
        .gap_1()
        .pb_2()
        .border_b_1()
        .border_color(move || theme().border)
}

/// Padding and hover mode for [`InteractiveCard`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum InteractiveCardPadding {
    /// Standalone clickable card with outer padding and its own hover background.
    #[default]
    Padded,
    /// Flush clickable body embedded inside a [`hover_card`] container.
    Flush,
}

/// A clickable card backed by `nsh_base::button` with keyboard focus and press feedback.
pub struct InteractiveCard {
    label: SharedString,
    padding: InteractiveCardPadding,
    on_press: Option<Box<dyn Fn()>>,
    children: Vec<AnyElement>,
}

/// Creates a clickable card with an accessible `label`.
pub fn interactive_card(label: impl Into<SharedString>) -> InteractiveCard {
    InteractiveCard {
        label: label.into(),
        padding: InteractiveCardPadding::default(),
        on_press: None,
        children: Vec::new(),
    }
}

impl InteractiveCard {
    /// Selects padded standalone styling vs. flush embedded styling.
    pub fn padding(mut self, padding: InteractiveCardPadding) -> Self {
        self.padding = padding;
        self
    }

    /// Runs `on_press` when clicked or activated by keyboard.
    pub fn on_press(mut self, on_press: impl Fn() + 'static) -> Self {
        self.on_press = Some(Box::new(on_press));
        self
    }

    /// Appends a child element inside the card body.
    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.children.push(child.into_element());
        self
    }
}

impl IntoElement for InteractiveCard {
    fn into_element(self) -> AnyElement {
        let mut target = press_target()
            .w_full()
            .flex_col()
            .items_stretch()
            .gap_2()
            .rounded(tokens::radius_card())
            .accessibility_label(self.label)
            .focus_visible(tokens::focus_ring)
            .active(|style| style.opacity(0.75));

        if self.padding == InteractiveCardPadding::Padded {
            target = target.p_2().hover(|style| style.bg(move || theme().accent));
        }

        if let Some(on_press) = self.on_press {
            target = target.on_press(on_press);
        }

        for child in self.children {
            target = target.child(child);
        }

        target.into_element()
    }
}

/// Compound card container with padding, rounded corners, and hover tint (e.g.
/// wrapping a flush [`InteractiveCard`] plus an action footer).
pub fn hover_card() -> View {
    view()
        .w_full()
        .flex_col()
        .items_stretch()
        .gap_1p5()
        .p_2()
        .rounded(tokens::radius_card())
        .hover(|style| style.bg(move || theme().accent))
}
