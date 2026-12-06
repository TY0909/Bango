//! An episode row: what was released, its live download state, and actions on it.

use std::{path::PathBuf, rc::Rc};

use bango_core::{
    Episode,
    download::{TaskState, format_percent, magnet_info_hash},
    release::parse_release,
};
use nsh_core::element::ClipboardWrite;
use nsh_core::prelude::*;

use crate::{shell::AppState, ui};

/// A row for `episode`, shared by the detail and search pages.
pub fn episode_row(state: AppState, episode: Episode) -> ui::ListItem {
    episode_row_in(state, episode, move || state.download_dir())
}

/// A row for `episode` whose download goes into `download_dir`, read when
/// the user presses it (the detail page follows the selected group).
pub fn episode_row_in(
    state: AppState,
    episode: Episode,
    download_dir: impl Fn() -> PathBuf + 'static,
) -> ui::ListItem {
    let parsed = parse_release(&episode.title);
    let mut meta = Vec::new();
    for tag in parsed.tags() {
        meta.push(tag.to_owned());
    }
    if let Some(size) = &episode.size {
        meta.push(size.clone());
    }
    if let Some(published) = &episode.published_at {
        meta.push(short_date(published));
    }
    let subtitle = meta.join(" · ");
    let mut row = ui::list_item(episode.title.clone())
        .subtitle(subtitle)
        .key(format!("episode-{}", episode_key(&episode)));
    if let Some(ep) = parsed.episode {
        row = row.leading(ui::badge(ep, ui::BadgeTone::Outline));
    }
    let Some(magnet) = episode.magnet else {
        return row;
    };
    let copy = magnet.clone();
    let title = episode.title;
    let torrent_url = episode.torrent;
    let download_dir: Rc<dyn Fn() -> PathBuf> = Rc::new(download_dir);

    row.trailing(
        view()
            .flex_row()
            .items_center()
            .gap_1p5()
            .child(
                ui::icon_button(ui::IconName::Copy, "复制磁力链接")
                    .size(ui::ButtonSize::Sm)
                    .tooltip("复制磁力链接")
                    .on_press(move || copy_magnet(state, copy.clone())),
            )
            .child(dynamic(move || {
                let task = state.downloads().task_for_magnet(&magnet);
                match task {
                    Some(task) => match task.state {
                        TaskState::Fetching | TaskState::Downloading => {
                            let pause_id = task.id.clone();
                            let label = if task.state == TaskState::Fetching {
                                "获取信息".to_owned()
                            } else {
                                format!("下载中 {}", format_percent(task.progress))
                            };
                            view()
                                .flex_row()
                                .items_center()
                                .gap_1p5()
                                .child(ui::badge(label, ui::BadgeTone::Outline))
                                .child(
                                    ui::icon_button(ui::IconName::Pause, "暂停下载")
                                        .size(ui::ButtonSize::Sm)
                                        .tooltip("暂停下载")
                                        .on_press(move || state.downloads().pause(&pause_id)),
                                )
                                .into_element()
                        }
                        TaskState::Paused => {
                            let resume_id = task.id.clone();
                            view()
                                .flex_row()
                                .items_center()
                                .gap_1p5()
                                .child(ui::badge("已暂停", ui::BadgeTone::Neutral))
                                .child(
                                    ui::icon_button(ui::IconName::Play, "继续下载")
                                        .size(ui::ButtonSize::Sm)
                                        .tooltip("继续下载")
                                        .on_press(move || state.downloads().resume(&resume_id)),
                                )
                                .into_element()
                        }
                        TaskState::Completed => {
                            let target = task
                                .video_files
                                .first()
                                .cloned()
                                .or(task.output_dir.clone());
                            let icon_name = if task.video_files.len() == 1 {
                                ui::IconName::Play
                            } else {
                                ui::IconName::Folder
                            };
                            let label = if task.video_files.len() == 1 {
                                "播放视频"
                            } else {
                                "打开文件夹"
                            };
                            view()
                                .flex_row()
                                .items_center()
                                .gap_1p5()
                                .child(ui::badge("已完成", ui::BadgeTone::Success))
                                .when_some(target, |row, path| {
                                    row.child(
                                        ui::icon_button(icon_name, label)
                                            .size(ui::ButtonSize::Sm)
                                            .tooltip(label)
                                            .on_press(move || {
                                                let path = path.clone();
                                                spawn(async move {
                                                    if open_path(path).await.is_err() {
                                                        state.toasts().show("无法打开已下载文件");
                                                    }
                                                });
                                            }),
                                    )
                                })
                                .into_element()
                        }
                        TaskState::Failed | TaskState::Cancelled => {
                            let title = title.clone();
                            let magnet = magnet.clone();
                            let torrent_url = torrent_url.clone();
                            let dir_fn = download_dir.clone();
                            view()
                                .flex_row()
                                .items_center()
                                .gap_1p5()
                                .child(ui::badge(task.state.label(), ui::BadgeTone::Danger))
                                .child(
                                    ui::icon_button(ui::IconName::Download, "下载")
                                        .size(ui::ButtonSize::Sm)
                                        .tooltip("重新下载")
                                        .on_press(move || {
                                            state.downloads().add_episode(
                                                title.clone(),
                                                magnet.clone(),
                                                torrent_url.clone(),
                                                dir_fn(),
                                            );
                                        }),
                                )
                                .into_element()
                        }
                    },
                    None => {
                        if let Some(record) = state.downloads().completed_for_magnet(&magnet)
                            && let Some(target) = record.existing_target()
                        {
                            let single_video = record.existing_video_count() == 1;
                            let icon_name = if single_video {
                                ui::IconName::Play
                            } else {
                                ui::IconName::Folder
                            };
                            let label = if single_video {
                                "播放视频"
                            } else {
                                "打开文件夹"
                            };
                            return view()
                                .flex_row()
                                .items_center()
                                .gap_1p5()
                                .child(ui::badge("已下载", ui::BadgeTone::Success))
                                .child(
                                    ui::icon_button(icon_name, label)
                                        .size(ui::ButtonSize::Sm)
                                        .tooltip(label)
                                        .on_press(move || {
                                            let path = target.clone();
                                            spawn(async move {
                                                if open_path(path).await.is_err() {
                                                    state.toasts().show("无法打开已下载文件");
                                                }
                                            });
                                        }),
                                )
                                .into_element();
                        }
                        let title = title.clone();
                        let magnet = magnet.clone();
                        let torrent_url = torrent_url.clone();
                        let dir_fn = download_dir.clone();
                        ui::icon_button(ui::IconName::Download, "下载")
                            .size(ui::ButtonSize::Sm)
                            .tooltip("开始下载")
                            .on_press(move || {
                                state.downloads().add_episode(
                                    title.clone(),
                                    magnet.clone(),
                                    torrent_url.clone(),
                                    dir_fn(),
                                );
                            })
                            .into_element()
                    }
                }
            })),
    )
}

/// A key that stays with a release across pages and filter changes.
pub fn episode_key(episode: &Episode) -> String {
    episode
        .magnet
        .as_deref()
        .and_then(magnet_info_hash)
        .unwrap_or_else(|| {
            format!(
                "{}-{}",
                episode.published_at.as_deref().unwrap_or_default(),
                episode.title
            )
        })
}

/// Copies `magnet` and reports what the platform answered.
fn copy_magnet(state: AppState, magnet: String) {
    let answer = set_clipboard(magnet);
    spawn(async move {
        match answer.await {
            ClipboardWrite::Failed => state.toasts().show("复制失败:剪贴板不可用"),
            _ => state.toasts().show("已复制磁力链接"),
        }
    });
}

/// `2026-11-21T18:08:27` as the interface shows it (`11-21`).
fn short_date(timestamp: &str) -> String {
    timestamp
        .get(5..10)
        .map(str::to_owned)
        .unwrap_or_else(|| timestamp.to_owned())
}
