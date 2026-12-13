//! One bangumi's page: metadata, subtitle groups, and paginated episodes
//! from Mikan Project (`https://mikanime.tv`).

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
struct DetailEpisodes {
    owner: Owner,
    episodes: Signal<Vec<Episode>>,
    has_more: Signal<bool>,
    next_page: Signal<usize>,
    loading: Signal<bool>,
    loading_more: Signal<bool>,
    error: Signal<Option<ApiError>>,
    more_error: Signal<Option<ApiError>>,
    generation: Signal<u64>,
}

impl DetailEpisodes {
    fn new() -> Self {
        Self {
            owner: Owner::current(),
            episodes: signal(Vec::new()),
            has_more: signal(false),
            next_page: signal(1),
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
            self.has_more.set(false);
            self.next_page.set(1);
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
        move |id, _| async move {
            let fetched = data::catalog::detail(id).await?;
            state.observe_media_origin(fetched.origin);
            Ok::<_, ApiError>(fetched.data)
        },
    );
    // The selected subtitle group: pre-selected from a subscription card if
    // any, otherwise the first discovered group once detail loads.
    let group = signal(state.detail_initial_group(id));
    let active_group = computed(move || {
        let bangumi = detail.get()?;
        let chosen = group.get();
        chosen
            .filter(|gid| bangumi.groups.iter().any(|g| g.id == *gid))
            .or_else(|| bangumi.groups.first().map(|g| g.id))
    });

    let ep_state = DetailEpisodes::new();
    let episodes_task = resource(
        move || {
            let bangumi = detail.get()?;
            let selected = active_group.get()?;
            Some((bangumi.id, selected))
        },
        move |(id, gid), _| async move { load_first_episodes(id, gid, ep_state).await },
    );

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
                                .child(episodes_section(
                                    state,
                                    bangumi,
                                    group,
                                    active_group,
                                    ep_state,
                                    episodes_task,
                                ))
                                .into_element()
                        })),
                ),
            ),
        )
}

async fn load_first_episodes(
    id: BangumiId,
    group_id: SubgroupId,
    ep_state: DetailEpisodes,
) -> Result<(), ApiError> {
    let run_id = ep_state.begin();
    let result = data::catalog::episodes(id, 1, Some(group_id)).await;
    if !ep_state.is_current(run_id) {
        return Ok(());
    }
    match result {
        Ok(page) => {
            let mut deduped = Vec::with_capacity(page.items.len());
            merge_episodes(&mut deduped, page.items);
            batch(|| {
                ep_state.episodes.set(deduped);
                ep_state.has_more.set(page.has_more);
                ep_state.next_page.set(2);
                ep_state.loading.set(false);
            });
            Ok(())
        }
        Err(err) => {
            batch(|| {
                ep_state.error.set(Some(err.clone()));
                ep_state.loading.set(false);
            });
            Err(err)
        }
    }
}

fn load_more_episodes(id: BangumiId, group_id: SubgroupId, ep_state: DetailEpisodes) {
    if ep_state.loading.get_untracked() || ep_state.loading_more.get_untracked() {
        return;
    }
    let run_id = ep_state.generation.get_untracked();
    let page_num = ep_state.next_page.get_untracked();
    batch(|| {
        ep_state.loading_more.set(true);
        ep_state.more_error.set(None);
    });
    ep_state.owner.run(|| {
        spawn(async move {
            let result = data::catalog::episodes(id, page_num, Some(group_id)).await;
            if !ep_state.is_current(run_id) {
                return;
            }
            match result {
                Ok(page) => {
                    let mut current = ep_state.episodes.get_untracked();
                    merge_episodes(&mut current, page.items);
                    batch(|| {
                        ep_state.episodes.set(current);
                        ep_state.has_more.set(page.has_more);
                        ep_state.next_page.set(page_num + 1);
                        ep_state.loading_more.set(false);
                    });
                }
                Err(err) => {
                    batch(|| {
                        ep_state.more_error.set(Some(err));
                        ep_state.loading_more.set(false);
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

/// Subtitle group tabs, subscription button, and paginated episodes.
fn episodes_section(
    state: AppState,
    bangumi: Bangumi,
    group: Signal<Option<SubgroupId>>,
    active_group: Memo<Option<SubgroupId>>,
    ep_state: DetailEpisodes,
    episodes_task: Resource<(), ApiError>,
) -> impl IntoElement {
    let groups = bangumi.groups;
    if groups.is_empty() {
        return ui::empty_state(
            ui::IconName::Download,
            "还没有找到资源",
            "蜜柑计划暂未收录这部番剧的 BT 资源。",
        )
        .into_element();
    }

    let id = bangumi.id;
    let title = bangumi.title.clone();
    let original_title = bangumi.original_title.clone();
    let cover = bangumi.cover_url.clone();

    let tabs = groups
        .iter()
        .map(|g| {
            ui::tab(
                g.id.get().to_string(),
                format!("{}({})", g.name, g.episode_count),
            )
        })
        .collect::<Vec<_>>();
    let active = move || {
        active_group
            .get()
            .map(|gid| SharedString::from(gid.get().to_string()))
            .unwrap_or_default()
    };
    let on_select = move |gid: &str| group.set(gid.parse().ok().map(SubgroupId::new));

    let groups_for_sub = groups.clone();
    let title_for_sub = title.clone();
    let header_row = view()
        .w_full()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_3()
        .child(view().flex_1().child(ui::tabs(tabs, active, on_select)))
        .child(view().flex_shrink(0.0).child(dynamic(move || {
            let Some(selected) = active_group.get() else {
                return view().into_element();
            };
            let name = groups_for_sub
                .iter()
                .find(|g| g.id == selected)
                .map(|g| g.name.clone())
                .unwrap_or_default();
            subscribe_button(
                state,
                id,
                title_for_sub.clone(),
                original_title.clone(),
                cover.clone(),
                selected,
                name,
            )
            .into_element()
        })));

    let groups_for_rows = groups;
    let title_for_rows = title;

    let panel = ui::card().gap(2.0).child(
        view()
            .w_full()
            .flex_col()
            .gap_2()
            .child(when(
                move || ep_state.loading.get() && ep_state.episodes.with(Vec::is_empty),
                || ui::skeleton_lines(6),
            ))
            .child(when(
                move || ep_state.error.get().is_some() && ep_state.episodes.with(Vec::is_empty),
                move || {
                    error_card(
                        move || {
                            ep_state
                                .error
                                .get()
                                .map(|error| error.to_string())
                                .unwrap_or_default()
                        },
                        move || episodes_task.refetch(),
                    )
                },
            ))
            .child(when(
                move || {
                    !ep_state.loading.get()
                        && ep_state.error.get().is_none()
                        && ep_state.episodes.with(Vec::is_empty)
                },
                || {
                    ui::empty_state(
                        ui::IconName::Download,
                        "还没有找到资源",
                        "蜜柑计划暂未收录这部番剧的 BT 资源。",
                    )
                },
            ))
            .child(when(
                move || !ep_state.episodes.with(Vec::is_empty),
                move || {
                    let groups_for_rows = groups_for_rows.clone();
                    let title_for_rows = title_for_rows.clone();
                    view().w_full().flex_col().gap_1().child(each(
                        move || ep_state.episodes.get(),
                        episode_key,
                        move |episode, _| {
                            let title = title_for_rows.clone();
                            let groups = groups_for_rows.clone();
                            let folder = move || {
                                let Some(selected) = active_group.get() else {
                                    return state.download_dir();
                                };
                                let name = groups
                                    .iter()
                                    .find(|g| g.id == selected)
                                    .map(|g| g.name.clone())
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
            !ep_state.loading.get()
                && (ep_state.has_more.get() || ep_state.more_error.get().is_some())
                && !ep_state.episodes.with(Vec::is_empty)
        },
        move || {
            view()
                .w_full()
                .flex_col()
                .items_center()
                .gap_2()
                .pt_2()
                .child(when(
                    move || ep_state.more_error.get().is_some(),
                    move || {
                        text(move || {
                            ep_state
                                .more_error
                                .get()
                                .map(|err| format!("加载更多失败：{err}"))
                                .unwrap_or_default()
                        })
                        .text_xs()
                        .text_color(move || theme().destructive)
                    },
                ))
                .child(dynamic(move || {
                    let label = if ep_state.loading_more.get() {
                        "正在加载…"
                    } else if ep_state.more_error.get().is_some() {
                        "重试加载"
                    } else {
                        "加载更多资源"
                    };
                    ui::button(label)
                        .variant(ui::ButtonVariant::Outline)
                        .size(ui::ButtonSize::Sm)
                        .disabled_when(move || ep_state.loading_more.get())
                        .on_press(move || {
                            if let Some(gid) = active_group.get_untracked() {
                                load_more_episodes(id, gid, ep_state);
                            }
                        })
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
        .into_element()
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
    let resolved = cover_url.map(str::trim).filter(|u| !u.is_empty());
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
        Some(url) => {
            let raw = url.to_owned();
            frame.child(
                image(move || state.thumbnail_url(&raw))
                    .size_full()
                    .object_fit(ResizeMode::Cover),
            )
        }
        None => frame.child(crate::components::bangumi_card::poster_placeholder()),
    }
}
