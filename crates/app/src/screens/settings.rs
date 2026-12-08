//! Settings: appearance, where downloads go, and the data directory.
//!
//! Settings are infrequent and a medium form, so they open as a dialog over
//! the content (the design guide: "a medium form" gets a dialog; a dialog's
//! width comes from the decision, not from whitespace).

use std::path::PathBuf;

use bango_core::{
    AppearanceMode, LanguagePref, ResolutionPref,
    settings::{UPLOAD_LIMIT_PRESETS, upload_limit_from_key, upload_limit_key},
};
use nsh_base::theme;
use nsh_core::file_dialog::OpenDialog;
use nsh_core::prelude::*;

use crate::{
    shell::{AppState, UpdateStatus},
    ui,
};

/// The settings dialog.
pub fn dialog(state: AppState) -> impl IntoElement {
    ui::dialog("设置")
        .content(
            view()
                .flex_col()
                .gap_4()
                .child(appearance(state))
                .child(ui::separator())
                .child(auto_download(state))
                .child(ui::separator())
                .child(downloads(state))
                .child(ui::separator())
                .child(upload_limit(state))
                .child(ui::separator())
                .child(data(state))
                .child(ui::separator())
                .child(about(state)),
        )
        .footer(
            ui::button("关闭")
                .variant(ui::ButtonVariant::Secondary)
                .on_press(move || state.set_settings_open(false)),
        )
        .on_cancel(move || state.set_settings_open(false))
}

/// A label and its control on one line.
fn row(label: &'static str, control: impl IntoElement) -> impl IntoElement {
    view()
        .w_full()
        .flex_row()
        .items_center()
        .gap_4()
        .child(
            text(label)
                .text_sm()
                .flex_1()
                .text_color(move || theme().foreground),
        )
        .child(view().flex_row().child(control))
}

/// The appearance: the system's, or one of the app's own.
fn appearance(state: AppState) -> impl IntoElement {
    view().flex_col().gap_2().child(row(
        "外观",
        ui::tabs(
            vec![
                ui::tab(AppearanceMode::System.key(), AppearanceMode::System.label()),
                ui::tab(AppearanceMode::Light.key(), AppearanceMode::Light.label()),
                ui::tab(AppearanceMode::Dark.key(), AppearanceMode::Dark.label()),
            ],
            move || SharedString::from(state.appearance().key()),
            move |key| {
                if let Some(mode) = AppearanceMode::from_key(key) {
                    state.set_appearance(mode);
                }
            },
        ),
    ))
}

/// Global automatic download preferences shared by inheriting subscriptions.
fn auto_download(state: AppState) -> impl IntoElement {
    let language_tabs = LanguagePref::ALL
        .iter()
        .map(|pref| ui::tab(pref.key(), pref.label()))
        .collect::<Vec<_>>();
    let resolution_tabs = ResolutionPref::ALL
        .iter()
        .map(|pref| ui::tab(pref.key(), pref.label()))
        .collect::<Vec<_>>();

    view()
        .flex_col()
        .gap_2p5()
        .child(row(
            "自动下载新剧集",
            ui::switch(
                move || state.auto_download_prefs().enabled,
                "自动下载新剧集",
                move |on| {
                    let mut prefs = state.auto_download_prefs();
                    prefs.enabled = on;
                    state.set_auto_download_prefs(prefs);
                },
            ),
        ))
        .child(when(
            move || !state.auto_download_prefs().enabled,
            || {
                text("开启后将按全局偏好自动下载「跟随全局」订阅的新剧集。")
                    .text_xs()
                    .text_color(move || theme().muted_foreground)
            },
        ))
        .child(when(
            move || state.auto_download_prefs().enabled,
            move || {
                view()
                    .flex_col()
                    .gap_2p5()
                    .child(row(
                        "字幕语言",
                        ui::tabs(
                            language_tabs.clone(),
                            move || SharedString::from(state.auto_download_prefs().language.key()),
                            move |key| {
                                if let Some(lang) = LanguagePref::from_key(key) {
                                    let mut prefs = state.auto_download_prefs();
                                    prefs.language = lang;
                                    state.set_auto_download_prefs(prefs);
                                }
                            },
                        ),
                    ))
                    .child(row(
                        "画质偏好",
                        ui::tabs(
                            resolution_tabs.clone(),
                            move || {
                                SharedString::from(state.auto_download_prefs().resolution.key())
                            },
                            move |key| {
                                if let Some(res) = ResolutionPref::from_key(key) {
                                    let mut prefs = state.auto_download_prefs();
                                    prefs.resolution = res;
                                    state.set_auto_download_prefs(prefs);
                                }
                            },
                        ),
                    ))
                    .child(
                        text(move || state.auto_download_prefs().explanation())
                            .text_xs()
                            .text_color(move || theme().muted_foreground),
                    )
            },
        ))
}

/// Where new downloads are saved.
fn downloads(state: AppState) -> impl IntoElement {
    view()
        .flex_col()
        .gap_2()
        .child(row(
            "下载目录",
            ui::button("选择文件夹")
                .variant(ui::ButtonVariant::Outline)
                .size(ui::ButtonSize::Sm)
                .on_press(move || choose_folder(state)),
        ))
        .child(
            text(move || state.download_dir().display().to_string())
                .text_xs()
                .text_color(move || theme().muted_foreground),
        )
}

/// Global upload speed limit; seeding continues by default.
fn upload_limit(state: AppState) -> impl IntoElement {
    let options = UPLOAD_LIMIT_PRESETS
        .iter()
        .map(|(_, key, label)| ui::select_option(*key, *label))
        .collect::<Vec<_>>();
    view()
        .flex_col()
        .gap_1p5()
        .child(row(
            "上传限速",
            ui::select(
                options,
                move || SharedString::from(upload_limit_key(state.upload_limit_kbps())),
                "上传限速",
                move |key| state.set_upload_limit_kbps(upload_limit_from_key(key)),
            ),
        ))
        .child(
            text("下载完成后保持做种，可按需限制上传速率。")
                .text_xs()
                .text_color(move || theme().muted_foreground),
        )
}

/// Where the app keeps its settings, subscriptions and download session.
fn data(state: AppState) -> impl IntoElement {
    let dir = state.data_dir();
    view()
        .flex_col()
        .gap_2()
        .child(row(
            "数据目录",
            ui::button("打开")
                .variant(ui::ButtonVariant::Outline)
                .size(ui::ButtonSize::Sm)
                .on_press(move || {
                    if let Some(dir) = state.data_dir() {
                        open_directory(state, dir);
                    }
                }),
        ))
        .child(
            text(move || match dir.clone() {
                Some(dir) => dir.display().to_string(),
                None => "这个平台没有数据目录".to_owned(),
            })
            .text_xs()
            .text_color(move || theme().muted_foreground),
        )
}

/// The version, in-app self-update controls, and the about dialog trigger.
fn about(state: AppState) -> impl IntoElement {
    view()
        .flex_col()
        .gap_2()
        .child(row(
            concat!("Bango ", env!("CARGO_PKG_VERSION")),
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(update_action_button(state))
                .child(
                    ui::button("关于")
                        .variant(ui::ButtonVariant::Outline)
                        .size(ui::ButtonSize::Sm)
                        .on_press(move || state.set_dialog_open(true)),
                ),
        ))
        .child(update_status_detail(state))
}

/// Action button for checking, installing or opening an application update.
fn update_action_button(state: AppState) -> impl IntoElement {
    dynamic(move || match state.update_status() {
        UpdateStatus::Idle | UpdateStatus::UpToDate | UpdateStatus::Error(_) => {
            ui::button("检查更新")
                .variant(ui::ButtonVariant::Outline)
                .size(ui::ButtonSize::Sm)
                .on_press(move || state.check_for_app_update())
                .into_element()
        }
        UpdateStatus::Checking => ui::button("检查中…")
            .variant(ui::ButtonVariant::Outline)
            .size(ui::ButtonSize::Sm)
            .disabled(true)
            .into_element(),
        UpdateStatus::Available(available) if available.can_install => ui::button("更新并重启")
            .variant(ui::ButtonVariant::Primary)
            .size(ui::ButtonSize::Sm)
            .on_press(move || state.install_app_update())
            .into_element(),
        UpdateStatus::Available(_) => ui::button("前往下载")
            .variant(ui::ButtonVariant::Primary)
            .size(ui::ButtonSize::Sm)
            .on_press(move || state.open_update_download())
            .into_element(),
        UpdateStatus::Downloading(_) => ui::button("下载中…")
            .variant(ui::ButtonVariant::Primary)
            .size(ui::ButtonSize::Sm)
            .disabled(true)
            .into_element(),
        UpdateStatus::Installing(_) => ui::button("安装中…")
            .variant(ui::ButtonVariant::Primary)
            .size(ui::ButtonSize::Sm)
            .disabled(true)
            .into_element(),
    })
}

/// Compact status line and progress bar below the version row during/after updates.
fn update_status_detail(state: AppState) -> impl IntoElement {
    when(
        move || !matches!(state.update_status(), UpdateStatus::Idle),
        move || {
            view()
                .flex_col()
                .gap_1p5()
                .child(
                    text(move || match state.update_status() {
                        UpdateStatus::Idle => String::new(),
                        UpdateStatus::Checking => "正在检查新版本…".to_owned(),
                        UpdateStatus::UpToDate => "当前已是最新版本".to_owned(),
                        UpdateStatus::Available(available) if available.can_install => {
                            format!("发现新版本 v{}，可一键更新并重启。", available.version)
                        }
                        UpdateStatus::Available(available) => {
                            format!("发现新版本 v{}，请前往发布页下载更新。", available.version)
                        }
                        UpdateStatus::Downloading(version) => {
                            format!("正在下载并校验 v{version}…")
                        }
                        UpdateStatus::Installing(version) => {
                            format!("正在安装 v{version} 并准备重启…")
                        }
                        UpdateStatus::Error(error) => format!("更新失败：{error}"),
                    })
                    .text_xs()
                    .text_color(move || match state.update_status() {
                        UpdateStatus::Available(_) => theme().primary,
                        UpdateStatus::Error(_) => theme().destructive,
                        _ => theme().muted_foreground,
                    }),
                )
                .child(when(
                    move || {
                        matches!(
                            state.update_status(),
                            UpdateStatus::Downloading(_) | UpdateStatus::Installing(_)
                        )
                    },
                    move || {
                        ui::progress_live(|| 0.0, "更新进度")
                            .indeterminate_when(|| true)
                            .into_element()
                    },
                ))
        },
    )
}

/// Shows the folder picker and keeps what the user chose.
fn choose_folder(state: AppState) {
    spawn(async move {
        match pick_paths(OpenDialog::folders().title("选择下载目录")).await {
            Ok(Some(paths)) => {
                if let Some(dir) = paths.into_iter().next() {
                    state.set_download_dir(Some(dir));
                    state.toasts().show("下载目录已更新");
                }
            }
            Ok(None) => {}
            Err(error) => state.toasts().show(format!("无法打开选择器:{error}")),
        }
    });
}

/// Opens `dir` in the system's file manager.
fn open_directory(state: AppState, dir: PathBuf) {
    spawn(async move {
        if open_path(dir).await.is_err() {
            state.toasts().show("无法打开这个目录");
        }
    });
}
