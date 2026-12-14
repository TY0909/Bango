//! The downloads sheet at the window's right edge: active downloads only,
//! updating live in place. Completed tasks leave the list automatically and
//! continue seeding quietly in the background.

use nsh_core::prelude::*;

use super::AppState;
use crate::ui;

/// The downloads sheet, at the window's right edge.
pub(super) fn downloads_sheet(state: AppState) -> impl IntoElement {
    let chrome = state.chrome();
    when(
        move || chrome.sheet_present(),
        move || {
            ui::sheet("下载中心")
                .open(move || chrome.sheet_open())
                .on_closed(move || chrome.finish_sheet_close())
                .content(download_list(state))
                .footer(downloads_footer(state))
                .on_close(move || chrome.set_sheet_open(false))
        },
    )
}

/// Live aggregate rate and background seeding status pinned at the bottom.
fn downloads_footer(state: AppState) -> impl IntoElement {
    view().w_full().flex_row().items_center().gap_2().child(
        ui::text(move || {
            let downloads = state.downloads();
            let active = downloads.active_count();
            let seeding = downloads.seeding_count();
            let down = downloads.total_download_rate();
            let up = downloads.total_upload_rate();
            let mut parts = Vec::new();
            if active > 0 {
                parts.push(format!("{active} 个下载中"));
            }
            if down > 0 {
                parts.push(format!("↓ {}", bango_core::download::format_rate(down)));
            }
            if seeding > 0 && active == 0 {
                parts.push(format!("后台做种 {seeding} 个"));
            }
            if up > 0 {
                parts.push(format!("↑ {}", bango_core::download::format_rate(up)));
            }
            parts.join(" · ")
        })
        .size(ui::TextSize::Xs)
        .tone(ui::TextTone::Muted),
    )
}

/// Active downloads keyed by info hash so cards update smoothly without
/// recreating on every tick, and completed items leave automatically.
fn download_list(state: AppState) -> impl IntoElement {
    let downloads = state.downloads();
    scroll().flex_1().w_full().child(
        view()
            .flex_col()
            .gap_3()
            .child(when(
                move || downloads.error().is_some(),
                move || {
                    ui::text(move || {
                        downloads
                            .error()
                            .map(|error| error.to_string())
                            .unwrap_or_default()
                    })
                    .size(ui::TextSize::Xs)
                    .tone(ui::TextTone::Danger)
                },
            ))
            .child(when(
                move || downloads.active_tasks().is_empty(),
                || {
                    ui::empty_state(
                        ui::IconName::Download,
                        "没有正在下载的任务",
                        "下载完成后会自动移出列表，可在「我的订阅」中随时播放。",
                    )
                },
            ))
            .child(view().flex_col().gap_2p5().child(each(
                move || {
                    downloads
                        .active_tasks()
                        .into_iter()
                        .map(|task| task.id)
                        .collect::<Vec<_>>()
                },
                |id: &String| id.clone(),
                move |id, _| {
                    crate::components::download_row::download_row(state, id.get_untracked())
                },
            ))),
    )
}
