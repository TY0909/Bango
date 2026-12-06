//! The subtitle groups the user subscribed to, as a wall of posters.

use bango_core::Subscription;
use nsh_base::theme;
use nsh_core::element::FontWeight;
use nsh_core::geometry::px;
use nsh_core::prelude::*;

use crate::{components::bangumi_card::poster_cover, shell::AppState, ui, ui::tokens};

/// Every subscription, oldest first.
pub fn page(state: AppState) -> impl IntoElement {
    view()
        .size_full()
        .flex_col()
        .child(super::secondary_header(
            state,
            move || state.close_subscriptions(),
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
                        .child(when(
                            move || state.subscriptions().is_empty(),
                            || {
                                ui::empty_state(
                                    ui::IconName::List,
                                    "还没有订阅",
                                    "在番剧详情页选择字幕组订阅后,会出现在这里。",
                                )
                            },
                        ))
                        .child(when(
                            move || !state.subscriptions().is_empty(),
                            move || {
                                view()
                                    .w_full()
                                    .flex_row()
                                    .flex_wrap()
                                    .gap_x_5()
                                    .gap_y_6()
                                    .child(each(
                                        move || {
                                            state
                                                .subscriptions()
                                                .iter()
                                                .cloned()
                                                .collect::<Vec<_>>()
                                        },
                                        |subscription: &Subscription| {
                                            (
                                                subscription.bangumi_id.get(),
                                                subscription.group_id.get(),
                                            )
                                        },
                                        move |subscription, _| {
                                            card(state, subscription.get_untracked())
                                        },
                                    ))
                            },
                        )),
                ),
            ),
        )
}

/// One subscription: the poster, the work and its group, and a compact
/// action menu.
///
/// Pressing the card opens its downloaded episodes directly; viewing the
/// original detail page, automatic download settings, and unsubscribing live
/// in the overflow menu.
fn card(state: AppState, subscription: Subscription) -> impl IntoElement {
    let key = format!(
        "subscription-{}-{}",
        subscription.bangumi_id.get(),
        subscription.group_id.get()
    );
    let detail_id = subscription.bangumi_id;
    let detail_group = subscription.group_id;
    let settings = subscription.clone();
    let removed = subscription.clone();
    let downloaded = subscription.clone();
    let new_badge = subscription.clone();
    let auto_badge = subscription.clone();
    let menu_label = format!("{} 更多操作", subscription.bangumi_title);

    let cover = view()
        .relative()
        .w_full()
        .child(poster_cover(subscription.cover_url.as_deref()))
        .child(dynamic(move || {
            let count = state.new_episode_count(&new_badge);
            if count == 0 {
                return view().into_element();
            }
            view()
                .absolute()
                .top_2()
                .right_2()
                .rounded(tokens::radius())
                .bg(move || theme().background)
                .child(ui::badge(format!("{count} 新"), ui::BadgeTone::Success))
                .into_element()
        }));

    let body = nsh_base::button()
        .w_full()
        .flex_col()
        .items_stretch()
        .gap_2()
        .rounded(tokens::radius())
        .accessibility_label(format!("{} 已下载剧集", subscription.bangumi_title))
        .focus_visible(ui::focus_ring)
        .on_press(move || state.open_subscription_downloads(&downloaded))
        .child(cover)
        .child(
            text(subscription.bangumi_title.clone())
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .truncate()
                .text_color(move || theme().foreground),
        );

    let actions = ui::menu(
        ui::icon_button(ui::IconName::More, menu_label)
            .size(ui::ButtonSize::Sm)
            .tooltip("更多操作"),
    )
    .item("查看详情", move || {
        state.open_detail_group(detail_id, detail_group)
    })
    .item("自动下载设置", move || {
        state.request_auto_download(&settings)
    })
    .separator()
    .destructive_item("取消订阅", move || state.request_unsubscribe(&removed));

    view()
        .key(key)
        .w(px(tokens::card_width()))
        .flex_col()
        .items_stretch()
        .gap_1p5()
        .p_2()
        .rounded(tokens::radius_card())
        .hover(|style| style.bg(move || theme().accent))
        .child(body)
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_1()
                .child(
                    text(subscription.group_name.clone())
                        .text_xs()
                        .truncate()
                        .flex_1()
                        .text_color(move || theme().muted_foreground),
                )
                .child(dynamic(move || {
                    let is_auto = state
                        .subscriptions()
                        .get(auto_badge.bangumi_id, auto_badge.group_id)
                        .is_some_and(|item| item.auto_download);
                    if !is_auto {
                        return view().into_element();
                    }
                    ui::badge("自动", ui::BadgeTone::Outline).into_element()
                }))
                .child(actions),
        )
}
