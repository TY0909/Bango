//! The home page: the season in progress, organized by weekday starting on today.

use bango_core::{ApiError, Bangumi, Weekday};
use nsh_core::geometry::px;
use nsh_core::prelude::*;

use crate::{
    components::{
        bangumi_card::{CardMetaOptions, bangumi_card_hero, poster_grid, skeleton_card},
        error_card::error_card,
    },
    data,
    shell::AppState,
    ui,
    ui::tokens,
};

/// The season in progress, with its loading, error and empty states.
pub fn page(state: AppState) -> impl IntoElement {
    let home = resource(
        || Some(()),
        |_, _| async move { data::catalog::home().await },
    );
    let active_day = signal(Weekday::today());
    scroll().size_full().w_full().child(
        view().w_full().items_center().p_6().child(
            view()
                .w_full()
                .max_w(px(tokens::grid_max()))
                .gap_6()
                .flex_col()
                .child(content(state, home, active_day)),
        ),
    )
}

/// The listing, or what stands in for it.
fn content(
    state: AppState,
    home: Resource<Vec<Bangumi>, ApiError>,
    active_day: Signal<Weekday>,
) -> impl IntoElement {
    view()
        .flex_col()
        .gap_4()
        .child(when(
            move || home.loading() && home.get().is_none(),
            skeleton_grid,
        ))
        .child(when(
            move || home.error().is_some(),
            move || {
                error_card(
                    move || {
                        home.error()
                            .map(|error| error.to_string())
                            .unwrap_or_default()
                    },
                    move || home.refetch(),
                )
            },
        ))
        .child(when(
            move || home.get().is_some_and(|items| items.is_empty()),
            || {
                ui::empty_state(
                    ui::IconName::List,
                    "本季还没有新番",
                    "当前季度还没有收录新番作品。",
                )
            },
        ))
        .child(when(
            move || home.get().is_some_and(|items| !items.is_empty()),
            move || {
                let tabs = Weekday::ALL
                    .iter()
                    .map(|day| ui::tab(day.key(), day.short_label()))
                    .collect();
                view()
                    .flex_col()
                    .gap_4()
                    .child(view().flex_row().child(ui::tabs(
                        tabs,
                        move || SharedString::from(active_day.get().key()),
                        move |key| {
                            if let Some(day) = Weekday::from_key(key) {
                                active_day.set(day);
                            }
                        },
                    )))
                    .child(dynamic(move || {
                        let day = active_day.get();
                        let items = home
                            .get()
                            .unwrap_or_default()
                            .into_iter()
                            .filter(|bangumi| bangumi.broadcast_day == Some(day))
                            .collect::<Vec<_>>();
                        if items.is_empty() {
                            return ui::empty_state(
                                ui::IconName::List,
                                "这一天没有新番",
                                "换一个日期看看其他新番。",
                            )
                            .into_element();
                        }
                        grid(state, items).into_element()
                    }))
            },
        ))
}

/// The poster cards, flowing evenly across the available width.
fn grid(state: AppState, items: Vec<Bangumi>) -> impl IntoElement {
    let options = CardMetaOptions { hide_day: true };
    poster_grid().children(items.into_iter().map(move |bangumi| {
        let id = bangumi.id;
        let preview = bangumi.clone();
        bangumi_card_hero(
            bangumi,
            options,
            move || {
                let new_count = state.bangumi_new_episode_count(id);
                if new_count > 0 {
                    Some((format!("{new_count} 新"), ui::BadgeTone::Success))
                } else if state.is_bangumi_subscribed(id) {
                    Some(("已订阅".to_owned(), ui::BadgeTone::Neutral))
                } else {
                    None
                }
            },
            move |cover_ref| state.open_detail_from(&preview, cover_ref),
        )
    }))
}

/// Placeholder cards while the listing loads.
fn skeleton_grid() -> impl IntoElement {
    poster_grid().children((0..8).map(|_| skeleton_card()))
}
