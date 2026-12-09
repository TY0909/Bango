//! One bangumi's page: metadata from Bangumi.tv and BT releases from AnimeGarden.

use bango_core::{
    ApiError, Bangumi, BangumiId, Episode, SubgroupId, download::subscription_folder_name,
    merge_episodes,
};
use nsh_base::theme;
use nsh_core::element::{FontWeight, Owner, ResizeMode};
use nsh_core::geometry::px;
use nsh_core::prelude::*;

use crate::{
    components::{
        episode_row::{episode_key, episode_row_in},
        error_card::error_card,
        subscribe_button::subscribe_button,
    },
    data,
    shell::{AppState, BangumiPreview},
    ui,
    ui::tokens,
};

#[derive(Clone, Copy)]
struct DetailResources {
    owner: Owner,
    episodes: Signal<Vec<Episode>>,
    complete: Signal<bool>,
    next_page: Signal<usize>,
    used_title_fallback: Signal<bool>,
    loading: Signal<bool>,
    loading_more: Signal<bool>,
    error: Signal<Option<ApiError>>,
    more_error: Signal<Option<ApiError>>,
    generation: Signal<u64>,
}

impl DetailResources {
    fn new() -> Self {
        Self {
            owner: Owner::current(),
            episodes: signal(Vec::new()),
            complete: signal(true),
            next_page: signal(1),
            used_title_fallback: signal(false),
            loading: signal(false),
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
            self.episodes.set(Vec::new());
            self.complete.set(true);
            self.next_page.set(1);
            self.used_title_fallback.set(false);
            self.loading.set(true);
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

/// The detail page of `id`: a secondary page with a pinned header.
pub fn page(state: AppState, id: BangumiId, preview: Option<BangumiPreview>) -> impl IntoElement {
    let route_key = format!("detail-{}", id.get());
    let detail = resource(
        move || Some(id),
        |id, _| async move { data::catalog::detail(id).await },
    );
    let res = DetailResources::new();
    let resources_task = resource(
        move || {
            let bangumi = detail.get()?;
            Some((bangumi.id, bangumi.title, bangumi.original_title))
        },
        move |(id, title, original_title), _| async move {
            load_first_resources(id, title, original_title, res).await
        },
    );
    // The selected subtitle group: pre-selected from a subscription card if
    // any, otherwise the first discovered fansub group until the user picks another.
    let group = signal(state.detail_initial_group(id));

    view()
        .size_full()
        .flex_col()
        .child(super::secondary_header(
            state,
            move || state.close_detail(id),
            Some(Box::new(move || state.go_home())),
        ))
        .child(
            scroll().flex_1().w_full().child(
                view().w_full().items_center().p_6().child(
                    view()
                        .w_full()
                        .max_w(px(tokens::grid_max()))
                        .gap_6()
                        .flex_col()
                        .child(when(move || detail.loading() && detail.get().is_none(), {
                            let loading_key = route_key.clone();
                            let preview = preview.clone();
                            move || loading_view(state, loading_key.clone(), preview.clone())
                        }))
                        .child(when(
                            move || detail.error().is_some(),
                            move || {
                                error_card(
                                    move || {
                                        detail
                                            .error()
                                            .map(|error| error.to_string())
                                            .unwrap_or_default()
                                    },
                                    move || detail.refetch(),
                                )
                            },
                        ))
                        .child(dynamic(move || {
                            let Some(bangumi) = detail.get() else {
                                return view().into_element();
                            };
                            view()
                                .w_full()
                                .flex_col()
                                .gap_6()
                                .child(overview(state, route_key.clone(), bangumi.clone()))
                                .child(episodes_section(state, bangumi, group, res, resources_task))
                                .into_element()
                        })),
                ),
            ),
        )
}

async fn load_first_resources(
    id: BangumiId,
    title: String,
    original_title: Option<String>,
    res: DetailResources,
) -> Result<(), ApiError> {
    let run_id = res.begin();
    let result =
        data::catalog::bangumi_resources(id, &title, original_title.as_deref(), 1, false).await;
    if !res.is_current(run_id) {
        return Ok(());
    }
    match result {
        Ok(page) => {
            let mut deduped = Vec::with_capacity(page.episodes.len());
            merge_episodes(&mut deduped, page.episodes);
            batch(|| {
                res.episodes.set(deduped);
                res.complete.set(page.complete);
                res.next_page.set(2);
                res.used_title_fallback.set(page.used_title_fallback);
                res.loading.set(false);
            });
            Ok(())
        }
        Err(err) => {
            batch(|| {
                res.error.set(Some(err.clone()));
                res.loading.set(false);
            });
            Err(err)
        }
    }
}

fn load_more_resources(
    id: BangumiId,
    title: String,
    original_title: Option<String>,
    res: DetailResources,
) {
    if res.loading.get_untracked() || res.loading_more.get_untracked() {
        return;
    }
    let run_id = res.generation.get_untracked();
    let page_num = res.next_page.get_untracked();
    let fallback = res.used_title_fallback.get_untracked();
    batch(|| {
        res.loading_more.set(true);
        res.more_error.set(None);
    });
    res.owner.run(|| {
        spawn(async move {
            let result = data::catalog::bangumi_resources(
                id,
                &title,
                original_title.as_deref(),
                page_num,
                fallback,
            )
            .await;
            if !res.is_current(run_id) {
                return;
            }
            match result {
                Ok(page) => {
                    let mut current = res.episodes.get_untracked();
                    merge_episodes(&mut current, page.episodes);
                    batch(|| {
                        res.episodes.set(current);
                        res.complete.set(page.complete);
                        res.next_page.set(page_num + 1);
                        res.loading_more.set(false);
                    });
                }
                Err(err) => {
                    batch(|| {
                        res.more_error.set(Some(err));
                        res.loading_more.set(false);
                    });
                }
            }
        });
    });
}

/// The poster and the synopsis.
fn overview(state: AppState, route_key: String, bangumi: Bangumi) -> impl IntoElement {
    let description = bangumi
        .description
        .as_deref()
        .map(|text| text.split_whitespace().collect::<Vec<_>>().join(" "));
    let kind = bangumi.kind;
    let season = bangumi
        .seasons
        .first()
        .map(|season| season.label())
        .unwrap_or_default();
    let day = bangumi
        .broadcast_day
        .map(|day| day.label())
        .unwrap_or_default();
    let mut meta = view()
        .flex_row()
        .items_center()
        .gap_2()
        .child(ui::badge(kind.label(), ui::BadgeTone::Outline));
    if !season.is_empty() {
        meta = meta.child(ui::badge(season, ui::BadgeTone::Neutral));
    }
    if !day.is_empty() {
        meta = meta.child(
            text(day)
                .text_xs()
                .text_color(move || theme().muted_foreground),
        );
    }
    view()
        .flex_row()
        .items_start()
        .gap_5()
        .child(poster_box(state, route_key, bangumi.cover_url.as_deref()))
        .child(
            view()
                .flex_col()
                .flex_1()
                .gap_3()
                .child(
                    text(bangumi.title)
                        .text_xl()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(move || theme().foreground),
                )
                .child(meta)
                .when_some(description, |column, description| {
                    column.child(
                        view().max_w(px(tokens::prose_max())).child(
                            text(description)
                                .text_sm()
                                .line_height(px(tokens::prose_line_height()))
                                .text_color(move || theme().muted_foreground),
                        ),
                    )
                }),
        )
}

/// Discovered subtitle groups from AnimeGarden resources, subscription controls,
/// and filtered releases.
fn episodes_section(
    state: AppState,
    bangumi: Bangumi,
    group: Signal<Option<SubgroupId>>,
    res: DetailResources,
    resources_task: Resource<(), ApiError>,
) -> impl IntoElement {
    let groups = computed(move || bango_core::api::group_episodes_by_fansub(&res.episodes.get()));
    let selected_group = move || {
        let all = groups.get();
        let chosen = group.get();
        chosen
            .filter(|id| all.iter().any(|g| g.id == *id))
            .or_else(|| all.first().map(|g| g.id))
    };

    let id = bangumi.id;
    let title = bangumi.title.clone();
    let original_title = bangumi.original_title.clone();
    let cover = bangumi.cover_url.clone();

    let header_row = dynamic(move || {
        let all_groups = groups.get();
        if all_groups.is_empty() {
            return view().into_element();
        }
        let tabs = all_groups
            .iter()
            .map(|g| {
                ui::tab(
                    g.id.get().to_string(),
                    format!("{}({})", g.name, g.episode_count),
                )
            })
            .collect::<Vec<_>>();
        let active = move || {
            selected_group()
                .map(|gid| SharedString::from(gid.get().to_string()))
                .unwrap_or_default()
        };
        let on_select = move |gid: &str| group.set(gid.parse().ok().map(SubgroupId::new));
        let title_for_sub = title.clone();
        let orig_for_sub = original_title.clone();
        let cover_for_sub = cover.clone();

        view()
            .w_full()
            .flex_row()
            .items_center()
            .justify_between()
            .gap_3()
            .child(view().flex_1().child(ui::tabs(tabs, active, on_select)))
            .child(view().flex_shrink(0.0).child(dynamic(move || {
                let Some(selected) = selected_group() else {
                    return view().into_element();
                };
                let name = groups
                    .get()
                    .into_iter()
                    .find(|g| g.id == selected)
                    .map(|g| g.name)
                    .unwrap_or_default();
                subscribe_button(
                    state,
                    id,
                    title_for_sub.clone(),
                    orig_for_sub.clone(),
                    cover_for_sub.clone(),
                    selected,
                    name,
                )
                .into_element()
            })))
            .into_element()
    });

    let title_for_rows = bangumi.title.clone();
    let title_for_more = bangumi.title;
    let orig_for_more = bangumi.original_title;

    let panel = ui::card().gap(2.0).child(
        view()
            .w_full()
            .flex_col()
            .gap_2()
            .child(when(
                move || res.used_title_fallback.get() && !res.episodes.with(Vec::is_empty),
                || {
                    text("按标题匹配资源")
                        .text_xs()
                        .text_color(move || theme().muted_foreground)
                },
            ))
            .child(when(
                move || res.loading.get() && res.episodes.with(Vec::is_empty),
                || ui::skeleton_lines(6),
            ))
            .child(when(
                move || res.error.get().is_some() && res.episodes.with(Vec::is_empty),
                move || {
                    error_card(
                        move || {
                            res.error
                                .get()
                                .map(|error| error.to_string())
                                .unwrap_or_default()
                        },
                        move || resources_task.refetch(),
                    )
                },
            ))
            .child(when(
                move || {
                    !res.loading.get()
                        && res.error.get().is_none()
                        && res.episodes.with(Vec::is_empty)
                },
                || {
                    ui::empty_state(
                        ui::IconName::Download,
                        "还没有找到资源",
                        "AnimeGarden 暂未收录这部番剧的 BT 资源。",
                    )
                },
            ))
            .child(when(
                move || !res.episodes.with(Vec::is_empty),
                move || {
                    let title_for_rows = title_for_rows.clone();
                    view().w_full().flex_col().gap_1().child(each(
                        move || match selected_group() {
                            Some(gid) => {
                                bango_core::api::episodes_for_group(&res.episodes.get(), gid)
                            }
                            None => Vec::new(),
                        },
                        episode_key,
                        move |episode, _| {
                            let title = title_for_rows.clone();
                            let folder = move || {
                                let Some(selected) = selected_group() else {
                                    return state.download_dir();
                                };
                                let name = groups
                                    .get()
                                    .into_iter()
                                    .find(|g| g.id == selected)
                                    .map(|g| g.name)
                                    .unwrap_or_default();
                                state
                                    .download_dir()
                                    .join(subscription_folder_name(&title, &name))
                            };
                            episode_row_in(state, episode.get_untracked(), folder)
                        },
                    ))
                },
            )),
    );

    let load_more_row = when(
        move || {
            !res.loading.get()
                && (!res.complete.get() || res.more_error.get().is_some())
                && !res.episodes.with(Vec::is_empty)
        },
        move || {
            let title = title_for_more.clone();
            let orig = orig_for_more.clone();
            view()
                .w_full()
                .flex_col()
                .items_center()
                .gap_2()
                .pt_2()
                .child(when(
                    move || res.more_error.get().is_some(),
                    move || {
                        text(move || {
                            res.more_error
                                .get()
                                .map(|err| format!("加载更多失败：{err}"))
                                .unwrap_or_default()
                        })
                        .text_xs()
                        .text_color(move || theme().destructive)
                    },
                ))
                .child(dynamic(move || {
                    let title = title.clone();
                    let orig = orig.clone();
                    let label = if res.loading_more.get() {
                        "正在加载…"
                    } else if res.more_error.get().is_some() {
                        "重试加载"
                    } else {
                        "加载更多资源"
                    };
                    ui::button(label)
                        .variant(ui::ButtonVariant::Outline)
                        .size(ui::ButtonSize::Sm)
                        .disabled_when(move || res.loading_more.get())
                        .on_press(move || load_more_resources(id, title.clone(), orig.clone(), res))
                }))
        },
    );

    view()
        .w_full()
        .flex_col()
        .gap_3()
        .child(header_row)
        .child(panel)
        .child(load_more_row)
}

/// The page's loading state: shows instant preview poster/title during Hero
/// navigation, or placeholder blocks when opened without preview data.
fn loading_view(
    state: AppState,
    route_key: String,
    preview: Option<BangumiPreview>,
) -> impl IntoElement {
    let poster: AnyElement = match preview.as_ref() {
        Some(preview) => poster_box(state, route_key, preview.cover_url.as_deref()).into_element(),
        None => view()
            .w(px(tokens::detail_cover_width()))
            .h(px(tokens::detail_cover_height()))
            .flex_shrink(0.0)
            .rounded(tokens::radius_card())
            .bg(move || theme().muted)
            .into_element(),
    };
    let mut right = view().flex_1().flex_col().gap_3();
    if let Some(preview) = preview {
        right = right
            .child(
                text(preview.title)
                    .text_xl()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(move || theme().foreground),
            )
            .child(ui::skeleton_lines(4));
    } else {
        right = right.child(ui::skeleton()).child(ui::skeleton_lines(4));
    }
    view()
        .flex_row()
        .items_start()
        .gap_5()
        .child(poster)
        .child(right)
}

fn poster_box(state: AppState, route_key: String, cover_url: Option<&str>) -> impl IntoElement {
    let resolved = cover_url
        .map(bango_core::api::thumbnail_url)
        .filter(|u| !u.is_empty());
    let frame = view()
        .w(px(tokens::detail_cover_width()))
        .h(px(tokens::detail_cover_height()))
        .flex_shrink(0.0)
        .rounded(tokens::radius_card())
        .border_1()
        .border_color(move || theme().border)
        .overflow_hidden()
        .items_center()
        .justify_center()
        .bg(move || theme().muted)
        .opacity(move || {
            if state.is_hero_entering(&route_key) {
                0.0_f32
            } else {
                1.0_f32
            }
        });
    match resolved {
        Some(url) => frame.child(image(url).size_full().object_fit(ResizeMode::Cover)),
        None => frame.child(crate::components::bangumi_card::poster_placeholder()),
    }
}
