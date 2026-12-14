//! Styled text elements backed by semantic roles from the theme.

use nsh_base::theme;
use nsh_core::element::{AdaptiveColor, FontWeight, IntoReactive, Reactive, Text as CoreText};
use nsh_core::geometry::px;
use nsh_core::prelude::*;

use crate::ui::tokens;

/// Semantic text color role.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TextTone {
    /// Primary reading text (`foreground`).
    #[default]
    Default,
    /// Secondary captions and metadata (`muted-foreground`).
    Muted,
    /// Accent / highlighted status text (`primary`).
    Primary,
    /// Positive completion text (`success`).
    Success,
    /// Error or destructive text (`destructive`).
    Danger,
}

impl TextTone {
    fn color(self) -> AdaptiveColor {
        match self {
            Self::Default => theme().foreground,
            Self::Muted => theme().muted_foreground,
            Self::Primary => theme().primary,
            Self::Success => tokens::success(),
            Self::Danger => theme().destructive,
        }
    }
}

/// Type scale roles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TextSize {
    /// Compact metadata and captions (`text-xs`).
    Xs,
    /// Standard body copy and labels (`text-sm`).
    #[default]
    Sm,
    /// Section headings (`text-base`).
    Base,
    /// Page display titles (`text-xl`).
    Xl,
    /// Multi-line synopsis copy with relaxed line height.
    Prose,
    /// Card title text matching the fixed two-line slot height.
    CardTitle,
}

/// Font weights matching the Chinese/UI typography hierarchy (400 / 500 / 600).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TextWeight {
    /// Body weight (400).
    #[default]
    Regular,
    /// Card titles and interactive rows (500).
    Medium,
    /// Section and page headings (600).
    Semibold,
}

enum ToneSource {
    Static(TextTone),
    Live(Box<dyn Fn() -> TextTone>),
}

/// A themed text element with semantic size, weight, tone, and truncation.
pub struct Text {
    content: Reactive<SharedString>,
    size: TextSize,
    weight: TextWeight,
    tone: ToneSource,
    truncate: bool,
    max_lines: Option<u32>,
    flex_1: bool,
    shrink_0: bool,
}

/// Creates a themed text element from static or reactive content.
pub fn text(content: impl IntoReactive<SharedString>) -> Text {
    Text {
        content: content.into_reactive(),
        size: TextSize::default(),
        weight: TextWeight::default(),
        tone: ToneSource::Static(TextTone::default()),
        truncate: false,
        max_lines: None,
        flex_1: false,
        shrink_0: false,
    }
}

impl Text {
    /// Sets the type scale size.
    pub fn size(mut self, size: TextSize) -> Self {
        self.size = size;
        self
    }

    /// Sets a static semantic tone.
    pub fn tone(mut self, tone: TextTone) -> Self {
        self.tone = ToneSource::Static(tone);
        self
    }

    /// Binds a reactive semantic tone closure.
    pub fn tone_live(mut self, tone: impl Fn() -> TextTone + 'static) -> Self {
        self.tone = ToneSource::Live(Box::new(tone));
        self
    }

    /// Sets the font weight.
    pub fn weight(mut self, weight: TextWeight) -> Self {
        self.weight = weight;
        self
    }

    /// Truncates overflowing single-line text with an ellipsis.
    pub fn truncate(mut self) -> Self {
        self.truncate = true;
        self
    }

    /// Clamps text to at most `lines` lines.
    pub fn max_lines(mut self, lines: u32) -> Self {
        self.max_lines = Some(lines);
        self
    }

    /// Expands to fill available space in a flex row or column.
    pub fn flex_1(mut self) -> Self {
        self.flex_1 = true;
        self
    }

    /// Prevents the text element from shrinking in a flex container.
    pub fn shrink_0(mut self) -> Self {
        self.shrink_0 = true;
        self
    }
}

impl IntoElement for Text {
    fn into_element(self) -> AnyElement {
        let mut el: CoreText = match self.content {
            Reactive::Static(s) => nsh_core::prelude::text(s),
            Reactive::Bound(f) => nsh_core::prelude::text(move || f()),
        };
        el = match self.size {
            TextSize::Xs => el.text_xs(),
            TextSize::Sm => el.text_sm(),
            TextSize::Base => el.text_base(),
            TextSize::Xl => el.text_xl(),
            TextSize::Prose => el.text_sm().line_height(px(tokens::prose_line_height())),
            TextSize::CardTitle => el
                .text_sm()
                .line_height(px(tokens::card_title_line_height())),
        };
        el = match self.weight {
            TextWeight::Regular => el,
            TextWeight::Medium => el.font_weight(FontWeight::MEDIUM),
            TextWeight::Semibold => el.font_weight(FontWeight::SEMIBOLD),
        };
        if self.truncate {
            el = el.truncate();
        }
        if let Some(lines) = self.max_lines {
            el = el.number_of_lines(lines);
        }
        if self.flex_1 {
            el = el.flex_1();
        }
        if self.shrink_0 {
            el = el.flex_shrink(0.0);
        }
        match self.tone {
            ToneSource::Static(tone) => el.text_color(move || tone.color()),
            ToneSource::Live(tone_fn) => el.text_color(move || tone_fn().color()),
        }
        .into_element()
    }
}
