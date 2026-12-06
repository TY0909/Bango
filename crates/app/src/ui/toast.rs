//! Toasts: short confirmations at the window's corner, on `nsh_base`'s
//! toast stack.
//!
//! The manager owns the lifecycle (entrance, timeout, exit); the app shows
//! what it reports. One [`Toasts`] per app root, placed with
//! [`Toasts::host`] and shown with [`Toasts::show`].

use std::time::Duration;

use nsh_base::{
    Anchor, ToastManager, ToastMotion, ToastOptions, ToastStackState, ToastTransitionStatus, theme,
    toast, toast_stack,
};
use nsh_core::geometry::px;
use nsh_core::prelude::*;
use nsh_core::time::now;

use crate::ui::tokens;

/// What a toast says.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Message {
    title: SharedString,
}

/// The app's toasts.
#[derive(Clone, Copy)]
pub struct Toasts {
    manager: Stored<ToastManager<u64, Message>>,
    shown: Signal<Vec<(u64, Message, ToastTransitionStatus)>>,
    state: ToastStackState,
    next: Stored<u64>,
}

/// Creates the app's toasts. Call it where the app root's owner is current.
pub fn toasts() -> Toasts {
    let toasts = Toasts {
        manager: stored(ToastManager::new(ToastMotion::sonner())),
        shown: signal(Vec::new()),
        state: ToastStackState::new(),
        next: stored(0_u64),
    };
    // The lifecycle moves with time, not with the app's renders.
    set_interval(Duration::from_millis(50), move || toasts.tick());
    toasts
}

impl Toasts {
    /// Shows `title` for a few seconds.
    pub fn show(&self, title: impl Into<SharedString>) {
        let id = self.next.with(|next| {
            let id = *next;
            *next += 1;
            id
        });
        self.manager.with(|manager| {
            manager.push(
                id,
                Message {
                    title: title.into(),
                },
                ToastOptions::timeout(Some(Duration::from_secs(3))),
                now(),
            );
        });
        self.tick();
    }

    /// Drops the toast that is leaving.
    fn tick(&self) {
        let changed = self
            .manager
            .with(|manager| manager.advance(now(), self.state.is_expanded()).changed);
        if changed {
            self.shown.set(self.manager.with(|manager| {
                manager
                    .visible(3)
                    .map(|(id, message, status)| (*id, message.clone(), status))
                    .collect()
            }));
        }
    }

    /// Where the toasts show: the window's bottom-end corner.
    pub fn host(&self) -> impl IntoElement {
        let manager = self.manager;
        toast_stack()
            .placement(Anchor::BottomCenter)
            .state(self.state)
            .w(px(tokens::toast_width()))
            .child(each(
                self.shown,
                |(id, _, _)| *id,
                move |item, _| {
                    toast()
                        .transition_status(move || item.get().2)
                        .accessibility_label(move || Some(item.get().1.title.clone()))
                        .on_dismiss_request(move || {
                            manager.with(|manager| {
                                manager.dismiss(&item.get().0, now());
                            });
                        })
                        .rounded(tokens::radius_card())
                        .border_1()
                        .border_color(move || theme().border)
                        .px_4()
                        .py_3()
                        .bg(move || theme().popover)
                        .shadow_lg()
                        .transition_all()
                        .duration(160.0)
                        .starting_class("opacity-0 translate-y-2")
                        .ending_class("opacity-0")
                        .child(
                            text(move || item.get().1.title.clone())
                                .text_sm()
                                .text_color(move || theme().popover_foreground),
                        )
                },
            ))
    }
}
