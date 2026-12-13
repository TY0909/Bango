//! The downloaded episodes of one subscription: large poster on the left,
//! minimal title header and fluid ascending episode grid on the right.

use bango_core::{
    Subscription,
    release::{display_episode_title, parse_release},
};
use nsh_base::theme;
use nsh_core::element::{FontWeight, ResizeMode};
use nsh_core::geometry::px;
use nsh_core::prelude::*;

use crate::{
    data::library::{DownloadedEntry, downloaded_entries},
    shell::AppState,
    ui,
    ui::tokens,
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
        .child(scroll().flex_1().w_full().child(
            view().w_full().items_center().p_6().child(
                view().w_full().max_w(px(tokens::grid_max())).when_some(
                    subscription,
                    move |container, sub| {
                        container.child(two_column_body(state, &sub, entries_memo))
                    },
                ),
            ),
        ))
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
            view()
                .flex_1()
                .min_w(px(0.0))
                .flex_col()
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
    let raw_cover = subscription
        .cover_url
        .as_deref()
        .map(str::trim)
        .filter(|u| !u.is_empty());
    let poster = view()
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
    match raw_cover {
        Some(url) => {
            let raw = url.to_owned();
            poster.child(
                image(move || state.thumbnail_url(&raw))
                    .size_full()
                    .object_fit(ResizeMode::Cover),
            )
        }
        None => poster.child(crate::components::bangumi_card::poster_placeholder()),
    }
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
            view()
                .flex_1()
                .min_w(px(0.0))
                .flex_col()
                .gap_2()
                .child(
                    text(title)
                        .text_xl()
                        .font_weight(FontWeight::SEMIBOLD)
                        .truncate()
                        .text_color(move || theme().foreground),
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
    let min_w = tokens::card_width() as u32;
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
        view()
            .w_full()
            .grid()
            .grid_template_columns(format!("repeat(auto-fill, minmax({min_w}px, 1fr))"))
            .gap_3()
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
