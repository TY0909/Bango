//! The downloaded episodes of one subscription: the videos under its
//! download folder, each one press from playing.

use std::path::PathBuf;

use nsh_base::theme;
use nsh_core::element::FontWeight;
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
    let detail_target = subscription
        .as_ref()
        .map(|item| (item.bangumi_id, item.group_id));
    let heading = subscription
        .as_ref()
        .map(|item| (item.bangumi_title.clone(), item.group_name.clone()));
    let folder = subscription
        .as_ref()
        .map(|subscription| state.subscription_folder(subscription));
    let has_folder = folder.is_some();
    let open = folder.clone();
    let listing = folder.clone();
    let refresh = signal(0_u32);
    view()
        .size_full()
        .flex_col()
        .child(super::secondary_header(
            state,
            move || state.close_subscription_downloads(),
            None,
        ))
        .child(
            scroll().flex_1().w_full().child(
                view().w_full().items_center().p_6().child(
                    view()
                        .w_full()
                        .max_w(px(tokens::grid_max()))
                        .flex_col()
                        .gap_4()
                        .child(
                            view()
                                .w_full()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .gap_4()
                                .child(view().flex_1().flex_col().gap_1().when_some(
                                    heading,
                                    |column, (title, group)| {
                                        column
                                            .child(
                                                text(title)
                                                    .text_lg()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .truncate()
                                                    .text_color(move || theme().foreground),
                                            )
                                            .child(
                                                text(group)
                                                    .text_xs()
                                                    .truncate()
                                                    .text_color(move || theme().muted_foreground),
                                            )
                                    },
                                ))
                                .child(
                                    view()
                                        .flex_row()
                                        .items_center()
                                        .gap_2()
                                        .flex_shrink(0.0)
                                        .when_some(detail_target, |row, (bangumi_id, group_id)| {
                                            row.child(
                                                ui::button("查看详情")
                                                    .variant(ui::ButtonVariant::Outline)
                                                    .size(ui::ButtonSize::Sm)
                                                    .on_press(move || {
                                                        state
                                                            .open_detail_group(bangumi_id, group_id)
                                                    }),
                                            )
                                        })
                                        .child(
                                            ui::button("刷新")
                                                .variant(ui::ButtonVariant::Outline)
                                                .size(ui::ButtonSize::Sm)
                                                .on_press(move || {
                                                    refresh.update(|count| *count += 1)
                                                }),
                                        )
                                        .when(has_folder, |row| {
                                            let folder = open.clone().unwrap_or_default();
                                            row.child(
                                                ui::button("打开文件夹")
                                                    .variant(ui::ButtonVariant::Outline)
                                                    .size(ui::ButtonSize::Sm)
                                                    .on_press(move || {
                                                        open_entry(state, folder.clone(), false)
                                                    }),
                                            )
                                        }),
                                ),
                        )
                        .child(dynamic(move || {
                            refresh.get();
                            let entries = listing
                                .as_deref()
                                .map(downloaded_entries)
                                .unwrap_or_default();
                            if entries.is_empty() {
                                return ui::empty_state(
                                    ui::IconName::Download,
                                    "还没有已下载的剧集",
                                    "从详情页下载的剧集会出现在这里。",
                                )
                                .into_element();
                            }
                            ui::card()
                                .gap(1.0)
                                .child(view().flex_col().gap_1().child(each(
                                    move || entries.clone(),
                                    |entry: &DownloadedEntry| entry.path.clone(),
                                    move |entry, _| {
                                        let entry = entry.get_untracked();
                                        let open_target = entry.path.clone();
                                        let is_video = entry.is_video;
                                        let parent_folder = entry.folder.clone();
                                        let icon = if is_video {
                                            ui::IconName::Play
                                        } else {
                                            ui::IconName::Folder
                                        };
                                        let mut row = ui::list_item(entry.name)
                                            .leading(ui::icon(icon).tone(ui::IconTone::Muted))
                                            .key(entry.path.to_string_lossy().into_owned())
                                            .on_press(move || {
                                                open_entry(state, open_target.clone(), is_video)
                                            });
                                        if is_video {
                                            row = row.trailing(
                                                ui::icon_button(ui::IconName::Folder, "打开文件夹")
                                                    .size(ui::ButtonSize::Sm)
                                                    .tooltip("打开文件夹")
                                                    .on_press(move || {
                                                        open_entry(
                                                            state,
                                                            parent_folder.clone(),
                                                            false,
                                                        )
                                                    }),
                                            );
                                        }
                                        row
                                    },
                                )))
                                .into_element()
                        })),
                ),
            ),
        )
}

/// Opens a video file or folder with the operating system's default handler.
fn open_entry(state: AppState, path: PathBuf, is_video: bool) {
    spawn(async move {
        if open_path(path).await.is_err() {
            let message = if is_video {
                "无法播放这个视频文件"
            } else {
                "无法打开这个文件夹"
            };
            state.toasts().show(message);
        }
    });
}
