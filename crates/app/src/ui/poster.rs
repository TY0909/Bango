//! Poster frames, placeholders, fluid grids, and Hero transition surfaces.

use nsh_base::theme;
use nsh_core::element::ResizeMode;
use nsh_core::geometry::px;
use nsh_core::prelude::*;

use crate::ui::{
    badge::{BadgeTone, badge},
    icon::{IconName, IconSize, IconTone, icon},
    tokens,
    typography::{TextSize, TextTone, TextWeight, text as ui_text},
};

/// Poster frame dimensions and rounding by context.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PosterSize {
    /// Fluid card cover preserving the `card-width : cover-height` ratio.
    #[default]
    Card,
    /// Fixed large cover on detail and subscription downloads pages.
    Detail,
}

type BadgeSource = Box<dyn Fn() -> Option<(String, BadgeTone)>>;

/// A themed poster cover frame supporting reactive image URLs, empty
/// placeholders, skeleton states, optional floating badges, and Hero visibility
/// hiding.
pub struct Poster {
    size: PosterSize,
    src: Option<Box<dyn Fn() -> String>>,
    skeleton: bool,
    element_ref: Option<ElementRef>,
    hidden_when: Option<Box<dyn Fn() -> bool>>,
    badge: Option<BadgeSource>,
}

/// Creates a poster frame at `size`.
pub fn poster(size: PosterSize) -> Poster {
    Poster {
        size,
        src: None,
        skeleton: false,
        element_ref: None,
        hidden_when: None,
        badge: None,
    }
}

impl Poster {
    /// Sets a reactive image URL source for the cover.
    pub fn src(mut self, src: impl Fn() -> String + 'static) -> Self {
        self.src = Some(Box::new(src));
        self
    }

    /// Renders a borderless muted skeleton block instead of a cover or placeholder.
    pub fn skeleton(mut self, skeleton: bool) -> Self {
        self.skeleton = skeleton;
        self
    }

    /// Attaches an [`ElementRef`] to the inner poster frame (e.g. for Hero measurement).
    pub fn element_ref(mut self, handle: &ElementRef) -> Self {
        self.element_ref = Some(*handle);
        self
    }

    /// Fades the poster frame to `0.0` opacity while `pred()` is true.
    pub fn hidden_when(mut self, pred: impl Fn() -> bool + 'static) -> Self {
        self.hidden_when = Some(Box::new(pred));
        self
    }

    /// Overlays a reactive semantic badge at the top-right corner of the poster.
    pub fn badge(mut self, badge: impl Fn() -> Option<(String, BadgeTone)> + 'static) -> Self {
        self.badge = Some(Box::new(badge));
        self
    }
}

impl IntoElement for Poster {
    fn into_element(self) -> AnyElement {
        let mut frame = match self.size {
            PosterSize::Card => view()
                .w_full()
                .aspect_ratio(tokens::card_width() / tokens::cover_height())
                .rounded(tokens::radius()),
            PosterSize::Detail => view()
                .w(px(tokens::detail_cover_width()))
                .h(px(tokens::detail_cover_height()))
                .flex_shrink(0.0)
                .rounded(tokens::radius_card()),
        }
        .bg(move || theme().muted);

        if let Some(handle) = self.element_ref {
            frame = frame.element_ref(&handle);
        }
        if let Some(hidden_when) = self.hidden_when {
            frame = frame.opacity(move || if hidden_when() { 0.0_f32 } else { 1.0_f32 });
        }

        if !self.skeleton {
            frame = frame
                .overflow_hidden()
                .border_1()
                .border_color(move || theme().border)
                .items_center()
                .justify_center();
            frame = match self.src {
                Some(src) => frame.child(
                    image(src)
                        .size_full()
                        .object_fit(ResizeMode::Cover)
                        .fade_duration(tokens::motion_base()),
                ),
                None => frame.child(poster_placeholder()),
            };
        }

        match self.badge {
            Some(badge_fn) => view()
                .relative()
                .w_full()
                .child(frame)
                .child(dynamic(move || match badge_fn() {
                    Some((label, tone)) => view()
                        .absolute()
                        .top_2()
                        .right_2()
                        .rounded(tokens::radius_badge())
                        .bg(move || theme().background)
                        .child(badge(label, tone))
                        .into_element(),
                    None => view().into_element(),
                }))
                .into_element(),
            None => frame.into_element(),
        }
    }
}

/// Placeholder displayed inside a poster frame when a bangumi has no cover.
pub fn poster_placeholder() -> impl IntoElement {
    view()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_2()
        .child(
            icon(IconName::Film)
                .size(IconSize::Md)
                .tone(IconTone::Muted),
        )
        .child(ui_text("暂无封面").size(TextSize::Xs).tone(TextTone::Muted))
}

/// Fixed 2-line height title container vertically centering 1-line titles so
/// metadata below poster cards stays aligned across every grid row.
pub fn card_title(title: impl Into<SharedString>) -> impl IntoElement {
    view()
        .w_full()
        .h(px(tokens::card_title_height()))
        .justify_center()
        .child(
            ui_text(title.into())
                .size(TextSize::CardTitle)
                .weight(TextWeight::Medium)
                .max_lines(2),
        )
}

/// Responsive fluid poster grid filling columns evenly from `card-width`.
pub fn poster_grid() -> View {
    let min_w = tokens::card_width() as u32;
    view()
        .w_full()
        .grid()
        .grid_template_columns(format!("repeat(auto-fill, minmax({min_w}px, 1fr))"))
        .gap_x_5()
        .gap_y_6()
}

/// Responsive fluid tile grid used for downloaded episodes.
pub fn tile_grid() -> View {
    let min_w = tokens::card_width() as u32;
    view()
        .w_full()
        .grid()
        .grid_template_columns(format!("repeat(auto-fill, minmax({min_w}px, 1fr))"))
        .gap_3()
}

/// Token metrics `(topbar_min, grid_max, detail_cover_width, detail_cover_height)`
/// used by Hero geometry calculation.
pub fn detail_poster_layout_metrics() -> (f32, f32, f32, f32) {
    (
        tokens::topbar_min(),
        tokens::grid_max(),
        tokens::detail_cover_width(),
        tokens::detail_cover_height(),
    )
}

/// Expanding background backdrop used during a Hero transition.
pub fn hero_backdrop(width: f32, height: f32) -> View {
    view()
        .absolute()
        .top_0()
        .left_0()
        .w(px(width))
        .h(px(height))
        .origin_top_left()
        .rounded(tokens::radius_card())
        .bg(move || theme().background)
}

/// Flying poster box rendered above the navigation stack during a Hero transition.
pub fn hero_poster(width: f32, height: f32, src: Option<Box<dyn Fn() -> String>>) -> View {
    let frame = view()
        .absolute()
        .top_0()
        .left_0()
        .w(px(width))
        .h(px(height))
        .origin_top_left()
        .rounded(tokens::radius_card())
        .border_1()
        .border_color(move || theme().border)
        .overflow_hidden()
        .items_center()
        .justify_center()
        .bg(move || theme().muted);
    match src {
        Some(src) => frame.child(image(src).size_full().object_fit(ResizeMode::Cover)),
        None => frame.child(poster_placeholder()),
    }
}
