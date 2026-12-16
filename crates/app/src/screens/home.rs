//! The home page: the season in progress, organized by weekday starting on today,
//! plus a dedicated theatrical movie tab.

use bango_core::{ApiError, Bangumi, BangumiKind, Weekday};
use nsh_core::prelude::*;

use crate::{
    components::{
        bangumi_card::{CardMetaOptions, bangumi_card_hero, skeleton_card},
        error_card::error_card,
    },
    shell::AppState,
    ui,
};

/// Active filter tab on the home listing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HomeTab {
    Day(Weekday),
    Movie,
}

impl HomeTab {
    const ALL: [Self; 8] = [
        Self::Day(Weekday::Mon),
        Self::Day(Weekday::Tue),
        Self::Day(Weekday::Wed),
        Self::Day(Weekday::Thu),
        Self::Day(Weekday::Fri),
        Self::Day(Weekday::Sat),
        Self::Day(Weekday::Sun),
        Self::Movie,
    ];

    const fn key(self) -> &'static str {
        match self {
            Self::Day(day) => day.key(),
            Self::Movie => "movie",
        }
    }

    const fn label(self) -> &'static str {
        match self {
            Self::Day(day) => day.short_label(),
            Self::Movie => "剧场版",
        }
    }

    fn from_key(key: &str) -> Option<Self> {
        match key {
            "movie" => Some(Self::Movie),
            _ => Weekday::from_key(key).map(Self::Day),
        }
    }

    fn matches(self, bangumi: &Bangumi) -> bool {
        match self {
            // Mikan tags movies with `星期日`; keep them isolated under 剧场版.
            Self::Day(day) => {
                bangumi.kind != BangumiKind::Movie && bangumi.broadcast_day == Some(day)
            }
            Self::Movie => bangumi.kind == BangumiKind::Movie,
        }
    }
}

/// The season in progress, with local-first cache, background TTL refresh,
/// and loading/error/empty states.
pub fn page(state: AppState) -> impl IntoElement {
    let (cached_items, initial_fresh) = state.cached_home();
    let refresh_tick = signal(0_u64);
    let handle = set_interval(
        std::time::Duration::from_secs(bango_core::home_cache::HOME_CACHE_TTL_SECS as u64),
        move || refresh_tick.update(|n| *n = n.wrapping_add(1)),
    );
    cleanup(move || handle.cancel());

    let home = if let Some(initial) = cached_items {
        resource_with_value(
            initial,
            move || {
                let tick = refresh_tick.get();
                (!initial_fresh || tick > 0).then_some(tick)
            },
            move |_, _| async move {
                let items = state.catalog().home().await?;
                state.save_home_season(&items);
                Ok(items)
            },
        )
    } else {
        resource(
            move || Some(refresh_tick.get()),
            move |_, _| async move {
                let items = state.catalog().home().await?;
                state.save_home_season(&items);
                Ok(items)
            },
        )
    };
    let active_tab = signal(HomeTab::Day(Weekday::today()));
    scroll().size_full().w_full().child(
        view().w_full().items_center().p_6().child(
            ui::page_container()
                .gap_6()
                .child(content(state, home, active_tab)),
        ),
    )
}

/// The listing, or what stands in for it.
fn content(
    state: AppState,
    home: Resource<Vec<Bangumi>, ApiError>,
    active_tab: Signal<HomeTab>,
) -> impl IntoElement {
    let visible_items = computed(move || {
        let tab = active_tab.get();
        home.get()
            .unwrap_or_default()
            .into_iter()
            .filter(|bangumi| tab.matches(bangumi))
            .collect::<Vec<_>>()
    });
    view()
        .flex_col()
        .gap_4()
        .child(when(
            move || home.loading() && home.get().is_none(),
            skeleton_grid,
        ))
        .child(when(
            move || home.error().is_some() && home.get().is_none(),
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
                let tabs = HomeTab::ALL
                    .iter()
                    .map(|tab| ui::tab(tab.key(), tab.label()))
                    .collect();
                view()
                    .flex_col()
                    .gap_4()
                    .child(view().flex_row().child(ui::tabs(
                        tabs,
                        move || SharedString::from(active_tab.get().key()),
                        move |key| {
                            if let Some(tab) = HomeTab::from_key(key) {
                                active_tab.set(tab);
                            }
                        },
                    )))
                    .child(when(
                        move || {
                            visible_items.with(Vec::is_empty) && active_tab.get() == HomeTab::Movie
                        },
                        || {
                            ui::empty_state(
                                ui::IconName::List,
                                "当前没有剧场版",
                                "本季暂未收录剧场版作品。",
                            )
                        },
                    ))
                    .child(when(
                        move || {
                            visible_items.with(Vec::is_empty)
                                && matches!(active_tab.get(), HomeTab::Day(_))
                        },
                        || {
                            ui::empty_state(
                                ui::IconName::List,
                                "这一天没有新番",
                                "换一个日期看看其他新番。",
                            )
                        },
                    ))
                    .child(when(
                        move || !visible_items.with(Vec::is_empty),
                        move || grid(state, visible_items),
                    ))
            },
        ))
}

/// The poster cards, keyed by [`BangumiId`] and displayed metadata so
/// unchanged cards preserve their textures while updated items refresh cleanly.
fn grid(state: AppState, items: Memo<Vec<Bangumi>>) -> impl IntoElement {
    let options = CardMetaOptions { hide_day: true };
    ui::poster_grid().child(each(
        move || items.get(),
        |bangumi: &Bangumi| {
            (
                bangumi.id,
                bangumi.title.clone(),
                bangumi.cover_url.clone(),
                bangumi.updated_at.clone(),
            )
        },
        move |bangumi, _| {
            let item = bangumi.get_untracked();
            let id = item.id;
            let preview = item.clone();
            bangumi_card_hero(
                state,
                item,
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
                move |cover_ref| state.nav().open_detail_from(&preview, cover_ref),
            )
        },
    ))
}

/// Placeholder cards while the listing loads.
fn skeleton_grid() -> impl IntoElement {
    ui::poster_grid().children((0..8).map(|_| skeleton_card()))
}
