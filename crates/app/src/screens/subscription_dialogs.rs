//! The dialogs of a subscription: ending it, and its automatic downloads.

use bango_core::{
    AutoDownloadMode, Episode, release::parse_release, subscriptions::select_episodes_for_auto,
};
use nsh_base::theme;
use nsh_core::prelude::*;

use crate::{data, shell::AppState, ui};

/// The confirmation before ending a subscription: whether its download
/// folder goes too, off by default.
pub fn unsubscribe_dialog(state: AppState) -> impl IntoElement {
    when(
        move || state.pending_unsubscribe().is_some(),
        move || {
            let Some(subscription) = state.pending_unsubscribe() else {
                return view().into_element();
            };
            let remove_folder = signal(false);
            let (bangumi, group) = (
                subscription.bangumi_title.clone(),
                subscription.group_name.clone(),
            );
            ui::dialog("取消订阅")
                .description(format!("取消「{bangumi}」的「{group}」订阅？"))
                .content(view().flex_col().gap_2().child(ui::checkbox(
                    move || remove_folder.get(),
                    "同时删除对应文件夹",
                    move |next| remove_folder.set(next),
                )))
                .footer(
                    ui::button("返回")
                        .variant(ui::ButtonVariant::Secondary)
                        .on_press(move || state.cancel_unsubscribe()),
                )
                .footer(
                    ui::button("确认取消")
                        .variant(ui::ButtonVariant::Danger)
                        .on_press(move || state.confirm_unsubscribe(remove_folder.get())),
                )
                .on_cancel(move || state.cancel_unsubscribe())
                .into_element()
        },
    )
}

/// The automatic download settings of one subscription, with a 3-way override
/// (`跟随全局 / 自定义 / 关闭`), live filtering preview, and optional backfill.
pub fn auto_download_dialog(state: AppState) -> impl IntoElement {
    when(
        move || state.pending_auto_download().is_some(),
        move || {
            let Some(subscription) = state.pending_auto_download() else {
                return view().into_element();
            };
            let mode = signal(subscription.effective_mode());
            let include = signal(subscription.auto_download_include.clone());
            let exclude = signal(subscription.auto_download_exclude.clone());
            let download_existing = signal(false);
            let subtitle = format!(
                "{} · {}",
                subscription.bangumi_title, subscription.group_name
            );
            let sub_key = (subscription.bangumi_id, subscription.group_id);
            let sub_for_fetch = subscription.clone();
            let episodes = resource(
                move || Some(sub_key),
                move |_, _| {
                    let sub = sub_for_fetch.clone();
                    async move { data::catalog::subscription_episodes(&sub).await }
                },
            );
            let folder = state.subscription_folder(&subscription);
            let local_episodes = std::rc::Rc::new(data::library::local_episode_labels(&folder));
            let saved = subscription;
            let mode_tabs = AutoDownloadMode::ALL
                .iter()
                .map(|m| ui::tab(m.key(), m.label()))
                .collect::<Vec<_>>();
            ui::dialog("订阅设置")
                .description(subtitle)
                .content(
                    view()
                        .flex_col()
                        .gap_4()
                        .child(
                            view()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .gap_3()
                                .child(
                                    text("自动下载")
                                        .text_sm()
                                        .text_color(move || theme().foreground),
                                )
                                .child(ui::tabs(
                                    mode_tabs,
                                    move || SharedString::from(mode.get().key()),
                                    move |key| {
                                        if let Some(next) = AutoDownloadMode::from_key(key) {
                                            mode.set(next);
                                        }
                                    },
                                )),
                        )
                        .child(when(
                            move || mode.get() == AutoDownloadMode::Inherit,
                            move || {
                                text(move || {
                                    let prefs = state.auto_download_prefs();
                                    if prefs.enabled {
                                        format!("当前全局偏好：{}", prefs.summary())
                                    } else {
                                        format!(
                                            "全局自动下载未开启（偏好：{}），可在设置中开启",
                                            prefs.summary()
                                        )
                                    }
                                })
                                .text_xs()
                                .text_color(move || theme().muted_foreground)
                            },
                        ))
                        .child(when(
                            move || mode.get() == AutoDownloadMode::Disabled,
                            || {
                                text("此订阅仅检查新剧集提醒，不自动下载。")
                                    .text_xs()
                                    .text_color(move || theme().muted_foreground)
                            },
                        ))
                        .child(when(
                            move || mode.get() == AutoDownloadMode::Custom,
                            move || {
                                view()
                                    .flex_col()
                                    .gap_3()
                                    .child(ui::separator())
                                    .child(
                                        ui::field("包含规则").control(
                                            ui::input(move || include.get(), "包含关键词")
                                                .clearable(true)
                                                .on_change(move |text| {
                                                    include.set(text.to_owned())
                                                }),
                                        ),
                                    )
                                    .child(
                                        ui::field("排除规则").control(
                                            ui::input(move || exclude.get(), "排除关键词")
                                                .clearable(true)
                                                .on_change(move |text| {
                                                    exclude.set(text.to_owned())
                                                }),
                                        ),
                                    )
                                    .child(
                                        text("自定义规则优先级高于全局偏好。多个关键词用空格或逗号分隔。")
                                            .text_xs()
                                            .text_color(move || theme().muted_foreground),
                                    )
                            },
                        ))
                        .child(when(
                            move || mode.get() != AutoDownloadMode::Disabled,
                            move || {
                                rule_preview(
                                    state,
                                    episodes,
                                    mode,
                                    include,
                                    exclude,
                                    local_episodes.clone(),
                                )
                            },
                        ))
                        .child(when(
                            move || {
                                mode.get() == AutoDownloadMode::Custom
                                    || (mode.get() == AutoDownloadMode::Inherit
                                        && state.auto_download_prefs().enabled)
                            },
                            move || {
                                ui::checkbox(
                                    move || download_existing.get(),
                                    "保存时立即下载当前符合规则的已有剧集",
                                    move |next| download_existing.set(next),
                                )
                            },
                        )),
                )
                .footer(
                    ui::button("取消")
                        .variant(ui::ButtonVariant::Secondary)
                        .on_press(move || state.close_auto_download()),
                )
                .footer(
                    ui::button("保存")
                        .variant(ui::ButtonVariant::Primary)
                        .on_press(move || {
                            state.save_auto_download(
                                &saved,
                                mode.get(),
                                include.get(),
                                exclude.get(),
                                download_existing.get(),
                                episodes.get(),
                            )
                        }),
                )
                .on_cancel(move || state.close_auto_download())
                .into_element()
        },
    )
}

/// Live preview of episodes matching either the global preferences (`Inherit`)
/// or this subscription's custom rules (`Custom`), deduplicated per episode.
fn rule_preview(
    state: AppState,
    episodes: Resource<Vec<Episode>, bango_core::ApiError>,
    mode: Signal<AutoDownloadMode>,
    include: Signal<String>,
    exclude: Signal<String>,
    local_episodes: std::rc::Rc<std::collections::HashSet<String>>,
) -> impl IntoElement {
    ui::card().gap(2.0).child(dynamic(move || {
        if episodes.loading() && episodes.get().is_none() {
            return view()
                .flex_col()
                .gap_2()
                .child(
                    text("正在加载剧集以预览过滤效果…")
                        .text_xs()
                        .text_color(move || theme().muted_foreground),
                )
                .child(ui::skeleton_lines(3))
                .into_element();
        }
        let Some(all) = episodes.get() else {
            return text("暂时无法加载剧集列表，保存后仍会按规则生效。")
                .text_xs()
                .text_color(move || theme().muted_foreground)
                .into_element();
        };
        let total = all.len();
        let current_mode = mode.get();
        let inc = include.get();
        let exc = exclude.get();
        let global_prefs = state.auto_download_prefs();
        let matched = select_episodes_for_auto(&all, current_mode, &inc, &exc, &global_prefs);
        let hit_count = matched.len();
        let count_tone = if hit_count > 0 {
            ui::BadgeTone::Success
        } else {
            ui::BadgeTone::Danger
        };
        let header = view()
            .w_full()
            .flex_row()
            .items_center()
            .justify_between()
            .gap_2()
            .child(
                text("规则过滤预览")
                    .text_xs()
                    .text_color(move || theme().muted_foreground),
            )
            .child(ui::badge(
                format!("命中 {hit_count} / 共 {total} 集"),
                count_tone,
            ));

        if matched.is_empty() {
            return view()
                .flex_col()
                .gap_2()
                .child(header)
                .child(
                    text("当前规则没有匹配到任何剧集，请放宽或调整条件。")
                        .text_xs()
                        .text_color(move || theme().muted_foreground),
                )
                .into_element();
        }

        let rows = view()
            .flex_col()
            .gap_2()
            .children(matched.into_iter().map(|episode| {
                let parsed = parse_release(&episode.title);
                let tags = parsed.tags().join(" · ");
                let on_disk = parsed
                    .episode
                    .as_deref()
                    .is_some_and(|ep| local_episodes.contains(ep))
                    || episode.magnet.as_deref().is_some_and(|magnet| {
                        state.downloads().completed_for_magnet(magnet).is_some()
                    });
                let mut top = view().w_full().flex_row().items_center().gap_1p5();
                if let Some(ep) = parsed.episode {
                    top = top.child(ui::badge(ep, ui::BadgeTone::Outline));
                }
                if !tags.is_empty() {
                    top = top.child(
                        text(tags)
                            .text_xs()
                            .flex_1()
                            .text_color(move || theme().muted_foreground),
                    );
                } else {
                    top = top.child(view().flex_1());
                }
                top = top.child(if on_disk {
                    ui::badge("已在本地", ui::BadgeTone::Neutral)
                } else {
                    ui::badge("待下载", ui::BadgeTone::Success)
                });
                view()
                    .w_full()
                    .flex_col()
                    .gap_1()
                    .pb_2()
                    .border_b_1()
                    .border_color(move || theme().border)
                    .child(top)
                    .child(
                        text(episode.title.clone())
                            .text_xs()
                            .text_color(move || theme().foreground),
                    )
            }));

        view()
            .flex_col()
            .gap_2()
            .child(header)
            .child(scroll().max_h_48().w_full().child(rows))
            .into_element()
    }))
}
