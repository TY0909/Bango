//! Search: progressive full-API search across all result pages, with instant
//! local pagination and live bangumi discovery.

use std::collections::HashSet;

use bango_core::{ApiError, Bangumi, BangumiId, Episode, bangumi_of, merge_episodes};
use nsh_base::theme;
use nsh_core::geometry::{point, px};
use nsh_core::prelude::*;

use crate::{
    components::{
        bangumi_card::bangumi_card,
        episode_row::{episode_key, episode_row},
        error_card::error_card,
        search_box::search_box,
    },
    data::{
        self,
        catalog::{SEARCH_MAX_PAGES, SEARCH_PAGE_SIZE},
    },
    shell::AppState,
    ui,
    ui::tokens,
};

/// Number of release rows displayed per local page.
const LOCAL_PAGE_SIZE: usize = 50;

/// Concurrent page requests per background batch after page 1 (5 + 4 = 2 rounds).
const PAGE_BATCH_SIZE: usize = 5;

/// Concurrent bangumi detail requests for discovered series.
const DETAIL_CONCURRENCY: usize = 4;

/// Holds the live progressive search signals for one search screen instance.
#[derive(Clone, Copy)]
struct SearchSignals {
    episodes: Signal<Vec<Episode>>,
    bangumi: Signal<Vec<Bangumi>>,
    discovered_bangumi: Signal<usize>,
    loading_first: Signal<bool>,
    loading_more: Signal<bool>,
    error: Signal<Option<ApiError>>,
    generation: Signal<u64>,
}

impl SearchSignals {
    fn new() -> Self {
        Self {
            episodes: signal(Vec::new()),
            bangumi: signal(Vec::new()),
            discovered_bangumi: signal(0),
            loading_first: signal(false),
            loading_more: signal(false),
            error: signal(None),
            generation: signal(0),
        }
    }

    fn begin(&self) -> u64 {
        let run_id = self.generation.get_untracked().wrapping_add(1);
        self.generation.set(run_id);
        self.episodes.set(Vec::new());
        self.bangumi.set(Vec::new());
        self.discovered_bangumi.set(0);
        self.error.set(None);
        self.loading_first.set(true);
        self.loading_more.set(false);
        run_id
    }

    fn is_current(&self, run_id: u64) -> bool {
        self.generation.get_untracked() == run_id
    }
}

/// The results page: progressive full-API search under a pinned header.
pub fn page(state: AppState) -> impl IntoElement {
    let sigs = SearchSignals::new();

    // Runs once per query (or on retry): fetches page 1 immediately for fast
    // first paint, then streams remaining pages in small concurrent batches
    // while fetching newly discovered bangumi details in parallel.
    let task = resource(
        move || state.search(),
        move |query, _| async move { run_progressive_search(query, sigs).await },
    );

    let scroller = element_ref();
    view()
        .size_full()
        .flex_col()
        .child(
            view()
                .w_full()
                .flex_col()
                .child(
                    view()
                        .w_full()
                        .min_h(px(tokens::topbar_min()))
                        .px_4()
                        .py_2()
                        .flex_row()
                        .items_center()
                        .gap_3()
                        .child(
                            view().flex_1().flex_row().items_center().child(
                                ui::icon_button(ui::IconName::ChevronLeft, "返回")
                                    .on_press(move || state.close_search()),
                            ),
                        )
                        .child(view().w_80().flex_shrink(0.0).child(search_box(state)))
                        .child(
                            view()
                                .flex_1()
                                .flex_row()
                                .items_center()
                                .justify_end()
                                .child(crate::shell::downloads_trigger(state)),
                        ),
                )
                .child(ui::separator()),
        )
        .child(
            scroll().flex_1().w_full().element_ref(&scroller).child(
                view().w_full().items_center().p_6().child(
                    view()
                        .w_full()
                        .max_w(px(tokens::grid_max()))
                        .gap_6()
                        .flex_col()
                        .child(when(
                            move || {
                                sigs.discovered_bangumi.get() > 0 || !sigs.bangumi.get().is_empty()
                            },
                            move || bangumi_grid(state, sigs),
                        ))
                        .child(content(state, sigs, task))
                        .child(pager(state, sigs, scroller)),
                ),
            ),
        )
}

/// Executes page-1 fetch followed by progressive background batches and
/// parallel detail loading for every discovered bangumi.
async fn run_progressive_search(query: SharedString, sigs: SearchSignals) -> Result<(), ApiError> {
    let run_id = sigs.begin();

    let page1 = match data::catalog::search(&query, 1).await {
        Ok(items) => items,
        Err(err) => {
            if sigs.is_current(run_id) {
                sigs.error.set(Some(err.clone()));
                sigs.loading_first.set(false);
            }
            return Err(err);
        }
    };

    if !sigs.is_current(run_id) {
        return Ok(());
    }

    let page1_full = page1.len() >= SEARCH_PAGE_SIZE;
    let mut all_episodes = Vec::with_capacity(page1.len());
    merge_episodes(&mut all_episodes, page1);
    sigs.episodes.set(all_episodes.clone());
    sigs.loading_first.set(false);

    let (detail_tx, detail_rx) = tokio::sync::mpsc::unbounded_channel::<BangumiId>();
    spawn_detail_worker(detail_rx, sigs, run_id);

    let mut seen_bangumi = HashSet::new();
    enqueue_new_bangumi(&all_episodes, &mut seen_bangumi, &detail_tx, sigs);

    if !page1_full {
        drop(detail_tx);
        return Ok(());
    }

    sigs.loading_more.set(true);
    let mut next_page = 2;
    while next_page <= SEARCH_MAX_PAGES && sigs.is_current(run_id) {
        let end_page = (next_page + PAGE_BATCH_SIZE - 1).min(SEARCH_MAX_PAGES);
        let batch_pages: Vec<usize> = (next_page..=end_page).collect();
        let batch_results = data::catalog::search_pages_batch(&query, &batch_pages).await;

        if !sigs.is_current(run_id) {
            break;
        }

        let mut reached_end = false;
        for result in batch_results {
            match result {
                Ok(items) => {
                    if items.len() < SEARCH_PAGE_SIZE {
                        reached_end = true;
                    }
                    merge_episodes(&mut all_episodes, items);
                }
                Err(_) => {
                    reached_end = true;
                }
            }
        }

        sigs.episodes.set(all_episodes.clone());
        enqueue_new_bangumi(&all_episodes, &mut seen_bangumi, &detail_tx, sigs);

        if reached_end {
            break;
        }
        next_page = end_page + 1;
    }

    drop(detail_tx);
    if sigs.is_current(run_id) {
        sigs.loading_more.set(false);
    }
    Ok(())
}

/// Sends any newly discovered bangumi ids to the background detail worker.
fn enqueue_new_bangumi(
    episodes: &[Episode],
    seen: &mut HashSet<BangumiId>,
    tx: &tokio::sync::mpsc::UnboundedSender<BangumiId>,
    sigs: SearchSignals,
) {
    let mut added = false;
    for item in bangumi_of(episodes) {
        if seen.insert(item.id) {
            let _ = tx.send(item.id);
            added = true;
        }
    }
    if added {
        sigs.discovered_bangumi.set(seen.len());
    }
}

/// Fetches full bangumi details in small concurrent batches and appends them
/// to `sigs.bangumi` as they arrive.
fn spawn_detail_worker(
    mut rx: tokio::sync::mpsc::UnboundedReceiver<BangumiId>,
    sigs: SearchSignals,
    run_id: u64,
) {
    spawn(async move {
        let mut loaded = Vec::new();
        while let Some(first) = rx.recv().await {
            if !sigs.is_current(run_id) {
                break;
            }
            let mut batch = vec![first];
            while batch.len() < DETAIL_CONCURRENCY {
                match rx.try_recv() {
                    Ok(id) => batch.push(id),
                    Err(_) => break,
                }
            }
            let mut receivers = Vec::with_capacity(batch.len());
            for id in batch {
                let (tx, one_rx) = tokio::sync::oneshot::channel();
                spawn(async move {
                    let _ = tx.send(data::catalog::detail(id).await.ok());
                });
                receivers.push(one_rx);
            }
            let mut changed = false;
            for one_rx in receivers {
                if let Ok(Some(item)) = one_rx.await {
                    loaded.push(item);
                    changed = true;
                }
            }
            if !sigs.is_current(run_id) {
                break;
            }
            if changed {
                sigs.bangumi.set(loaded.clone());
            }
        }
    });
}

/// The matching bangumi, as the home page's poster cards.
fn bangumi_grid(state: AppState, sigs: SearchSignals) -> impl IntoElement {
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
                        let count = sigs.discovered_bangumi.get().max(sigs.bangumi.get().len());
                        format!("相关番剧（{count}）")
                    })
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(move || theme().foreground),
                )
                .child(
                    text(move || {
                        let loaded = sigs.bangumi.get().len();
                        let discovered = sigs.discovered_bangumi.get();
                        if sigs.loading_more.get() || loaded < discovered {
                            "正在补全相关番剧…".to_owned()
                        } else {
                            String::new()
                        }
                    })
                    .text_xs()
                    .text_color(move || theme().muted_foreground),
                ),
        )
        .child(when(
            move || sigs.bangumi.get().is_empty() && sigs.discovered_bangumi.get() > 0,
            move || skeleton_grid(sigs.discovered_bangumi.get().min(8)),
        ))
        .child(when(
            move || !sigs.bangumi.get().is_empty(),
            move || {
                view()
                    .w_full()
                    .flex_row()
                    .flex_wrap()
                    .gap_x_5()
                    .gap_y_6()
                    .child(each(
                        move || sigs.bangumi.get(),
                        |bangumi: &Bangumi| bangumi.id,
                        move |bangumi, _| {
                            let bangumi = bangumi.get_untracked();
                            let id = bangumi.id;
                            bangumi_card(bangumi, move || state.open_detail(id))
                        },
                    ))
            },
        ))
}

/// The release rows in their own framed surface, or what stands in for them.
fn content(state: AppState, sigs: SearchSignals, task: Resource<(), ApiError>) -> impl IntoElement {
    view()
        .w_full()
        .flex_col()
        .gap_4()
        .child(when(
            move || sigs.loading_first.get(),
            || ui::skeleton_lines(6),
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
                    && sigs.episodes.get().is_empty()
            },
            || {
                ui::empty_state(
                    ui::IconName::Search,
                    "没有找到相关番剧或资源",
                    "当前数据源不支持拼音搜索，请输入中文或日文番剧名的一部分。",
                )
            },
        ))
        .child(when(
            move || !sigs.episodes.get().is_empty(),
            move || {
                view()
                    .w_full()
                    .flex_col()
                    .gap_3()
                    .child(
                        view()
                            .w_full()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(
                                text("相关资源")
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(move || theme().foreground),
                            )
                            .child(
                                text(move || {
                                    let total = sigs.episodes.get().len();
                                    if sigs.loading_more.get() {
                                        format!("已载入 {total} 条，正在补全更多…")
                                    } else {
                                        format!("共 {total} 条")
                                    }
                                })
                                .text_xs()
                                .text_color(move || theme().muted_foreground),
                            ),
                    )
                    .child(
                        ui::card()
                            .gap(2.0)
                            .child(view().flex_col().gap_1().child(each(
                                move || {
                                    let all = sigs.episodes.get();
                                    let total_pages = all.len().div_ceil(LOCAL_PAGE_SIZE).max(1);
                                    let page = state.search_page().clamp(1, total_pages);
                                    let start = (page - 1) * LOCAL_PAGE_SIZE;
                                    let end = (start + LOCAL_PAGE_SIZE).min(all.len());
                                    all[start..end].to_vec()
                                },
                                episode_key,
                                move |episode, _| episode_row(state, episode.get_untracked()),
                            ))),
                    )
            },
        ))
}

/// Placeholder cards while the details behind the matching bangumi load.
fn skeleton_grid(count: usize) -> impl IntoElement {
    view()
        .flex_row()
        .flex_wrap()
        .gap_x_5()
        .gap_y_6()
        .children((0..count).map(|_| {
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

/// Instant local pager over all merged search results.
fn pager(state: AppState, sigs: SearchSignals, scroller: ElementRef) -> impl IntoElement {
    when(
        move || sigs.episodes.get().len() > LOCAL_PAGE_SIZE,
        move || {
            view()
                .flex_row()
                .items_center()
                .justify_center()
                .gap_3()
                .py_4()
                .child(
                    ui::button("上一页")
                        .variant(ui::ButtonVariant::Outline)
                        .size(ui::ButtonSize::Sm)
                        .disabled_when(move || state.search_page() <= 1)
                        .on_press(move || {
                            state.set_search_page(state.search_page().saturating_sub(1).max(1));
                            scroller.scroll_to(point(px(0.0), px(0.0)), false);
                        }),
                )
                .child(
                    text(move || {
                        let total = sigs.episodes.get().len();
                        let total_pages = total.div_ceil(LOCAL_PAGE_SIZE).max(1);
                        let page = state.search_page().clamp(1, total_pages);
                        format!("第 {page} / {total_pages} 页 · 共 {total} 条")
                    })
                    .text_xs()
                    .text_color(move || theme().muted_foreground),
                )
                .child(
                    ui::button("下一页")
                        .variant(ui::ButtonVariant::Outline)
                        .size(ui::ButtonSize::Sm)
                        .disabled_when(move || {
                            let total_pages =
                                sigs.episodes.get().len().div_ceil(LOCAL_PAGE_SIZE).max(1);
                            state.search_page() >= total_pages
                        })
                        .on_press(move || {
                            let total_pages =
                                sigs.episodes.get().len().div_ceil(LOCAL_PAGE_SIZE).max(1);
                            state.set_search_page((state.search_page() + 1).min(total_pages));
                            scroller.scroll_to(point(px(0.0), px(0.0)), false);
                        }),
                )
        },
    )
}
