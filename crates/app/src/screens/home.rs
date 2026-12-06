//! The home page: the season in progress.

use bango_core::{ApiError, Bangumi, BangumiKind, Weekday};
use nsh_base::theme;
use nsh_core::geometry::px;
use nsh_core::prelude::*;

use crate::{
    components::{bangumi_card::bangumi_card_marked, error_card::error_card},
    data,
    shell::AppState,
    ui,
    ui::tokens,
};

/// The active weekday or kind filter on the home page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HomeFilter {
    All,
    Day(Weekday),
    Movie,
}

impl HomeFilter {
    const ALL_TABS: [(Self, &'static str); 9] = [
        (Self::All, "全部"),
        (Self::Day(Weekday::Mon), "周一"),
        (Self::Day(Weekday::Tue), "周二"),
        (Self::Day(Weekday::Wed), "周三"),
        (Self::Day(Weekday::Thu), "周四"),
        (Self::Day(Weekday::Fri), "周五"),
        (Self::Day(Weekday::Sat), "周六"),
        (Self::Day(Weekday::Sun), "周日"),
        (Self::Movie, "剧场版"),
    ];

    fn key(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Day(Weekday::Mon) => "mon",
            Self::Day(Weekday::Tue) => "tue",
            Self::Day(Weekday::Wed) => "wed",
            Self::Day(Weekday::Thu) => "thu",
            Self::Day(Weekday::Fri) => "fri",
            Self::Day(Weekday::Sat) => "sat",
            Self::Day(Weekday::Sun) => "sun",
            Self::Movie => "movie",
        }
    }

    fn from_key(key: &str) -> Self {
        match key {
            "mon" => Self::Day(Weekday::Mon),
            "tue" => Self::Day(Weekday::Tue),
            "wed" => Self::Day(Weekday::Wed),
            "thu" => Self::Day(Weekday::Thu),
            "fri" => Self::Day(Weekday::Fri),
            "sat" => Self::Day(Weekday::Sat),
            "sun" => Self::Day(Weekday::Sun),
            "movie" => Self::Movie,
            _ => Self::All,
        }
    }

    fn matches(self, bangumi: &Bangumi) -> bool {
        match self {
            Self::All => true,
            Self::Day(day) => bangumi.broadcast_day == Some(day),
            Self::Movie => bangumi.kind == BangumiKind::Movie,
        }
    }
}

/// The season in progress, with its loading, error and empty states.
pub fn page(state: AppState) -> impl IntoElement {
    let home = resource(
        || Some(()),
        |_, _| async move { data::catalog::home().await },
    );
    let filter = signal(HomeFilter::All);
    scroll().size_full().w_full().child(
        view().w_full().items_center().p_6().child(
            view()
                .w_full()
                .max_w(px(tokens::grid_max()))
                .gap_6()
                .flex_col()
                .child(content(state, home, filter)),
        ),
    )
}

/// The listing, or what stands in for it.
fn content(
    state: AppState,
    home: Resource<Vec<Bangumi>, ApiError>,
    filter: Signal<HomeFilter>,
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
                let tabs = HomeFilter::ALL_TABS
                    .iter()
                    .map(|(item, label)| ui::tab(item.key(), *label))
                    .collect();
                view()
                    .flex_col()
                    .gap_4()
                    .child(ui::tabs(
                        tabs,
                        move || SharedString::from(filter.get().key()),
                        move |key| filter.set(HomeFilter::from_key(key)),
                    ))
                    .child(dynamic(move || {
                        let active = filter.get();
                        let items = home
                            .get()
                            .unwrap_or_default()
                            .into_iter()
                            .filter(|bangumi| active.matches(bangumi))
                            .collect::<Vec<_>>();
                        if items.is_empty() {
                            return ui::empty_state(
                                ui::IconName::List,
                                "这一天没有新番",
                                "换一个日期,或查看全部本季新番。",
                            )
                            .into_element();
                        }
                        grid(state, items).into_element()
                    }))
            },
        ))
}

/// The poster cards, four or more to a row depending on the window.
fn grid(state: AppState, items: Vec<Bangumi>) -> impl IntoElement {
    view()
        .flex_row()
        .flex_wrap()
        .gap_x_5()
        .gap_y_6()
        .children(items.into_iter().map(move |bangumi| {
            let id = bangumi.id;
            bangumi_card_marked(
                bangumi,
                move || {
                    let new_count = state.bangumi_new_episode_count(id);
                    if new_count > 0 {
                        Some((format!("{new_count} 新"), ui::BadgeTone::Success))
                    } else if state.is_bangumi_subscribed(id) {
                        Some(("已订阅".to_owned(), ui::BadgeTone::Success))
                    } else {
                        None
                    }
                },
                move || state.open_detail(id),
            )
        }))
}

/// Placeholder cards while the listing loads.
fn skeleton_grid() -> impl IntoElement {
    view()
        .flex_row()
        .flex_wrap()
        .gap_x_5()
        .gap_y_6()
        .children((0..8).map(|_| {
            view()
                .w(px(tokens::card_width()))
                .flex_col()
                .gap_2()
                .p_2()
                .child(
                    view()
                        .w_full()
                        .h(px(tokens::cover_height()))
                        .rounded(tokens::radius())
                        .bg(move || theme().muted),
                )
                .child(ui::skeleton())
                .child(ui::skeleton())
        }))
}
