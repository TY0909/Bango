//! The button that subscribes to a subtitle group, or ends the
//! subscription.

use bango_core::{BangumiId, SubgroupId, Subscription};
use nsh_core::prelude::*;

use crate::{shell::AppState, ui};

/// A small button for one group of one bangumi.
pub fn subscribe_button(
    state: AppState,
    bangumi_id: BangumiId,
    bangumi_title: impl Into<SharedString>,
    original_title: Option<String>,
    cover_url: Option<String>,
    group_id: SubgroupId,
    group_name: impl Into<SharedString>,
) -> impl IntoElement {
    let bangumi_title = bangumi_title.into();
    let group_name = group_name.into();
    let subscribed = move || state.is_subscribed(bangumi_id, group_id);
    let subscription = Subscription::new(
        bangumi_id,
        bangumi_title.to_string(),
        cover_url,
        group_id,
        group_name.to_string(),
    )
    .with_original_title(original_title);
    let join = subscription.clone();
    let leave = subscription;
    view()
        .child(when(subscribed, move || {
            let subscription = join.clone();
            ui::button("已订阅")
                .variant(ui::ButtonVariant::Secondary)
                .size(ui::ButtonSize::Sm)
                .on_press(move || state.request_unsubscribe(&subscription))
        }))
        .child(when(
            move || !subscribed(),
            move || {
                let subscription = leave.clone();
                ui::button("订阅")
                    .variant(ui::ButtonVariant::Primary)
                    .size(ui::ButtonSize::Sm)
                    .on_press(move || state.subscribe(&subscription))
            },
        ))
}
