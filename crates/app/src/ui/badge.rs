//! Badges: compact semantic labels for metadata.
//!
//! Badges stay scarce and semantic: neutral for metadata, outline for
//! grouping, success for completed states, danger for an error.

use nsh_base::theme;
use nsh_core::element::AdaptiveColor;
use nsh_core::geometry::px;
use nsh_core::prelude::*;

use crate::ui::tokens;

/// What a badge means.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BadgeTone {
    /// Plain metadata (an episode count, a season).
    #[default]
    Neutral,
    /// A value set apart from its surroundings.
    Outline,
    /// A completed or ready state.
    Success,
    /// A failure or a destructive state.
    Danger,
}

impl BadgeTone {
    /// Its background, or none when the badge is only an outline.
    fn background(self) -> Option<AdaptiveColor> {
        match self {
            Self::Neutral | Self::Success => Some(theme().muted),
            Self::Outline => None,
            Self::Danger => Some(theme().destructive),
        }
    }

    /// Its text color.
    fn foreground(self) -> AdaptiveColor {
        match self {
            Self::Neutral | Self::Outline => theme().muted_foreground,
            Self::Success => tokens::success(),
            Self::Danger => tokens::destructive_foreground(),
        }
    }
}

/// A badge showing `label`.
pub fn badge(label: impl Into<SharedString>, tone: BadgeTone) -> impl IntoElement {
    let label = label.into();
    badge_live(move || label.clone(), tone)
}

/// A badge whose `label` updates reactively without rebuilding its frame.
pub fn badge_live(label: impl Fn() -> SharedString + 'static, tone: BadgeTone) -> impl IntoElement {
    let element = view()
        .h(px(tokens::badge_height()))
        .px_2()
        .rounded(tokens::radius_badge())
        .items_center()
        .justify_center()
        .flex_shrink(0.0)
        .child(text(label).text_xs().text_color(move || tone.foreground()));
    match tone.background() {
        Some(background) => element.bg(move || background),
        None => element.border_1().border_color(move || theme().border),
    }
}
