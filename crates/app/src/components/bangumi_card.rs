//! A bangumi's poster card: cover, title and what the listing knows.

use bango_core::{Bangumi, BangumiKind, download::updated_label};
use nsh_base::theme;
use nsh_core::element::{FontWeight, ResizeMode};
use nsh_core::geometry::px;
use nsh_core::prelude::*;

use crate::{
    shell::AppState,
    ui::{self, tokens},
};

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

/// A card for `bangumi` that captures its cover's [`ElementRef`] and passes it
/// to `on_press` for shared-element Hero transitions.
pub fn bangumi_card_hero(
    bangumi: Bangumi,
    options: CardMetaOptions,
    badge: impl Fn() -> Option<(String, ui::BadgeTone)> + 'static,
    on_press: impl Fn(ElementRef) + 'static,
) -> impl IntoElement {
    let cover_ref = element_ref();
    let title = bangumi.title.clone();
    let cover = poster_cover_badged_ref(bangumi.cover_url.as_deref(), Some(&cover_ref), badge);
    let kind = bangumi.kind;
    let updated = bangumi.updated_at.as_deref().map(updated_label);
    let season = bangumi.seasons.first().map(|s| s.label());
    let day = if kind == BangumiKind::Movie || options.hide_day {
        None
    } else {
        bangumi.broadcast_day.map(|day| day.label())
    };
    let tail = updated.as_deref().or(season.as_deref());
    let detail = [Some(kind.label()), day, tail]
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
        .on_press(move || on_press(cover_ref))
        .focus_visible(ui::focus_ring)
        .hover(|style| style.bg(move || theme().accent))
        .active(|style| style.opacity(0.85))
        .child(cover)
        .child(card_title_slot(title))
        .child(
            text(detail)
                .text_xs()
                .truncate()
                .text_color(move || theme().muted_foreground),
        )
}

/// Fixed 2-line height title container vertically centering 1-line titles so
/// bottom metadata aligns consistently across every card row.
pub fn card_title_slot(title: impl Into<SharedString>) -> impl IntoElement {
    let title: SharedString = title.into();
    view()
        .w_full()
        .h(px(tokens::card_title_height()))
        .justify_center()
        .child(
            text(title)
                .text_sm()
                .line_height(px(tokens::card_title_line_height()))
                .font_weight(FontWeight::MEDIUM)
                .number_of_lines(2)
                .text_color(move || theme().foreground),
        )
}

/// A badged poster cover with an optional [`ElementRef`] attached to the image box.
pub fn poster_cover_badged_ref(
    cover_url: Option<&str>,
    cover_ref: Option<&ElementRef>,
    badge: impl Fn() -> Option<(String, ui::BadgeTone)> + 'static,
) -> impl IntoElement {
    view()
        .relative()
        .w_full()
        .child(poster_cover_ref(cover_url, cover_ref))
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

/// A fluid skeleton placeholder matching [`bangumi_card_hero`] inside [`poster_grid`].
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

fn poster_cover_ref(cover_url: Option<&str>, cover_ref: Option<&ElementRef>) -> impl IntoElement {
    let mut frame = view()
        .w_full()
        .aspect_ratio(tokens::card_width() / tokens::cover_height())
        .rounded(tokens::radius())
        .overflow_hidden()
        .border_1()
        .border_color(move || theme().border)
        .items_center()
        .justify_center()
        .bg(move || theme().muted);
    if let Some(handle) = cover_ref {
        frame = frame.element_ref(handle);
    }
    match cover_url.map(str::trim).filter(|u| !u.is_empty()) {
        Some(url) => {
            let raw = url.to_owned();
            let app_state = use_context::<AppState>();
            frame.child(
                image(move || {
                    let origin = app_state
                        .map(|s| s.media_origin())
                        .unwrap_or(bango_core::api::BASE_URL);
                    bango_core::api::thumbnail_url_for_origin(&raw, origin)
                })
                .size_full()
                .object_fit(ResizeMode::Cover)
                .fade_duration(tokens::motion_base()),
            )
        }
        None => frame.child(poster_placeholder()),
    }
}

/// Clean placeholder shown inside poster frames when a bangumi has no cover image.
pub fn poster_placeholder() -> impl IntoElement {
    view()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_2()
        .child(
            ui::icon(ui::IconName::Film)
                .size(ui::IconSize::Md)
                .tone(ui::IconTone::Muted),
        )
        .child(
            text("暂无封面")
                .text_xs()
                .text_color(move || theme().muted_foreground),
        )
}
