//! Settings: appearance, where downloads go, and the data directory.
//!
//! Settings are infrequent and a medium form, so they open as a dialog over
//! the content (the design guide: "a medium form" gets a dialog; a dialog's
//! width comes from the decision, not from whitespace).

use std::path::PathBuf;

use bango_core::{
    AppearanceMode,
    settings::{UPLOAD_LIMIT_PRESETS, upload_limit_from_key, upload_limit_key},
};
use nsh_base::theme;
use nsh_core::file_dialog::OpenDialog;
use nsh_core::prelude::*;

use crate::{shell::AppState, ui};

/// The settings dialog.
pub fn dialog(state: AppState) -> impl IntoElement {
    ui::dialog("设置")
        .content(
            view()
                .flex_col()
                .gap_4()
                .child(appearance(state))
                .child(ui::separator())
                .child(downloads(state))
                .child(ui::separator())
                .child(upload_limit(state))
                .child(ui::separator())
                .child(updates(state))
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

/// Checks every subscription for new episodes now.
fn updates(state: AppState) -> impl IntoElement {
    row(
        "新剧集",
        ui::button("立即检查")
            .variant(ui::ButtonVariant::Outline)
            .size(ui::ButtonSize::Sm)
            .on_press(move || {
                state.toasts().show("正在检查新剧集…");
                state.check_subscriptions();
            }),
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

/// The version and the dialog that says what this is.
fn about(state: AppState) -> impl IntoElement {
    row(
        concat!("Bango ", env!("CARGO_PKG_VERSION")),
        ui::button("关于")
            .variant(ui::ButtonVariant::Outline)
            .size(ui::ButtonSize::Sm)
            .on_press(move || state.set_dialog_open(true)),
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
