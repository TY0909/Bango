//! Icons: one SVG family (Lucide), drawn in the text color around them.
//!
//! The design guide asks for one `Icon` component over one icon family,
//! drawn as SVG and colored from tokens, and forbids text characters
//! (`▾`, `✕`, …) or emoji as icons. The family comes from `nsh-icon-lucide`
//! (`nsh-icon` draws it as a `currentColor` SVG), so the icon takes the
//! color of the element around it and only the icons the app names are
//! compiled in.

use nsh_base::theme;
use nsh_core::element::AdaptiveColor;
use nsh_core::geometry::px;
use nsh_core::prelude::*;
use nsh_icon_lucide::Lucide;

use crate::ui::tokens;

macro_rules! icons {
    ($($variant:ident => $icon:ident),+ $(,)?) => {
        /// The icons the app shows.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum IconName {
            $(
                #[doc = concat!("Lucide's `", stringify!($icon), "`")]
                $variant,
            )+
        }

        impl IconName {
            /// The family's constant for it.
            fn glyph(self) -> nsh_icon::Icon {
                match self {
                    $(Self::$variant => Lucide::$icon),+
                }
            }
        }
    };
}

icons! {
    Search => Search,
    Download => Download,
    List => List,
    Settings => Settings,
    Check => Check,
    Close => X,
    ChevronDown => ChevronDown,
    ChevronLeft => ChevronLeft,
    ChevronRight => ChevronRight,
    Home => House,
    Copy => Copy,
    Eye => Eye,
    Folder => Folder,
    Pause => Pause,
    Play => Play,
    Trash => Trash,
    More => Ellipsis,
    Refresh => RefreshCw,
    Film => Film,
}

/// How large an icon is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum IconSize {
    /// Inside dense rows and small controls.
    Sm,
    /// Beside text and in regular controls.
    #[default]
    Md,
}

impl IconSize {
    /// Its side in points, from the theme's icon scale.
    pub fn points(self) -> f32 {
        match self {
            Self::Sm => tokens::icon_sm(),
            Self::Md => tokens::icon_md(),
        }
    }
}

/// What an icon is tinted with: a semantic role, never a color.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum IconTone {
    /// The app's text color.
    #[default]
    Foreground,
    /// Secondary text: captions, labels, hints.
    Muted,
    /// On a `primary` or `destructive` surface.
    OnPrimary,
    /// A destructive action or an error.
    Danger,
}

impl IconTone {
    /// The theme color of this tone.
    fn color(self) -> AdaptiveColor {
        match self {
            Self::Foreground => theme().foreground,
            Self::Muted => theme().muted_foreground,
            Self::OnPrimary => theme().primary_foreground,
            Self::Danger => theme().destructive,
        }
    }
}

/// An icon drawn at [`IconSize`], tinted with [`IconTone`].
pub struct Icon {
    name: IconName,
    size: IconSize,
    tone: IconTone,
}

/// An icon with the default size and tone.
pub fn icon(name: IconName) -> Icon {
    Icon {
        name,
        size: IconSize::default(),
        tone: IconTone::default(),
    }
}

impl Icon {
    /// Draws it at another size.
    pub fn size(mut self, size: IconSize) -> Self {
        self.size = size;
        self
    }

    /// Tints it with another role.
    pub fn tone(mut self, tone: IconTone) -> Self {
        self.tone = tone;
        self
    }
}

impl IntoElement for Icon {
    fn into_element(self) -> AnyElement {
        let tone = self.tone;
        nsh_icon::icon(self.name.glyph())
            .size(px(self.size.points()))
            .text_color(move || tone.color())
            .into_element()
    }
}
