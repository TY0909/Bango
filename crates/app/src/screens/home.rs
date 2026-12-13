//! The home page: the season in progress, organized by weekday starting on today,
//! plus a dedicated theatrical movie tab.

use bango_core::{ApiError, Bangumi, BangumiKind, Weekday};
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

/// The season in progress, with its loading, error and empty states.
pub fn page(state: AppState) -> impl IntoElement {
    let home = resource(
        || Some(()),
        move |_, _| async move {
            let fetched = data::catalog::home().await?;
            state.observe_media_origin(fetched.origin);
            state.record_home_season(&fetched.data);
            Ok(fetched.data)
        },
    );
    let active_tab = signal(HomeTab::Day(Weekday::today()));
    scroll().size_full().w_full().child(
        view().w_full().items_center().p_6().child(
            view()
                .w_full()
                .max_w(px(tokens::grid_max()))
                .gap_6()
                .flex_col()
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
                    .child(dynamic(move || {
                        let tab = active_tab.get();
                        let items = home
                            .get()
                            .unwrap_or_default()
                            .into_iter()
                            .filter(|bangumi| tab.matches(bangumi))
                            .collect::<Vec<_>>();
                        if items.is_empty() {
                            let (title, detail) = match tab {
                                HomeTab::Movie => ("当前没有剧场版", "本季暂未收录剧场版作品。"),
                                HomeTab::Day(_) => ("这一天没有新番", "换一个日期看看其他新番。"),
                            };
                            return ui::empty_state(ui::IconName::List, title, detail)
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
