//! The app-wide state: private signals behind named operations.
//!
//! The struct and its navigation live here; settings, subscriptions and the
//! gallery's demo values each have a file of their own. Child modules may
//! read the private signals, screens may not.

use bango_core::{AppearanceMode, BangumiId, Settings, SubgroupId, Subscription, Subscriptions};
use nsh_core::prelude::*;
use std::time::Duration;

use crate::ui;

mod demo;
mod settings;
mod subscriptions;
mod updater;

pub use updater::UpdateStatus;

use settings::load_settings;
use subscriptions::load_subscriptions;

/// The app's state: private signals, read and changed through methods.
///
/// Keeping the signals private is what lets the state stay consistent: a
/// screen can only change it through a named operation, and no screen can
/// write a value another screen owns.
#[derive(Clone, Copy)]
pub struct AppState {
    presses: Signal<u32>,
    demo_text: Signal<String>,
    demo_switch: Signal<bool>,
    demo_checkbox: Signal<bool>,
    demo_tab: Signal<SharedString>,
    demo_menu_choice: Signal<SharedString>,
    demo_select: Signal<SharedString>,
    query: Signal<String>,
    search_ref: ElementRef,
    subscriptions: Signal<Subscriptions>,
    settings: Signal<Settings>,
    search: Signal<Option<SharedString>>,
    search_page: Signal<usize>,
    detail: Signal<Option<BangumiId>>,
    detail_group: Signal<Option<SubgroupId>>,
    subscriptions_open: Signal<bool>,
    gallery_open: Signal<bool>,
    settings_open: Signal<bool>,
    dialog_open: Signal<bool>,
    sheet_open: Signal<bool>,
    sheet_present: Signal<bool>,
    pending_unsubscribe: Signal<Option<Subscription>>,
    pending_auto_download: Signal<Option<Subscription>>,
    subscription_downloads: Signal<Option<(BangumiId, SubgroupId)>>,
    new_episodes: Signal<std::collections::HashMap<(u32, u32), usize>>,
    auto_checking: Signal<bool>,
    update_status: Signal<UpdateStatus>,
    update_check_seq: Signal<u64>,
    update_install_seq: Signal<u64>,
    pending_update: Signal<Option<crate::data::updater::AvailableUpdate>>,
    toasts: ui::Toasts,
    downloads: crate::data::torrent::Downloads,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            presses: signal(0_u32),
            demo_text: signal(String::new()),
            demo_switch: signal(false),
            demo_checkbox: signal(true),
            demo_tab: signal(SharedString::from("all")),
            demo_menu_choice: signal(SharedString::default()),
            demo_select: signal(SharedString::from("tv")),
            query: signal(String::new()),
            search_ref: element_ref(),
            subscriptions: signal(load_subscriptions()),
            settings: signal(load_settings()),
            search: signal(None),
            search_page: signal(1),
            detail: signal(None),
            detail_group: signal(None),
            subscriptions_open: signal(false),
            gallery_open: signal(false),
            settings_open: signal(false),
            dialog_open: signal(false),
            sheet_open: signal(false),
            sheet_present: signal(false),
            pending_unsubscribe: signal(None),
            pending_auto_download: signal(None),
            subscription_downloads: signal(None),
            new_episodes: signal(std::collections::HashMap::new()),
            auto_checking: signal(false),
            update_status: signal(UpdateStatus::Idle),
            update_check_seq: signal(0),
            update_install_seq: signal(0),
            pending_update: signal(None),
            toasts: ui::toasts(),
            downloads: crate::data::torrent::Downloads::default(),
        }
    }
}

impl AppState {
    /// Creates the state of one app root and starts the download poll.
    pub fn new() -> Self {
        let state = Self::default();
        // The kept appearance applies from the first frame on.
        let mode = state.appearance();
        nsh_core::prelude::set_color_scheme(match mode {
            AppearanceMode::System => nsh_core::platform::Appearance::System,
            AppearanceMode::Light => nsh_core::platform::Appearance::Light,
            AppearanceMode::Dark => nsh_core::platform::Appearance::Dark,
        });
        let downloads = state.downloads;
        let toasts = state.toasts;
        // Apply saved upload speed limit before starting or restoring the engine.
        downloads.set_upload_limit(state.upload_limit_bps());
        // Restore any previously saved torrent session immediately on startup.
        downloads.restore_if_present();
        // Clean up leftovers from a previous in-place self-update (e.g. Windows).
        let _ = std::thread::Builder::new()
            .name("bango-updater-cleanup".to_owned())
            .spawn(crate::data::updater::cleanup_leftovers);
        // Root-owned effects drive check/install tasks so UI rebuilds never cancel them.
        state.start_updater_effects();
        // The engine publishes snapshots; the interface reads them here, so
        // no engine thread ever touches a signal.
        set_interval(Duration::from_millis(500), move || {
            downloads.refresh(toasts);
        });
        // Automatic downloading checks soon after startup, then periodically.
        set_timeout(Duration::from_secs(8), move || {
            state.check_subscriptions();
        });
        set_interval(Duration::from_secs(900), move || {
            state.check_subscriptions();
        });
        state
    }

    /// Whether the home page is the one on top: no secondary page is open.
    pub fn is_home(&self) -> bool {
        !self.subscriptions_open.get()
            && self.search.get().is_none()
            && self.detail.get().is_none()
            && self.subscription_downloads.get().is_none()
            && !self.gallery_open.get()
    }

    /// Goes back to the home page, closing every secondary page. The next
    /// search starts from an empty field.
    pub fn go_home(&self) {
        self.subscriptions_open.set(false);
        self.search.set(None);
        self.detail.set(None);
        self.subscription_downloads.set(None);
        self.gallery_open.set(false);
        self.query.set(String::new());
        self.search_page.set(1);
    }

    /// Whether the subscriptions page is open.
    pub fn subscriptions_open(&self) -> bool {
        self.subscriptions_open.get()
    }

    /// Opens the subscriptions page.
    pub fn open_subscriptions(&self) {
        self.subscriptions_open.set(true);
    }

    /// Closes the subscriptions page.
    pub fn close_subscriptions(&self) {
        self.subscriptions_open.set(false);
    }

    /// Whether the design system gallery is open.
    pub fn gallery_open(&self) -> bool {
        self.gallery_open.get()
    }

    /// Shows the gallery, or closes it when it is open.
    pub fn toggle_gallery(&self) {
        let open = !self.gallery_open.get();
        self.gallery_open.set(open);
    }

    /// Closes the gallery.
    pub fn close_gallery(&self) {
        self.gallery_open.set(false);
    }

    /// What the search field holds.
    pub fn query(&self) -> String {
        self.query.get()
    }

    /// Replaces what the search field holds.
    pub fn set_query(&self, query: &str) {
        self.query.set(query.to_owned());
    }

    /// Reference to the shared search input for programmatic focus (`Cmd/Ctrl+K`).
    pub fn search_ref(&self) -> ElementRef {
        self.search_ref
    }

    /// Focuses the search input.
    pub fn focus_search(&self) {
        self.search_ref.focus();
    }

    /// The query the results page shows.
    pub fn search(&self) -> Option<SharedString> {
        self.search.get()
    }

    /// The results page's server page, from 1.
    pub fn search_page(&self) -> usize {
        self.search_page.get()
    }

    /// Shows `page` of the current query's results.
    pub fn set_search_page(&self, page: usize) {
        self.search_page.set(page);
    }

    /// Searches the field's query, from the first page.
    pub fn open_search(&self) {
        let query = self.query().trim().to_owned();
        if query.is_empty() {
            self.toasts().show("请输入搜索关键词");
            return;
        }
        self.search_page.set(1);
        self.search.set(Some(SharedString::from(query)));
    }

    /// Closes the results page, leaving the top bar's field empty.
    pub fn close_search(&self) {
        self.search.set(None);
        self.query.set(String::new());
        self.search_page.set(1);
    }

    /// The bangumi whose detail page is open, if any.
    pub fn detail(&self) -> Option<BangumiId> {
        self.detail.get()
    }

    /// The subtitle group to pre-select when opening the detail page, if any.
    pub fn detail_initial_group(&self) -> Option<SubgroupId> {
        self.detail_group.get()
    }

    /// Pushes a bangumi's detail page.
    pub fn open_detail(&self, id: BangumiId) {
        self.detail_group.set(None);
        self.detail.set(Some(id));
    }

    /// Pushes a bangumi's detail page with `group` pre-selected.
    pub fn open_detail_group(&self, id: BangumiId, group: SubgroupId) {
        self.detail_group.set(Some(group));
        self.detail.set(Some(id));
    }

    /// Pops the detail page.
    pub fn close_detail(&self) {
        self.detail.set(None);
        self.detail_group.set(None);
    }

    /// Whether the settings dialog is open.
    pub fn settings_open(&self) -> bool {
        self.settings_open.get()
    }

    /// Shows or hides the settings dialog.
    pub fn set_settings_open(&self, open: bool) {
        self.settings_open.set(open);
    }

    /// Whether the app's about dialog is open.
    pub fn dialog_open(&self) -> bool {
        self.dialog_open.get()
    }

    /// Opens or closes the about dialog.
    pub fn set_dialog_open(&self, open: bool) {
        self.dialog_open.set(open);
    }

    /// The app's toasts.
    pub fn toasts(&self) -> ui::Toasts {
        self.toasts
    }

    /// The download engine's handle.
    pub fn downloads(&self) -> crate::data::torrent::Downloads {
        self.downloads
    }

    /// Whether the downloads sheet is open.
    pub fn sheet_open(&self) -> bool {
        self.sheet_open.get()
    }

    /// Opens or closes the downloads sheet.
    ///
    /// Opening mounts it at once; closing keeps it mounted until its exit
    /// animation ends, then [`AppState::finish_sheet_close`] takes it out of
    /// the tree, so nothing of it is left behind (a hidden panel once left a
    /// frame on screen when the window went fullscreen).
    pub fn set_sheet_open(&self, open: bool) {
        if open {
            self.sheet_present.set(true);
        }
        self.sheet_open.set(open);
    }

    /// Whether the sheet is in the tree (open, or leaving).
    pub fn sheet_present(&self) -> bool {
        self.sheet_present.get()
    }

    /// Takes the sheet out of the tree once it has left; opening it again in
    /// the meantime keeps it.
    pub fn finish_sheet_close(&self) {
        if !self.sheet_open.get() {
            self.sheet_present.set(false);
        }
    }
}
