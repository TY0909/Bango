//! Search: Bangumi.tv anime subject search with user-triggered pagination.

use bango_core::{ApiError, Bangumi, merge_bangumi};
use nsh_base::theme;
use nsh_core::element::{FontWeight, Owner};
use nsh_core::geometry::px;
use nsh_core::prelude::*;

use crate::{
    components::{
        bangumi_card::{CardMetaOptions, bangumi_card_hero, poster_grid, skeleton_card},
        error_card::error_card,
        search_box::search_box,
    },
    data,
    shell::AppState,
    ui,
    ui::tokens,
};

/// Live search state for one search screen instance.
#[derive(Clone, Copy)]
struct SearchSignals {
    owner: Owner,
    items: Signal<Vec<Bangumi>>,
    total: Signal<usize>,
    next_offset: Signal<usize>,
    has_more: Signal<bool>,
    loading_first: Signal<bool>,
    loading_more: Signal<bool>,
    error: Signal<Option<ApiError>>,
    more_error: Signal<Option<ApiError>>,
    generation: Signal<u64>,
}

impl SearchSignals {
    fn new() -> Self {
        Self {
            owner: Owner::current(),
            items: signal(Vec::new()),
            total: signal(0),
            next_offset: signal(0),
            has_more: signal(false),
            loading_first: signal(false),
            loading_more: signal(false),
            error: signal(None),
            more_error: signal(None),
            generation: signal(0),
        }
    }

    fn begin(&self) -> u64 {
        let run_id = self.generation.get_untracked().wrapping_add(1);
        batch(|| {
            self.generation.set(run_id);
            self.items.set(Vec::new());
            self.total.set(0);
            self.next_offset.set(0);
            self.has_more.set(false);
            self.loading_first.set(true);
            self.loading_more.set(false);
            self.error.set(None);
            self.more_error.set(None);
        });
        run_id
    }

    fn is_current(&self, run_id: u64) -> bool {
        self.generation.get_untracked() == run_id
    }
}

/// The search results page under a pinned header with a search field.
pub fn page(state: AppState) -> impl IntoElement {
    let sigs = SearchSignals::new();
    let task = resource(
        move || state.search(),
        move |query, _| async move { run_first_page(query, sigs).await },
    );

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
                        .child(content(state, sigs, task)),
                ),
            ),
        )
}

async fn run_first_page(query: SharedString, sigs: SearchSignals) -> Result<(), ApiError> {
    let run_id = sigs.begin();
    let result = data::catalog::search_bangumi(&query, 0).await;
    if !sigs.is_current(run_id) {
        return Ok(());
    }
    match result {
        Ok(page) => {
            let fetched_len = page.items.len();
            let next_offset = page.offset + fetched_len;
            let has_more = fetched_len > 0 && next_offset < page.total;
            batch(|| {
                sigs.items.set(page.items);
                sigs.total.set(page.total);
                sigs.next_offset.set(next_offset);
                sigs.has_more.set(has_more);
                sigs.loading_first.set(false);
            });
            Ok(())
        }
        Err(err) => {
            batch(|| {
                sigs.error.set(Some(err.clone()));
                sigs.loading_first.set(false);
            });
            Err(err)
        }
    }
}

fn load_more(state: AppState, sigs: SearchSignals) {
    if sigs.loading_first.get_untracked() || sigs.loading_more.get_untracked() {
        return;
    }
    let Some(query) = state.search() else {
        return;
    };
    let run_id = sigs.generation.get_untracked();
    let offset = sigs.next_offset.get_untracked();
    batch(|| {
        sigs.loading_more.set(true);
        sigs.more_error.set(None);
    });
    sigs.owner.run(|| {
        spawn(async move {
            let result = data::catalog::search_bangumi(&query, offset).await;
            if !sigs.is_current(run_id) {
                return;
            }
            match result {
                Ok(page) => {
                    let fetched_len = page.items.len();
                    let next_offset = offset + fetched_len;
                    let has_more = fetched_len > 0 && next_offset < page.total;
                    let mut current = sigs.items.get_untracked();
                    merge_bangumi(&mut current, page.items);
                    batch(|| {
                        sigs.items.set(current);
                        sigs.total.set(page.total);
                        sigs.next_offset.set(next_offset);
                        sigs.has_more.set(has_more);
                        sigs.loading_more.set(false);
                    });
                }
                Err(err) => {
                    batch(|| {
                        sigs.more_error.set(Some(err));
                        sigs.loading_more.set(false);
                    });
                }
            }
        });
    });
}

fn content(state: AppState, sigs: SearchSignals, task: Resource<(), ApiError>) -> impl IntoElement {
    view()
        .w_full()
        .flex_col()
        .gap_4()
        .child(when(
            move || sigs.loading_first.get(),
            || poster_grid().children((0..8).map(|_| skeleton_card())),
        ))
        .child(when(
            move || sigs.error.get().is_some(),
            move || {
                error_card(
                    move || {
                        sigs.error
                            .get()
                            .map(|error| error.to_string())
                            .unwrap_or_default()
                    },
                    move || task.refetch(),
                )
            },
        ))
        .child(when(
            move || {
                !sigs.loading_first.get()
                    && sigs.error.get().is_none()
                    && sigs.items.with(Vec::is_empty)
            },
            || {
                ui::empty_state(
                    ui::IconName::Search,
                    "没有找到相关番剧",
                    "请尝试输入番剧的中文名、日文原名或关键词。",
                )
            },
        ))
        .child(when(
            move || !sigs.loading_first.get() && !sigs.items.with(Vec::is_empty),
            move || results_section(state, sigs),
        ))
}

fn results_section(state: AppState, sigs: SearchSignals) -> impl IntoElement {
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
                        let loaded = sigs.items.with(Vec::len);
                        let total = sigs.total.get();
                        if sigs.has_more.get() && total > loaded {
                            format!("搜索结果（{loaded} / {total}）")
                        } else {
                            format!("搜索结果（{loaded}）")
                        }
                    })
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(move || theme().foreground),
                ),
        )
        .child(poster_grid().child(each(
            move || sigs.items.get(),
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
        .child(load_more_footer(state, sigs))
}

fn load_more_footer(state: AppState, sigs: SearchSignals) -> impl IntoElement {
    when(
        move || sigs.has_more.get() || sigs.more_error.get().is_some(),
        move || {
            view()
                .w_full()
                .flex_col()
                .items_center()
                .gap_3()
                .py_4()
                .child(when(
                    move || sigs.more_error.get().is_some(),
                    move || {
                        text(move || {
                            sigs.more_error
                                .get()
                                .map(|err| format!("加载更多失败：{err}"))
                                .unwrap_or_default()
                        })
                        .text_xs()
                        .text_color(move || theme().destructive)
                    },
                ))
                .child(dynamic(move || {
                    let label = if sigs.loading_more.get() {
                        "正在加载…"
                    } else if sigs.more_error.get().is_some() {
                        "重试加载"
                    } else {
                        "加载更多"
                    };
                    ui::button(label)
                        .variant(ui::ButtonVariant::Outline)
                        .size(ui::ButtonSize::Sm)
                        .disabled_when(move || sigs.loading_more.get())
                        .on_press(move || load_more(state, sigs))
                }))
        },
    )
}
