//! Buttons: a `nsh_base` press target with the app's variants and sizes.
//!
//! A caller picks a variant, a size and an optional state; the look, the
//! hover, the press feedback and the focus ring live here, so a primary
//! button behaves and looks the same on every screen.

use nsh_base::{button as press_target, theme};
use nsh_core::element::AdaptiveColor;
use nsh_core::geometry::px;
use nsh_core::prelude::*;

use crate::ui::{
    icon::{IconName, IconSize, IconTone, icon},
    tokens,
};

/// Visual hierarchy of a button.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ButtonVariant {
    /// The main action of a region.
    #[default]
    Primary,
    /// A supporting action.
    Secondary,
    /// An action beside content, framed by a border.
    Outline,
    /// A quiet action, colored on hover only.
    Ghost,
    /// An action that destroys or is hard to undo.
    Danger,
}

/// The height and density of a button.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ButtonSize {
    /// Dense rows and toolbars.
    Sm,
    /// The default.
    #[default]
    Md,
}

impl ButtonSize {
    /// Its height and horizontal padding, from the theme's control scale.
    fn metrics(self) -> (f32, f32) {
        match self {
            Self::Sm => (tokens::control_sm(), tokens::button_pad_sm()),
            Self::Md => (tokens::control_md(), tokens::button_pad_md()),
        }
    }

    /// The icon size that fits it.
    fn icon_size(self) -> IconSize {
        match self {
            Self::Sm => IconSize::Sm,
            Self::Md => IconSize::Md,
        }
    }
}

impl ButtonVariant {
    /// The button's background in this variant.
    fn background(self) -> Option<AdaptiveColor> {
        match self {
            Self::Primary => Some(theme().primary),
            Self::Secondary => Some(theme().secondary),
            Self::Outline | Self::Ghost => None,
            Self::Danger => Some(theme().destructive),
        }
    }

    /// The text color on that background.
    fn foreground(self) -> AdaptiveColor {
        match self {
            Self::Primary => theme().primary_foreground,
            Self::Secondary => theme().secondary_foreground,
            Self::Outline | Self::Ghost => theme().foreground,
            Self::Danger => tokens::destructive_foreground(),
        }
    }

    /// The icon tone on that background.
    fn icon_tone(self) -> IconTone {
        match self {
            Self::Primary | Self::Danger => IconTone::OnPrimary,
            Self::Secondary | Self::Outline | Self::Ghost => IconTone::Foreground,
        }
    }
}

/// A labeled button.
pub struct Button {
    label: SharedString,
    variant: ButtonVariant,
    size: ButtonSize,
    leading: Option<IconName>,
    disabled: Option<Box<dyn Fn() -> bool>>,
    selected: bool,
    on_press: Option<Box<dyn Fn()>>,
}

/// A button showing `label`.
pub fn button(label: impl Into<SharedString>) -> Button {
    Button {
        label: label.into(),
        variant: ButtonVariant::default(),
        size: ButtonSize::default(),
        leading: None,
        disabled: None,
        selected: false,
        on_press: None,
    }
}

impl Button {
    /// Sets the visual hierarchy.
    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Sets the density.
    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    /// Puts an icon before the label.
    pub fn leading_icon(mut self, name: IconName) -> Self {
        self.leading = Some(name);
        self
    }

    /// Refuses presses and dims.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = Some(Box::new(move || disabled));
        self
    }

    /// Refuses presses while `disabled` reads true, without rebuilding the
    /// button.
    pub fn disabled_when(mut self, disabled: impl Fn() -> bool + 'static) -> Self {
        self.disabled = Some(Box::new(disabled));
        self
    }

    /// Draws it as the selected one of a set (the current tab).
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Runs `on_press` when the user activates it.
    pub fn on_press(mut self, on_press: impl Fn() + 'static) -> Self {
        self.on_press = Some(Box::new(on_press));
        self
    }
}

/// An icon-only button; `label` is what screen readers say.
pub struct IconButton {
    name: IconName,
    label: SharedString,
    variant: ButtonVariant,
    size: ButtonSize,
    disabled: Option<Box<dyn Fn() -> bool>>,
    hint: Option<SharedString>,
    on_press: Option<Box<dyn Fn()>>,
}

/// An icon button showing `name`, named `label` for screen readers.
pub fn icon_button(name: IconName, label: impl Into<SharedString>) -> IconButton {
    IconButton {
        name,
        label: label.into(),
        variant: ButtonVariant::Ghost,
        size: ButtonSize::default(),
        disabled: None,
        hint: None,
        on_press: None,
    }
}

impl IconButton {
    /// Sets the visual hierarchy.
    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Sets the density.
    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    /// Refuses presses and dims.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = Some(Box::new(move || disabled));
        self
    }

    /// Refuses presses while `disabled` reads true, without rebuilding the
    /// button.
    pub fn disabled_when(mut self, disabled: impl Fn() -> bool + 'static) -> Self {
        self.disabled = Some(Box::new(disabled));
        self
    }

    /// The hint shown while the pointer rests on it (icon buttons have no
    /// text, so every one of them needs one).
    pub fn tooltip(mut self, hint: impl Into<SharedString>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    /// Runs `on_press` when the user activates it.
    pub fn on_press(mut self, on_press: impl Fn() + 'static) -> Self {
        self.on_press = Some(Box::new(on_press));
        self
    }
}

/// The styles shared by every variant: radius, focus ring, disabled look,
/// and subtle state transitions.
fn shell(element: nsh_base::ButtonElement, variant: ButtonVariant) -> nsh_base::ButtonElement {
    let element = element
        .rounded(tokens::radius())
        .flex_row()
        .items_center()
        .justify_center()
        .focus_visible(tokens::focus_ring)
        .disabled_style(|style| style.opacity(0.45));
    let element = match variant.background() {
        Some(background) => element.bg(move || background),
        None => element,
    };
    match variant {
        ButtonVariant::Primary | ButtonVariant::Danger => element
            .transition_opacity()
            .duration(tokens::motion_fast())
            .ease_out()
            .hover(|style| style.opacity(0.9)),
        ButtonVariant::Secondary => element
            .transition_colors()
            .duration(tokens::motion_fast())
            .ease_out()
            .hover(|style| style.bg(move || theme().accent)),
        ButtonVariant::Outline => element
            .border_1()
            .border_color(move || theme().border)
            .transition_colors()
            .duration(tokens::motion_fast())
            .ease_out()
            .hover(|style| style.bg(move || theme().accent)),
        ButtonVariant::Ghost => element
            .transition_colors()
            .duration(tokens::motion_fast())
            .ease_out()
            .hover(|style| style.bg(move || theme().accent)),
    }
    .active(|style| style.opacity(0.75))
}

impl IntoElement for Button {
    fn into_element(self) -> AnyElement {
        let (height, padding) = self.size.metrics();
        let variant = self.variant;
        let foreground = move || variant.foreground();
        let disabled = self.disabled;
        let mut element = shell(
            press_target()
                .h(px(height))
                .px(px(padding))
                .gap_2()
                .disabled(move || disabled.as_ref().is_some_and(|disabled| disabled()))
                .selected(self.selected),
            variant,
        );
        if let Some(on_press) = self.on_press {
            element = element.on_press(on_press);
        }
        if let Some(name) = self.leading {
            element = element.child(
                icon(name)
                    .size(self.size.icon_size())
                    .tone(variant.icon_tone()),
            );
        }
        element
            .child(text(self.label).text_sm().text_color(foreground))
            .into_element()
    }
}

impl IntoElement for IconButton {
    fn into_element(self) -> AnyElement {
        let (height, _) = self.size.metrics();
        let variant = self.variant;
        let disabled = self.disabled;
        let mut element = shell(
            press_target()
                .size(px(height))
                .disabled(move || disabled.as_ref().is_some_and(|disabled| disabled()))
                .accessibility_label(self.label.clone()),
            variant,
        );
        if let Some(on_press) = self.on_press {
            element = element.on_press(on_press);
        }
        if let Some(hint) = self.hint {
            element = element.tooltip(crate::ui::tooltip(hint).into_element());
        }
        element
            .child(
                icon(self.name)
                    .size(self.size.icon_size())
                    .tone(variant.icon_tone()),
            )
            .into_element()
    }
}
