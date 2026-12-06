//! One bangumi's page: what it is, the groups releasing it and their
//! episodes.

use bango_core::{ApiError, Bangumi, BangumiId, Episode, SubgroupId, Subscription};
use nsh_base::theme;
use nsh_core::element::{FontWeight, ResizeMode};
use nsh_core::geometry::px;
use nsh_core::prelude::*;

use crate::{
    components::{
        episode_row::{episode_key, episode_row_in},
        error_card::error_card,
        subscribe_button::subscribe_button,
    },
    data,
    shell::AppState,
    ui,
    ui::tokens,
};

/// The detail page of `id`: a secondary page with a pinned header.
pub fn page(state: AppState, id: BangumiId) -> impl IntoElement {
    let detail = resource(
        move || Some(id),
        |id, _| async move { data::catalog::detail(id).await },
    );
    // The selected subtitle group: pre-selected from a subscription card if
    // any, otherwise the first group until the user picks another.
    let group = signal(state.detail_initial_group());
    let episodes = resource(
        move || {
            let bangumi = detail.get()?;
            let group = group
                .get()
                .or_else(|| bangumi.groups.first().map(|group| group.id));
            Some((id, group))
        },
        |(id, group), _| async move { data::catalog::episodes(id, group).await },
    );
    view()
        .size_full()
        .flex_col()
        .child(super::secondary_header(
            state,
            move || state.close_detail(),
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
                        .child(when(
                            move || detail.loading() && detail.get().is_none(),
                            loading,
                        ))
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
                        .child(when(
                            move || detail.get().is_some(),
                            move || {
                                let bangumi = detail.get().unwrap_or_else(empty_bangumi);
                                overview(bangumi.clone())
                            },
                        ))
                        .child(when(
                            move || detail.get().is_some(),
                            move || {
                                let bangumi = detail.get().unwrap_or_else(empty_bangumi);
                                episodes_section(state, bangumi, group, episodes)
                            },
                        )),
                ),
            ),
        )
}

/// What a page about nothing shows while its data is missing.
fn empty_bangumi() -> Bangumi {
    Bangumi {
        id: BangumiId::new(0),
        title: String::new(),
        kind: bango_core::BangumiKind::Tv,
        cover_url: None,
        broadcast_day: None,
        start_date: None,
        updated_at: None,
        description: None,
        seasons: Vec::new(),
        groups: Vec::new(),
    }
}

/// The poster and the synopsis.
fn overview(bangumi: Bangumi) -> impl IntoElement {
    // The source carries hard line breaks for a phone-width page; the
    // synopsis reads as one paragraph here.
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
        .child(
            view()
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
                .when_some(
                    bangumi
                        .cover_url
                        .as_deref()
                        .map(bango_core::api::thumbnail_url),
                    |frame, url| {
                        frame.child(
                            image(url)
                                .size_full()
                                .object_fit(ResizeMode::Cover)
                                .fade_duration(120.0),
                        )
                    },
                ),
        )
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

/// The subtitle groups, the subscription for the selected one and its
/// episodes, together in one framed surface. There is no merged "all
/// groups" choice: the first group is selected until another is picked.
fn episodes_section(
    state: AppState,
    bangumi: Bangumi,
    group: Signal<Option<SubgroupId>>,
    episodes: Resource<Vec<Episode>, ApiError>,
) -> impl IntoElement {
    let first = bangumi.groups.first().map(|group| group.id);
    let tabs = bangumi
        .groups
        .iter()
        .map(|group| {
            ui::tab(
                group.id.get().to_string(),
                format!("{}({})", group.name, group.episode_count),
            )
        })
        .collect::<Vec<_>>();
    let active = move || {
        group
            .get()
            .or(first)
            .map(|id| SharedString::from(id.get().to_string()))
            .unwrap_or_default()
    };
    let on_select = move |id: &str| group.set(id.parse().ok().map(SubgroupId::new));

    let has_groups = !tabs.is_empty();
    let mut column = view().w_full().flex_col().gap_3();
    if has_groups {
        let groups = bangumi.groups.clone();
        let title = bangumi.title.clone();
        let cover = bangumi.cover_url.clone();
        let id = bangumi.id;
        column = column.child(
            view()
                .w_full()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_3()
                .child(view().flex_1().child(ui::tabs(tabs, active, on_select)))
                .child(view().flex_shrink(0.0).child(dynamic(move || {
                    let Some(selected) = group.get().or(first) else {
                        return view().into_element();
                    };
                    let name = groups
                        .iter()
                        .find(|group| group.id == selected)
                        .map(|group| group.name.clone())
                        .unwrap_or_default();
                    subscribe_button(state, id, title.clone(), cover.clone(), selected, name)
                        .into_element()
                }))),
        );
    }

    let mut panel = ui::card().gap(2.0);
    panel = panel.child(
        view()
            .w_full()
            .flex_col()
            .gap_2()
            .child(when(
                move || episodes.loading() && episodes.get().is_none(),
                || ui::skeleton_lines(6),
            ))
            .child(when(
                move || episodes.error().is_some(),
                move || {
                    error_card(
                        move || {
                            episodes
                                .error()
                                .map(|error| error.to_string())
                                .unwrap_or_default()
                        },
                        move || episodes.refetch(),
                    )
                },
            ))
            .child(when(
                move || episodes.get().is_some_and(|items| items.is_empty()) && !episodes.loading(),
                || {
                    ui::empty_state(
                        ui::IconName::Download,
                        "还没有剧集",
                        "这个字幕组还没有发布这一部。",
                    )
                },
            ))
            .child(when(
                move || episodes.get().is_some_and(|items| !items.is_empty()),
                move || {
                    let groups = bangumi.groups.clone();
                    let title = bangumi.title.clone();
                    let cover = bangumi.cover_url.clone();
                    let bangumi_id = bangumi.id;
                    view().w_full().flex_col().gap_1().child(each(
                        move || episodes.get().unwrap_or_default(),
                        episode_key,
                        move |episode, _| {
                            let groups = groups.clone();
                            let title = title.clone();
                            let cover = cover.clone();
                            let folder = move || {
                                let Some(selected) = group.get().or(first) else {
                                    return state.download_dir();
                                };
                                let name = groups
                                    .iter()
                                    .find(|group| group.id == selected)
                                    .map(|group| group.name.clone())
                                    .unwrap_or_default();
                                let subscription = Subscription::new(
                                    bangumi_id,
                                    title.clone(),
                                    cover.clone(),
                                    selected,
                                    name,
                                );
                                state.subscription_folder(&subscription)
                            };
                            episode_row_in(state, episode.get_untracked(), folder)
                        },
                    ))
                },
            )),
    );
    column.child(panel)
}

/// The page's loading state: the poster and the synopsis, as blocks.
fn loading() -> impl IntoElement {
    view()
        .flex_row()
        .items_start()
        .gap_5()
        .child(
            view()
                .w(px(tokens::detail_cover_width()))
                .h(px(tokens::detail_cover_height()))
                .flex_shrink(0.0)
                .rounded(tokens::radius_card())
                .bg(move || theme().muted),
        )
        .child(
            view()
                .flex_1()
                .flex_col()
                .gap_2()
                .child(ui::skeleton())
                .child(ui::skeleton_lines(4)),
        )
}
