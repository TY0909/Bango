//! The downloaded episodes of one subscription: large poster on the left,
//! minimal title header and fluid ascending episode grid on the right.

use bango_core::{
    Subscription,
    release::{display_episode_title, parse_release},
};
use nsh_core::prelude::*;

use crate::{
    data::library::{DownloadedEntry, downloaded_entries},
    shell::AppState,
    ui,
};

/// The downloaded releases of one subscription, under its download folder.
pub fn page(state: AppState) -> impl IntoElement {
    let subscription = state.subscription_downloads();
    let folder = subscription
        .as_ref()
        .map(|item| state.subscription_folder(item));
    let refresh = signal(0_u32);

    let entries_memo = computed(move || {
        refresh.get();
        folder
            .as_deref()
            .map(downloaded_entries)
            .unwrap_or_default()
    });

    view()
        .size_full()
        .flex_col()
        .child(super::secondary_header_with_trailing(
            state,
            move || state.close_subscription_downloads(),
            None,
            ui::icon_button(ui::IconName::Refresh, "刷新剧集")
                .tooltip("刷新剧集")
                .on_press(move || refresh.update(|count| *count += 1))
                .into_element(),
        ))
        .child(
            scroll()
                .flex_1()
                .w_full()
                .child(
                    view()
                        .w_full()
                        .items_center()
                        .p_6()
                        .child(ui::page_container().when_some(
                            subscription,
                            move |container, sub| {
                                container.child(two_column_body(state, &sub, entries_memo))
                            },
                        )),
                ),
        )
}

/// Balanced two-column layout: large poster on the left; clean title row and
/// ascending episode grid occupying the remaining width on the right.
fn two_column_body(
    state: AppState,
    subscription: &Subscription,
    entries_memo: Memo<Vec<DownloadedEntry>>,
) -> impl IntoElement {
    let route_key = format!(
        "downloads-{}-{}",
        subscription.bangumi_id.get(),
        subscription.group_id.get()
    );
    view()
        .w_full()
        .flex_row()
        .items_start()
        .gap_6()
        .child(cover_poster(state, route_key, subscription))
        .child(
            ui::growing_column()
                .gap_5()
                .child(right_header(state, subscription))
                .child(episodes_grid(state, entries_memo)),
        )
}

fn cover_poster(
    state: AppState,
    route_key: String,
    subscription: &Subscription,
) -> impl IntoElement {
    let mut poster =
        ui::poster(ui::PosterSize::Detail).hidden_when(move || state.is_hero_entering(&route_key));
    if let Some(url) = subscription
        .cover_url
        .as_deref()
        .map(str::trim)
        .filter(|u| !u.is_empty())
    {
        let raw = url.to_owned();
        poster = poster.src(move || state.thumbnail_url(&raw));
    }
    poster
}

fn right_header(state: AppState, subscription: &Subscription) -> impl IntoElement {
    let bangumi_id = subscription.bangumi_id;
    let group_id = subscription.group_id;
    let title = subscription.bangumi_title.clone();
    let group_name = subscription.group_name.clone();

    view()
        .w_full()
        .flex_row()
        .items_start()
        .justify_between()
        .gap_4()
        .child(
            ui::growing_column()
                .gap_2()
                .child(
                    ui::text(title)
                        .size(ui::TextSize::Xl)
                        .weight(ui::TextWeight::Semibold)
                        .truncate(),
                )
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .child(ui::badge(group_name, ui::BadgeTone::Outline)),
                ),
        )
        .child(
            view().flex_shrink(0.0).child(
                ui::button("查看详情")
                    .variant(ui::ButtonVariant::Outline)
                    .size(ui::ButtonSize::Sm)
                    .on_press(move || state.open_detail_group(bangumi_id, group_id)),
            ),
        )
}

fn episodes_grid(state: AppState, entries_memo: Memo<Vec<DownloadedEntry>>) -> impl IntoElement {
    dynamic(move || {
        let entries = entries_memo.get();
        if entries.is_empty() {
            return ui::empty_state(
                ui::IconName::Download,
                "还没有已下载的剧集",
                "从详情页下载或开启自动下载后，剧集会出现在这里。",
            )
            .into_element();
        }
        ui::tile_grid()
            .child(each(
                move || entries.clone(),
                |entry: &DownloadedEntry| entry.path.clone(),
                move |entry, _| episode_tile(state, entry.get_untracked()),
            ))
            .into_element()
    })
}

fn episode_tile(state: AppState, entry: DownloadedEntry) -> impl IntoElement {
    let is_video = entry.is_video;
    let display_title = if is_video {
        display_episode_title(&entry.name).0
    } else {
        entry.name.clone()
    };
    let subtitle = episode_tile_subtitle(&entry);
    let icon = if is_video {
        ui::IconName::Play
    } else {
        ui::IconName::Folder
    };
    let open_target = entry.path;

    let mut tile = ui::list_item(display_title)
        .leading(
            ui::icon(icon)
                .size(ui::IconSize::Sm)
                .tone(ui::IconTone::Muted),
        )
        .framed(true)
        .key(open_target.to_string_lossy().into_owned())
        .on_press(move || state.open_local_path(open_target.clone(), is_video));
    if !subtitle.is_empty() {
        tile = tile.subtitle(subtitle);
    }
    tile
}

fn episode_tile_subtitle(entry: &DownloadedEntry) -> String {
    if !entry.is_video {
        return "文件夹".to_owned();
    }
    parse_release(&entry.name).tags().join(" · ")
}
