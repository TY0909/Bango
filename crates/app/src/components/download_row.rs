//! One active download card: live progress bar, speed, ETA, peer status, and
//! transport actions.
//!
//! Every visual field subscribes to `state.downloads().task_by_id(&id)` inside
//! a reactive binding so the card updates smoothly in place at 2 Hz without
//! being recreated or losing hover/focus state.

use std::path::PathBuf;

use bango_core::{
    download::{TaskState, format_eta, format_percent, format_rate, format_size},
    release::parse_release,
};
use nsh_base::theme;
use nsh_core::element::FontWeight;
use nsh_core::prelude::*;

use crate::{shell::AppState, ui};

/// Discrete action-bar key so transport buttons only rebuild when a task's
/// state or output folder actually changes, never on 2 Hz progress ticks.
#[derive(Clone, PartialEq, Eq)]
struct DownloadActionKey {
    state: TaskState,
    output_dir: Option<PathBuf>,
}

/// A live-updating card for the active download `id` in the downloads sheet.
pub fn download_row(state: AppState, id: String) -> impl IntoElement {
    let id_header = id.clone();
    let id_actions = id.clone();
    let id_progress = id.clone();
    let id_indet = id.clone();
    let id_tone = id.clone();
    let id_left = id.clone();
    let id_left_tone = id.clone();
    let id_right = id.clone();
    let id_right_tone = id.clone();

    let initial_title = state
        .downloads()
        .task_by_id(&id)
        .map(|task| task.title)
        .unwrap_or_default();
    let parsed = parse_release(&initial_title);
    let episode_badge = parsed.episode;
    let action_key = computed(move || {
        state
            .downloads()
            .task_by_id(&id_actions)
            .map(|task| DownloadActionKey {
                state: task.state,
                output_dir: task.output_dir,
            })
    });

    ui::card()
        .gap(2.5)
        .child(
            view()
                .w_full()
                .flex_row()
                .items_center()
                .gap_2()
                .when_some(episode_badge, |row, ep| {
                    row.child(ui::badge(ep, ui::BadgeTone::Outline))
                })
                .child(
                    text(move || {
                        state
                            .downloads()
                            .task_by_id(&id_header)
                            .map(|task| task.title)
                            .unwrap_or_else(|| initial_title.clone())
                    })
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .truncate()
                    .flex_1()
                    .text_color(move || theme().foreground),
                )
                .child({
                    let id_for_actions = id.clone();
                    dynamic(move || {
                        let Some(key) = action_key.get() else {
                            return view().into_element();
                        };
                        let pause_id = id_for_actions.clone();
                        let resume_id = id_for_actions.clone();
                        let cancel_id = id_for_actions.clone();
                        let forget_id = id_for_actions.clone();
                        let folder_target = key.output_dir;
                        let badge_tone = match key.state {
                            TaskState::Failed => ui::BadgeTone::Danger,
                            TaskState::Paused => ui::BadgeTone::Neutral,
                            _ => ui::BadgeTone::Outline,
                        };
                        view()
                            .flex_row()
                            .items_center()
                            .gap_1()
                            .flex_shrink(0.0)
                            .when(
                                matches!(
                                    key.state,
                                    TaskState::Fetching | TaskState::Paused | TaskState::Failed
                                ),
                                |row| row.child(ui::badge(key.state.label(), badge_tone)),
                            )
                            .when(key.state == TaskState::Downloading, |row| {
                                row.child(
                                    ui::icon_button(ui::IconName::Pause, "暂停下载")
                                        .size(ui::ButtonSize::Sm)
                                        .tooltip("暂停下载")
                                        .on_press(move || state.downloads().pause(&pause_id)),
                                )
                            })
                            .when(key.state == TaskState::Paused, |row| {
                                row.child(
                                    ui::icon_button(ui::IconName::Play, "继续下载")
                                        .size(ui::ButtonSize::Sm)
                                        .tooltip("继续下载")
                                        .on_press(move || state.downloads().resume(&resume_id)),
                                )
                            })
                            .when_some(folder_target, |row, folder| {
                                row.child(
                                    ui::icon_button(ui::IconName::Folder, "打开文件夹")
                                        .size(ui::ButtonSize::Sm)
                                        .tooltip("打开文件夹")
                                        .on_press(move || open_local_path(state, folder.clone())),
                                )
                            })
                            .when(
                                matches!(
                                    key.state,
                                    TaskState::Fetching
                                        | TaskState::Downloading
                                        | TaskState::Paused
                                ),
                                |row| {
                                    row.child(
                                        ui::icon_button(ui::IconName::Close, "取消下载")
                                            .size(ui::ButtonSize::Sm)
                                            .tooltip("取消下载")
                                            .on_press(move || {
                                                state.downloads().cancel(&cancel_id, state.toasts())
                                            }),
                                    )
                                },
                            )
                            .when(key.state == TaskState::Failed, |row| {
                                row.child(
                                    ui::icon_button(ui::IconName::Trash, "移除失败任务")
                                        .size(ui::ButtonSize::Sm)
                                        .tooltip("移除")
                                        .on_press(move || state.downloads().forget(&forget_id)),
                                )
                            })
                            .into_element()
                    })
                }),
        )
        .child(
            ui::progress_live(
                move || {
                    state
                        .downloads()
                        .task_by_id(&id_progress)
                        .map(|task| (task.progress * 100.0) as f32)
                        .unwrap_or(0.0)
                },
                "下载进度",
            )
            .indeterminate_when(move || {
                state
                    .downloads()
                    .task_by_id(&id_indet)
                    .is_some_and(|task| task.state == TaskState::Fetching)
            })
            .tone_live(move || {
                match state
                    .downloads()
                    .task_by_id(&id_tone)
                    .map(|task| task.state)
                {
                    Some(TaskState::Failed) => ui::ProgressTone::Danger,
                    Some(TaskState::Completed) => ui::ProgressTone::Success,
                    _ => ui::ProgressTone::Primary,
                }
            }),
        )
        .child(
            view()
                .w_full()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    text(move || {
                        let Some(task) = state.downloads().task_by_id(&id_left) else {
                            return String::new();
                        };
                        match task.state {
                            TaskState::Fetching => "正在获取种子元数据…".to_owned(),
                            TaskState::Failed => task
                                .error
                                .unwrap_or_else(|| "下载失败，可移除后重试".to_owned()),
                            _ if task.total > 0 => format!(
                                "{} · {} / {}",
                                format_percent(task.progress),
                                format_size(task.downloaded),
                                format_size(task.total)
                            ),
                            _ => "准备开始…".to_owned(),
                        }
                    })
                    .text_xs()
                    .truncate()
                    .flex_1()
                    .text_color(move || {
                        let failed = state
                            .downloads()
                            .task_by_id(&id_left_tone)
                            .is_some_and(|task| task.state == TaskState::Failed);
                        if failed {
                            theme().destructive
                        } else {
                            theme().muted_foreground
                        }
                    }),
                )
                .child(
                    text(move || {
                        let Some(task) = state.downloads().task_by_id(&id_right) else {
                            return String::new();
                        };
                        match task.state {
                            TaskState::Downloading => {
                                let mut parts = Vec::new();
                                if task.download_rate > 0 {
                                    parts.push(format!("↓ {}", format_rate(task.download_rate)));
                                    let remaining = task.total.saturating_sub(task.downloaded);
                                    if let Some(eta) = format_eta(remaining, task.download_rate) {
                                        parts.push(eta);
                                    }
                                }
                                if task.peers > 0 {
                                    parts.push(format!("{} 节点", task.peers));
                                } else if task.peers_connecting > 0 || task.peers_seen > 0 {
                                    parts.push(format!(
                                        "连接中 {} / 发现 {}",
                                        task.peers_connecting, task.peers_seen
                                    ));
                                } else if parts.is_empty() {
                                    parts.push("寻找节点…".to_owned());
                                }
                                parts.join(" · ")
                            }
                            TaskState::Paused => "已暂停".to_owned(),
                            TaskState::Fetching => "连接来源…".to_owned(),
                            _ => String::new(),
                        }
                    })
                    .text_xs()
                    .flex_shrink(0.0)
                    .text_color(move || {
                        let transferring = state
                            .downloads()
                            .task_by_id(&id_right_tone)
                            .is_some_and(|task| {
                                task.state == TaskState::Downloading && task.download_rate > 0
                            });
                        if transferring {
                            theme().primary
                        } else {
                            theme().muted_foreground
                        }
                    }),
                ),
        )
}

fn open_local_path(state: AppState, path: PathBuf) {
    spawn(async move {
        if open_path(path).await.is_err() {
            state.toasts().show("无法打开目标路径");
        }
    });
}
