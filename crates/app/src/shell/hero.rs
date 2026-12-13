//! Shared-element Hero transition overlay: expands from the clicked poster
//! card cleanly to fill the viewport while flying the cover image into the
//! destination page's large poster slot, and reverses on dismissal.

use nsh_base::theme;
use nsh_core::TransformKind;
use nsh_core::element::ResizeMode;
use nsh_core::geometry::px;
use nsh_core::prelude::*;

use crate::{shell::AppState, ui, ui::tokens};

/// Measured box coordinates in root-window points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeroRect {
    /// Left offset in window points.
    pub x: f32,
    /// Top offset in window points.
    pub y: f32,
    /// Box width in points.
    pub width: f32,
    /// Box height in points.
    pub height: f32,
}

/// Direction of an in-flight Hero transition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeroDirection {
    /// Expanding from a grid poster card into a detail or downloads page.
    Enter,
    /// Collapsing back to the grid poster card when dismissing the page.
    Exit,
}

/// Stored source coordinates and preview metadata so popping the route can
/// animate cleanly back to the originating poster card.
#[derive(Debug, Clone, PartialEq)]
pub struct HeroOrigin {
    /// Measured origin poster rectangle inside the root window.
    pub from: HeroRect,
    /// Cover thumbnail URL to fly back on dismissal.
    pub cover_url: Option<String>,
    /// Window dimensions `(width, height)` in points at launch time.
    pub viewport: (f32, f32),
}

/// Instant header preview data carried with a Detail route so the destination
/// displays its cover/title immediately before the network fetch resolves.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BangumiPreview {
    /// Title shown immediately while the detail payload loads.
    pub title: String,
    /// Optional thumbnail URL matching the clicked card's cover.
    pub cover_url: Option<String>,
}

/// Active shared-element flight rendered above the navigation stack.
#[derive(Debug, Clone, PartialEq)]
pub struct HeroFlight {
    /// Unique monotonic sequence id to prevent stale callbacks clearing newer flights.
    pub id: u64,
    /// Destination/source route key (`detail-<id>` or `downloads-<id>-<group>`).
    pub target_route: String,
    /// Enter or exit transition.
    pub direction: HeroDirection,
    /// Measured origin poster rectangle inside the root window.
    pub from: HeroRect,
    /// Computed destination large-poster rectangle inside the root window.
    pub to: HeroRect,
    /// Window dimensions `(width, height)` in points at launch time.
    pub viewport: (f32, f32),
    /// Cover thumbnail URL to fly cleanly between frames.
    pub cover_url: Option<String>,
}

/// Computes the exact destination poster rectangle inside `detail.rs` and
/// `subscription_downloads.rs` for a window of width `viewport_width`.
pub fn compute_detail_poster_rect(viewport_width: f32) -> HeroRect {
    compute_detail_poster_rect_with_metrics(
        viewport_width,
        tokens::topbar_min(),
        tokens::grid_max(),
        tokens::detail_cover_width(),
        tokens::detail_cover_height(),
    )
}

fn compute_detail_poster_rect_with_metrics(
    viewport_width: f32,
    topbar_min: f32,
    grid_max: f32,
    cover_width: f32,
    cover_height: f32,
) -> HeroRect {
    // Both secondary pages render: secondary_header (topbar_min + 1px separator) + p_6 (24px)
    // around a centered max_w(grid_max) container whose first child starts at the top-left.
    let avail = (viewport_width - 48.0).max(0.0);
    let inner = avail.min(grid_max);
    let x = 24.0 + (avail - inner) * 0.5;
    let y = topbar_min + 25.0;
    HeroRect {
        x,
        y,
        width: cover_width,
        height: cover_height,
    }
}

/// Full-window non-interactive overlay driving active Hero transitions.
pub fn hero_overlay(state: AppState) -> impl IntoElement {
    view()
        .absolute()
        .inset_0()
        .pointer_events(PointerEvents::None)
        .child(dynamic(move || {
            let Some(flight) = state.active_hero() else {
                return view().into_element();
            };

            let (start, target, spring) = match flight.direction {
                HeroDirection::Enter => (0.0_f32, 1.0_f32, Spring::new(340.0).damping_ratio(0.92)),
                HeroDirection::Exit => (1.0_f32, 0.0_f32, Spring::new(250.0).damping_ratio(0.96)),
            };
            let p = animated_value(start);
            let anim = p;
            let id = flight.id;
            spawn(async move {
                anim.spring(target, spring).await;
                state.finish_hero(id);
            });

            let (ww, wh) = (flight.viewport.0.max(1.0), flight.viewport.1.max(1.0));
            let sx_ratio = (flight.from.width / ww).clamp(0.05, 1.0);
            let sy_ratio = (flight.from.height / wh).clamp(0.05, 1.0);

            let surface_opacity = match flight.direction {
                HeroDirection::Enter => {
                    p.interpolate(&[0.0, 0.16, 0.78, 1.0], &[0.92, 1.0, 1.0, 0.0])
                }
                HeroDirection::Exit => {
                    p.interpolate(&[0.0, 0.15, 0.85, 1.0], &[0.0, 0.88, 0.96, 1.0])
                }
            };

            let expanding_surface = view()
                .absolute()
                .top_0()
                .left_0()
                .w(px(ww))
                .h(px(wh))
                .origin_top_left()
                .rounded(tokens::radius_card())
                .bg(move || theme().background)
                .bind_translate_x(&p.interpolate(&[0.0, 1.0], &[flight.from.x, 0.0]))
                .bind_translate_y(&p.interpolate(&[0.0, 1.0], &[flight.from.y, 0.0]))
                .bind_transform(
                    TransformKind::ScaleX,
                    &p.interpolate(&[0.0, 1.0], &[sx_ratio, 1.0]),
                )
                .bind_transform(
                    TransformKind::ScaleY,
                    &p.interpolate(&[0.0, 1.0], &[sy_ratio, 1.0]),
                )
                .bind_opacity(&surface_opacity);

            let (dw, dh) = (flight.to.width.max(1.0), flight.to.height.max(1.0));
            let psx = (flight.from.width / dw).clamp(0.05, 2.0);
            let psy = (flight.from.height / dh).clamp(0.05, 2.0);
            let poster_opacity = match flight.direction {
                HeroDirection::Enter => p.interpolate(&[0.0, 1.0], &[1.0, 1.0]),
                HeroDirection::Exit => p.interpolate(&[0.0, 0.12, 1.0], &[0.0, 1.0, 1.0]),
            };

            let mut poster = view()
                .absolute()
                .top_0()
                .left_0()
                .w(px(dw))
                .h(px(dh))
                .origin_top_left()
                .rounded(tokens::radius_card())
                .border_1()
                .border_color(move || theme().border)
                .overflow_hidden()
                .items_center()
                .justify_center()
                .bg(move || theme().muted);

            poster = match flight
                .cover_url
                .as_deref()
                .map(str::trim)
                .filter(|u| !u.is_empty())
            {
                Some(url) => {
                    let raw = url.to_owned();
                    poster.child(
                        image(move || state.thumbnail_url(&raw))
                            .size_full()
                            .object_fit(ResizeMode::Cover),
                    )
                }
                None => poster.child(
                    ui::icon(ui::IconName::List)
                        .size(ui::IconSize::Md)
                        .tone(ui::IconTone::Muted),
                ),
            };

            let flying_poster = poster
                .bind_translate_x(&p.interpolate(&[0.0, 1.0], &[flight.from.x, flight.to.x]))
                .bind_translate_y(&p.interpolate(&[0.0, 1.0], &[flight.from.y, flight.to.y]))
                .bind_transform(
                    TransformKind::ScaleX,
                    &p.interpolate(&[0.0, 1.0], &[psx, 1.0]),
                )
                .bind_transform(
                    TransformKind::ScaleY,
                    &p.interpolate(&[0.0, 1.0], &[psy, 1.0]),
                )
                .bind_opacity(&poster_opacity);

            view()
                .size_full()
                .child(expanding_surface)
                .child(flying_poster)
                .into_element()
        }))
}

#[cfg(test)]
mod tests {
    use super::compute_detail_poster_rect_with_metrics;

    #[test]
    fn computes_destination_poster_rect_across_desktop_widths() {
        let narrow = compute_detail_poster_rect_with_metrics(1120.0, 48.0, 1440.0, 200.0, 280.0);
        assert_eq!(narrow.x, 24.0);
        assert_eq!(narrow.y, 73.0);
        assert_eq!(narrow.width, 200.0);
        assert_eq!(narrow.height, 280.0);

        let grid_exact =
            compute_detail_poster_rect_with_metrics(1488.0, 48.0, 1440.0, 200.0, 280.0);
        assert_eq!(grid_exact.x, 24.0);

        let wide = compute_detail_poster_rect_with_metrics(1920.0, 48.0, 1440.0, 200.0, 280.0);
        // avail = 1872, inner = 1440 -> x = 24 + (1872 - 1440)/2 = 240.0
        assert_eq!(wide.x, 240.0);
        assert_eq!(wide.y, 73.0);
    }
}
