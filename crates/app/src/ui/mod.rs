//! The app's design system: styled components on top of `nsh_base`.
//!
//! Three rules, from NSH's design guide (`docs/design.md`):
//!
//! - a component takes a variant, a size, states and slots — never colors,
//!   radii, paddings or type sizes;
//! - every look comes from a theme token, read through [`tokens`];
//! - every component wraps the `nsh_base` element that owns its behavior
//!   (presses, focus, the keyboard, accessibility), and only adds style.

pub mod avatar;
pub mod badge;
pub mod button;
pub mod checkbox;
pub mod dialog;
pub mod feedback;
pub mod field;
pub mod icon;
pub mod input;
pub mod list_item;
pub mod menu;
pub mod nav;
pub mod popover;
pub mod poster;
pub mod progress;
pub mod select;
pub mod sheet;
pub mod skeleton;
pub mod surface;
pub mod switch;
pub mod tabs;
pub mod toast;
mod tokens;
pub mod tooltip;
pub mod typography;

pub use avatar::{avatar, avatar_icon};
pub use badge::{BadgeTone, badge, badge_live};
pub use button::{Button, ButtonSize, ButtonVariant, button, icon_button};
pub use checkbox::checkbox;
pub use dialog::dialog;
pub use feedback::{empty_state, loading_state};
pub use field::{Field, field};
pub use icon::{Icon, IconName, IconSize, IconTone, icon};
pub use input::input;
pub use list_item::{ListItem, list_item};
pub use menu::{Menu, menu};
pub use nav::{NavPage, nav_page, nav_stack};
pub use popover::popover;
pub use poster::{
    Poster, PosterSize, card_title, detail_poster_layout_metrics, hero_backdrop, hero_poster,
    poster, poster_grid, poster_placeholder, tile_grid,
};
pub use progress::{Progress, ProgressTone, progress, progress_live};
pub use select::{SelectOption, select, select_option};
pub use sheet::sheet;
pub use skeleton::{skeleton, skeleton_lines};
pub use surface::{
    Card, InteractiveCard, InteractiveCardPadding, card, divided_row, growing_column, hover_card,
    interactive_card, page_container, prose, separator, status_dot, toolbar, window_surface,
};
pub use switch::switch;
pub use tabs::{TabItem, tab, tabs};
pub use toast::{Toasts, toasts};
pub use tooltip::tooltip;
pub use typography::{Text, TextSize, TextTone, TextWeight, text};
