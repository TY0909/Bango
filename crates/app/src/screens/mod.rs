//! The app's screens, one file per page.

pub mod detail;
#[cfg(debug_assertions)]
pub mod gallery;
pub mod home;
pub mod search;
pub mod settings;
pub mod subscription_dialogs;
pub mod subscription_downloads;
pub mod subscriptions;

use nsh_core::prelude::*;

use crate::{
    shell::{AppState, downloads_trigger},
    ui,
};

/// Pinned header for secondary pages: back button, optional home shortcut,
/// optional center slot (e.g. search box), optional trailing slot, and the
/// downloads-center trigger.
pub struct SecondaryHeader {
    state: AppState,
    on_back: Box<dyn Fn()>,
    on_home: Option<Box<dyn Fn()>>,
    center: Option<AnyElement>,
    trailing: Option<AnyElement>,
}

/// Builds the pinned header of a secondary page.
pub fn secondary_header(state: AppState, on_back: impl Fn() + 'static) -> SecondaryHeader {
    SecondaryHeader {
        state,
        on_back: Box::new(on_back),
        on_home: None,
        center: None,
        trailing: None,
    }
}

impl SecondaryHeader {
    /// Adds a "回到主页" button next to the back button.
    pub fn on_home(mut self, on_home: impl Fn() + 'static) -> Self {
        self.on_home = Some(Box::new(on_home));
        self
    }

    /// Places `center` in the middle of the header bar.
    pub fn center(mut self, center: impl IntoElement) -> Self {
        self.center = Some(center.into_element());
        self
    }

    /// Places `trailing` to the left of the downloads-center trigger.
    pub fn trailing(mut self, trailing: impl IntoElement) -> Self {
        self.trailing = Some(trailing.into_element());
        self
    }
}

impl IntoElement for SecondaryHeader {
    fn into_element(self) -> AnyElement {
        let mut left = view()
            .flex_1()
            .flex_row()
            .items_center()
            .gap_2()
            .child(ui::icon_button(ui::IconName::ChevronLeft, "返回").on_press(self.on_back));
        if let Some(home) = self.on_home {
            left = left.child(ui::icon_button(ui::IconName::Home, "回到主页").on_press(home));
        }
        let mut row = ui::toolbar().child(left);
        if let Some(center) = self.center {
            row = row.child(center);
        }
        let mut right = view()
            .flex_1()
            .flex_row()
            .items_center()
            .justify_end()
            .gap_2();
        if let Some(trailing) = self.trailing {
            right = right.child(trailing);
        }
        row = row.child(right.child(downloads_trigger(self.state)));
        view()
            .w_full()
            .flex_col()
            .child(row)
            .child(ui::separator())
            .into_element()
    }
}
