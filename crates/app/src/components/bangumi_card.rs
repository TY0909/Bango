//! A bangumi's poster card: cover, title and what the listing knows.

use bango_core::{Bangumi, api::thumbnail_url};
use nsh_base::theme;
use nsh_core::element::{FontWeight, ResizeMode};
use nsh_core::geometry::px;
use nsh_core::prelude::*;

use crate::ui::{self, tokens};

/// A card for `bangumi`; `on_press` opens it.
pub fn bangumi_card(bangumi: Bangumi, on_press: impl Fn() + 'static) -> impl IntoElement {
    bangumi_card_marked(bangumi, || None, on_press)
}

/// A card for `bangumi` with an optional reactive corner badge (for example
/// `"已订阅"` or `"2 新"`).
pub fn bangumi_card_marked(
    bangumi: Bangumi,
    badge: impl Fn() -> Option<(String, ui::BadgeTone)> + 'static,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    let title = bangumi.title.clone();
    let cover = view()
        .relative()
        .w_full()
        .child(poster_cover(bangumi.cover_url.as_deref()))
        .child(dynamic(move || match badge() {
            Some((label, tone)) => view()
                .absolute()
                .top_2()
                .right_2()
                .rounded(tokens::radius())
                .bg(move || theme().background)
                .child(ui::badge(label, tone))
                .into_element(),
            None => view().into_element(),
        }));
    let kind = bangumi.kind;
    let updated = bangumi.updated_at.clone();
    let day = bangumi.broadcast_day.map(|day| day.label());

    let updated = updated.as_deref().map(updated_label);
    let detail = [Some(kind.label()), day, updated.as_deref()]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" · ");

    nsh_base::button()
        .w(px(tokens::card_width()))
        .flex_col()
        .items_stretch()
        .gap_2()
        .p_2()
        .rounded(tokens::radius_card())
        .accessibility_label(title.clone())
        .on_press(on_press)
        .focus_visible(ui::focus_ring)
        .hover(|style| style.bg(move || theme().accent))
        .active(|style| style.opacity(0.85))
        .child(cover)
        .child(
            text(title)
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .truncate()
                .text_color(move || theme().foreground),
        )
        .child(
            text(detail)
                .text_xs()
                .truncate()
                .text_color(move || theme().muted_foreground),
        )
}

/// Timestamps arrive as `2026-11-21T18:08:27.109`; a card shows the month and day.
fn updated_label(timestamp: &str) -> String {
    let date = timestamp.get(..10).unwrap_or(timestamp);
    match date.get(5..) {
        Some(month_day) if date.len() == 10 => format!("更新 {month_day}"),
        _ => format!("更新 {date}"),
    }
}

/// The poster: a lightweight WebP thumbnail when available, a quiet bordered block otherwise.
pub fn poster_cover(cover_url: Option<&str>) -> impl IntoElement {
    let frame = view()
        .w_full()
        .h(px(tokens::cover_height()))
        .rounded(tokens::radius())
        .overflow_hidden()
        .border_1()
        .border_color(move || theme().border)
        .items_center()
        .justify_center()
        .bg(move || theme().muted);
    match cover_url {
        Some(url) => frame.child(
            image(thumbnail_url(url))
                .size_full()
                .object_fit(ResizeMode::Cover)
                .fade_duration(120.0),
        ),
        None => frame.child(
            ui::icon(ui::IconName::List)
                .size(ui::IconSize::Md)
                .tone(ui::IconTone::Muted),
        ),
    }
}
