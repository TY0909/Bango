//! A bangumi's poster card: cover, title and what the listing knows.

use bango_core::{Bangumi, BangumiKind, api::thumbnail_url, download::updated_label};
use nsh_base::theme;
use nsh_core::element::{FontWeight, ResizeMode};
use nsh_core::prelude::*;

use crate::ui::{self, tokens};

/// Display context for a poster card so views like weekday filters can omit
/// redundant metadata.
#[derive(Debug, Clone, Copy, Default)]
pub struct CardMetaOptions {
    /// Hide the broadcast weekday (e.g. when viewing a specific weekday tab).
    pub hide_day: bool,
}

/// A responsive fluid poster grid whose columns fill the available width evenly
/// starting at `card-width` (`160px` minimum).
pub fn poster_grid() -> View {
    let min_w = tokens::card_width() as u32;
    view()
        .w_full()
        .grid()
        .grid_template_columns(format!("repeat(auto-fill, minmax({min_w}px, 1fr))"))
        .gap_x_5()
        .gap_y_6()
}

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
    bangumi_card_with_options(bangumi, CardMetaOptions::default(), badge, on_press)
}

/// A card for `bangumi` with display options and an optional reactive corner badge.
pub fn bangumi_card_with_options(
    bangumi: Bangumi,
    options: CardMetaOptions,
    badge: impl Fn() -> Option<(String, ui::BadgeTone)> + 'static,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    let title = bangumi.title.clone();
    let cover = poster_cover_badged(bangumi.cover_url.as_deref(), badge);
    let kind = bangumi.kind;
    let updated = bangumi.updated_at.as_deref().map(updated_label);
    let day = if kind == BangumiKind::Movie || options.hide_day {
        None
    } else {
        bangumi.broadcast_day.map(|day| day.label())
    };
    let detail = [Some(kind.label()), day, updated.as_deref()]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" · ");

    nsh_base::button()
        .w_full()
        .flex_col()
        .items_stretch()
        .gap_2()
        .p_2()
        .rounded(tokens::radius_card())
        .accessibility_label(title.clone())
        .on_press(on_press)
        .focus_visible(ui::focus_ring)
        .transition()
        .duration(tokens::motion_fast())
        .ease_out()
        .hover(|style| style.bg(move || theme().accent))
        .active(|style| style.opacity(0.85))
        .child(cover)
        .child(
            text(title)
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .number_of_lines(2)
                .text_color(move || theme().foreground),
        )
        .child(
            text(detail)
                .text_xs()
                .truncate()
                .text_color(move || theme().muted_foreground),
        )
}

/// A poster cover with an optional reactive corner badge aligned to `radius-badge`.
pub fn poster_cover_badged(
    cover_url: Option<&str>,
    badge: impl Fn() -> Option<(String, ui::BadgeTone)> + 'static,
) -> impl IntoElement {
    view()
        .relative()
        .w_full()
        .child(poster_cover(cover_url))
        .child(dynamic(move || match badge() {
            Some((label, tone)) => view()
                .absolute()
                .top_2()
                .right_2()
                .rounded(tokens::radius_badge())
                .bg(move || theme().background)
                .child(ui::badge(label, tone))
                .into_element(),
            None => view().into_element(),
        }))
}

/// A fluid skeleton placeholder matching [`bangumi_card`] inside [`poster_grid`].
pub fn skeleton_card() -> impl IntoElement {
    view()
        .w_full()
        .flex_col()
        .gap_2()
        .p_2()
        .child(
            view()
                .w_full()
                .aspect_ratio(tokens::card_width() / tokens::cover_height())
                .rounded(tokens::radius())
                .bg(move || theme().muted),
        )
        .child(ui::skeleton())
        .child(ui::skeleton())
}

/// The poster: a lightweight WebP thumbnail when available, a quiet bordered block otherwise.
pub fn poster_cover(cover_url: Option<&str>) -> impl IntoElement {
    let frame = view()
        .w_full()
        .aspect_ratio(tokens::card_width() / tokens::cover_height())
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
                .fade_duration(tokens::motion_base()),
        ),
        None => frame.child(
            ui::icon(ui::IconName::List)
                .size(ui::IconSize::Md)
                .tone(ui::IconTone::Muted),
        ),
    }
}
