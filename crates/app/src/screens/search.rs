//! Search: instant local search across the bundled historical Mikan seed,
//! persisted seasonal deltas, and the live current season.

use bango_core::Bangumi;
use nsh_base::theme;
use nsh_core::element::FontWeight;
use nsh_core::geometry::px;
use nsh_core::prelude::*;

use crate::{
    components::{
        bangumi_card::{CardMetaOptions, bangumi_card_hero, poster_grid},
        search_box::search_box,
    },
    shell::AppState,
    ui,
    ui::tokens,
};

const LOCAL_PAGE_SIZE: usize = 40;

/// The search results page under a pinned header with a search field.
pub fn page(state: AppState) -> impl IntoElement {
    let visible_limit = signal(LOCAL_PAGE_SIZE);
    effect(move || {
        let _ = state.search();
        visible_limit.set(LOCAL_PAGE_SIZE);
    });
    let matches = computed(move || {
        state
            .search()
            .map(|query| state.search_catalog(&query))
            .unwrap_or_default()
    });

    let header_center = view().w_80().flex_shrink(0.0).child(search_box(state));
    view()
        .size_full()
        .flex_col()
        .child(super::secondary_header_with_center(
            state,
            move || state.close_search(),
            None,
            Some(header_center.into_element()),
        ))
        .child(
            scroll().flex_1().w_full().child(
                view().w_full().items_center().p_6().child(
                    view()
                        .w_full()
                        .max_w(px(tokens::grid_max()))
                        .gap_6()
                        .flex_col()
                        .child(content(state, matches, visible_limit)),
                ),
            ),
        )
}

fn content(
    state: AppState,
    matches: Memo<Vec<Bangumi>>,
    visible_limit: Signal<usize>,
) -> impl IntoElement {
    view()
        .w_full()
        .flex_col()
        .gap_4()
        .child(when(
            move || matches.with(Vec::is_empty),
            || {
                ui::empty_state(
                    ui::IconName::Search,
                    "没有找到相关番剧",
                    "请尝试输入番剧的中文名、日文原名或关键词。",
                )
            },
        ))
        .child(when(
            move || !matches.with(Vec::is_empty),
            move || results_section(state, matches, visible_limit),
        ))
}

fn results_section(
    state: AppState,
    matches: Memo<Vec<Bangumi>>,
    visible_limit: Signal<usize>,
) -> impl IntoElement {
    let visible_items = computed(move || {
        let all = matches.get();
        let limit = visible_limit.get().min(all.len());
        all.into_iter().take(limit).collect::<Vec<_>>()
    });

    view()
        .w_full()
        .flex_col()
        .gap_4()
        .child(
            view()
                .w_full()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    text(move || {
                        let total = matches.with(Vec::len);
                        let shown = visible_limit.get().min(total);
                        if shown < total {
                            format!("搜索结果（{shown} / {total}）")
                        } else {
                            format!("搜索结果（{total}）")
                        }
                    })
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(move || theme().foreground),
                ),
        )
        .child(poster_grid().child(each(
            move || visible_items.get(),
            |bangumi: &Bangumi| bangumi.id,
            move |bangumi, _| {
                let item = bangumi.get_untracked();
                let id = item.id;
                let preview = item.clone();
                bangumi_card_hero(
                    item,
                    CardMetaOptions::default(),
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
            },
        )))
        .child(when(
            move || matches.with(Vec::len) > visible_limit.get(),
            move || {
                view().w_full().items_center().py_4().child(
                    ui::button("加载更多")
                        .variant(ui::ButtonVariant::Outline)
                        .size(ui::ButtonSize::Sm)
                        .on_press(move || {
                            visible_limit.update(|limit| *limit += LOCAL_PAGE_SIZE);
                        }),
                )
            },
        ))
}
