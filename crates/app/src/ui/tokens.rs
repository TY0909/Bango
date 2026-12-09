//! Design tokens: the only place the ui layer turns theme values into
//! concrete colors, lengths and type sizes.
//!
//! The values themselves live in `theme.json` (shadcn's `cssVars` format);
//! `nsh.json` points NSH at it, so `nsh run`, `nsh package` and `cargo run`
//! all read the same file. Views never read `theme()` directly.

use nsh_base::theme;
use nsh_core::element::{AdaptiveColor, StyleRefinement, Styled};
use nsh_core::geometry::{Points, px};

/// A number token, with a fallback for a theme that predates it.
fn number(name: &str, fallback: f32) -> f32 {
    theme().number(name).unwrap_or(fallback)
}

/// The corner radius of controls (`radius`).
pub fn radius() -> Points {
    theme().radius
}

/// The corner radius of cards and grouped surfaces (`radius-card`).
pub fn radius_card() -> Points {
    px(number("radius-card", 12.0))
}

/// The corner radius of badges (`radius-badge`).
pub fn radius_badge() -> Points {
    px(number("radius-badge", 6.0))
}

/// The padding inside a card (`pad-card`).
pub fn pad_card() -> f32 {
    number("pad-card", 16.0)
}

/// The height of a small control (`control-sm`).
pub fn control_sm() -> f32 {
    number("control-sm", 28.0)
}

/// The height of a regular control (`control-md`).
pub fn control_md() -> f32 {
    number("control-md", 32.0)
}

/// The horizontal padding of a small button (`btn-pad-sm`).
pub fn button_pad_sm() -> f32 {
    number("btn-pad-sm", 10.0)
}

/// The horizontal padding of a regular button (`btn-pad-md`).
pub fn button_pad_md() -> f32 {
    number("btn-pad-md", 14.0)
}

/// The height of a badge (`badge-height`).
pub fn badge_height() -> f32 {
    number("badge-height", 20.0)
}

/// The minimum height of the app's top bar (`topbar-min`).
pub fn topbar_min() -> f32 {
    number("topbar-min", 48.0)
}

/// The height of a progress bar (`progress-height`).
pub fn progress_height() -> f32 {
    number("progress-height", 6.0)
}

/// The active tab background (`tab-active`), elevated above the muted track
/// in both light and dark appearances.
pub fn tab_active() -> AdaptiveColor {
    theme().color("tab-active").unwrap_or_else(|| theme().card)
}

/// Fast micro-transition duration in milliseconds (`motion-fast`).
pub fn motion_fast() -> f32 {
    number("motion-fast", 100.0)
}

/// Base transition duration in milliseconds (`motion-base`).
pub fn motion_base() -> f32 {
    number("motion-base", 160.0)
}

/// The text color on a `destructive` surface (`destructive-foreground`),
/// falling back to the primary foreground.
pub fn destructive_foreground() -> AdaptiveColor {
    theme()
        .color("destructive-foreground")
        .unwrap_or_else(|| theme().primary_foreground)
}

/// The semantic success color (`success`), used for completed downloads and ready states.
pub fn success() -> AdaptiveColor {
    theme().color("success").unwrap_or_else(|| theme().primary)
}

/// The keyboard's focus ring: a `ring` outline outside the control's edge.
///
/// Every interactive control applies it with
/// `.focus_visible(tokens::focus_ring)`; the guide requires a visible
/// focus-visible state, and NSH keeps a ring that would be clipped inside
/// the control instead.
pub fn focus_ring(style: StyleRefinement) -> StyleRefinement {
    style
        .outline(px(number("ring-width", 2.0)))
        .outline_color(move || theme().ring)
        .outline_offset(px(number("ring-offset", 2.0)))
}

/// The width of a switch's track (`switch-width`).
pub fn switch_width() -> f32 {
    number("switch-width", 34.0)
}

/// The height of a switch's track (`switch-height`).
pub fn switch_height() -> f32 {
    number("switch-height", 19.0)
}

/// The side of a switch's thumb (`switch-thumb`).
pub fn switch_thumb() -> f32 {
    number("switch-thumb", 15.0)
}

/// The inset of a switch's thumb inside its track (`switch-pad`).
pub fn switch_pad() -> f32 {
    number("switch-pad", 2.0)
}

/// The side of a small icon (`icon-sm`).
pub fn icon_sm() -> f32 {
    number("icon-sm", 14.0)
}

/// The side of a regular icon (`icon-md`).
pub fn icon_md() -> f32 {
    number("icon-md", 16.0)
}

/// The side of a checkbox's indicator (`checkbox-size`).
pub fn checkbox_size() -> f32 {
    number("checkbox-size", 16.0)
}

/// A checkbox indicator's corner radius (`radius-checkbox`).
pub fn radius_checkbox() -> Points {
    px(number("radius-checkbox", 4.0))
}

/// The height of a skeleton line (`skeleton-height`).
pub fn skeleton_height() -> f32 {
    number("skeleton-height", 12.0)
}

/// A skeleton block's corner radius (`radius-skeleton`).
pub fn radius_skeleton() -> Points {
    px(number("radius-skeleton", 4.0))
}

/// The side of an avatar (`avatar-size`).
pub fn avatar_size() -> f32 {
    number("avatar-size", 28.0)
}

/// The minimum height of a list row (`list-row-min`).
pub fn list_row_min() -> f32 {
    number("list-row-min", 36.0)
}

/// The padding inside a menu (`menu-pad`).
pub fn menu_pad() -> f32 {
    number("menu-pad", 4.0)
}

/// The height of a menu item (`menu-item-height`).
pub fn menu_item_height() -> f32 {
    number("menu-item-height", 30.0)
}

/// The width of a dialog panel (`dialog-width`).
pub fn dialog_width() -> f32 {
    number("dialog-width", 480.0)
}

/// The width of a sheet panel (`sheet-width`).
pub fn sheet_width() -> f32 {
    number("sheet-width", 440.0)
}

/// The width of the toast stack (`toast-width`).
pub fn toast_width() -> f32 {
    number("toast-width", 340.0)
}

/// The minimum width of a poster card (`card-width`).
pub fn card_width() -> f32 {
    number("card-width", 160.0)
}

/// The reference height of a poster card's cover (`cover-height`).
pub fn cover_height() -> f32 {
    number("cover-height", 220.0)
}

/// Line height for poster card titles (`card-title-line-height`).
pub fn card_title_line_height() -> f32 {
    number("card-title-line-height", 20.0)
}

/// Fixed 2-line box height for poster card titles (`card-title-height`) so
/// 1-line titles center vertically and metadata lines align across every row.
pub fn card_title_height() -> f32 {
    number("card-title-height", 40.0)
}

/// The widest the content column grows (`grid-max`).
pub fn grid_max() -> f32 {
    number("grid-max", 1440.0)
}

/// The widest a block of prose grows, for a readable measure (`prose-max`).
pub fn prose_max() -> f32 {
    number("prose-max", 720.0)
}

/// The line height of body prose (`prose-line-height`).
pub fn prose_line_height() -> f32 {
    number("prose-line-height", 21.0)
}

/// The width of the detail page's poster (`detail-cover-width`).
pub fn detail_cover_width() -> f32 {
    number("detail-cover-width", 200.0)
}

/// The height of the detail page's poster (`detail-cover-height`).
pub fn detail_cover_height() -> f32 {
    number("detail-cover-height", 280.0)
}

/// The scrim behind a dialog or a sheet (`scrim`): black at the theme's
/// opacity, so the content under it stays visible but recedes.
pub fn scrim() -> AdaptiveColor {
    theme().color("scrim").unwrap_or_else(|| theme().background)
}

/// The width of a poster thumbnail in a list (`poster-thumb-width`).
pub fn poster_thumb_width() -> f32 {
    number("poster-thumb-width", 64.0)
}

/// The height of a poster thumbnail in a list (`poster-thumb-height`).
pub fn poster_thumb_height() -> f32 {
    number("poster-thumb-height", 88.0)
}
