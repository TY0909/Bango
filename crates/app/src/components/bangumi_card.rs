//! A bangumi's poster card: cover, title and what the listing knows.

use bango_core::{Bangumi, BangumiKind, download::updated_label};
use nsh_core::prelude::*;

use crate::{shell::AppState, ui};

/// Display context for a poster card so views like weekday filters can omit
/// redundant metadata.
#[derive(Debug, Clone, Copy, Default)]
pub struct CardMetaOptions {
    /// Hide the broadcast weekday (e.g. when viewing a specific weekday tab).
    pub hide_day: bool,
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
    let mut cover = ui::poster(ui::PosterSize::Card)
        .element_ref(&cover_ref)
        .badge(badge);
    if let Some(url) = bangumi
        .cover_url
        .as_deref()
        .map(str::trim)
        .filter(|u| !u.is_empty())
    {
        let raw = url.to_owned();
        let app_state = use_context::<AppState>();
        cover = cover.src(move || {
            let origin = app_state
                .map(|s| s.media_origin())
                .unwrap_or(bango_core::api::BASE_URL);
            bango_core::api::thumbnail_url_for_origin(&raw, origin)
        });
    }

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

    ui::interactive_card(title.clone())
        .on_press(move || on_press(cover_ref))
        .child(cover)
        .child(ui::card_title(title))
        .child(
            ui::text(detail)
                .size(ui::TextSize::Xs)
                .tone(ui::TextTone::Muted)
                .truncate(),
        )
}

/// A fluid skeleton placeholder matching [`bangumi_card_hero`] inside `ui::poster_grid`.
pub fn skeleton_card() -> impl IntoElement {
    view()
        .w_full()
        .flex_col()
        .gap_2()
        .p_2()
        .child(ui::poster(ui::PosterSize::Card).skeleton(true))
        .child(ui::skeleton())
        .child(ui::skeleton())
}
