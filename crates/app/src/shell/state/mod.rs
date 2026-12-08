//! The app-wide state: private signals behind named operations.
//!
//! The struct and its navigation live here; settings, subscriptions and the
//! updater each have a file of their own. Child modules may read the private
//! signals, screens may not.

use bango_core::{AppearanceMode, BangumiId, Settings, SubgroupId, Subscription, Subscriptions};
use nsh_core::element::Owner;
use nsh_core::prelude::*;
use std::time::Duration;

use crate::ui;

mod settings;
mod subscriptions;
mod updater;

pub use updater::UpdateStatus;

use settings::load_settings;
use subscriptions::load_subscriptions;

/// A secondary route pushed on top of the home listing in LIFO order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Route {
    /// The subscriptions poster wall.
    Subscriptions,
    /// Progressive search results.
    Search,
    /// Downloaded episodes for one subscription.
    SubscriptionDownloads {
        bangumi: BangumiId,
        group: SubgroupId,
    },
    /// One bangumi's detail page with an optional pre-selected subtitle group.
    Detail {
        bangumi: BangumiId,
        group: Option<SubgroupId>,
    },
    /// Development-only design system gallery.
    #[cfg(debug_assertions)]
    Gallery,
}

impl Route {
    /// Stable key identifying this route in the navigation stack.
    pub fn key(&self) -> String {
        match self {
            Self::Subscriptions => "subscriptions".to_owned(),
            Self::Search => "search".to_owned(),
            Self::SubscriptionDownloads { bangumi, group } => {
                format!("downloads-{}-{}", bangumi.get(), group.get())
            }
            Self::Detail { bangumi, .. } => format!("detail-{}", bangumi.get()),
            #[cfg(debug_assertions)]
            Self::Gallery => "gallery".to_owned(),
        }
    }

    fn matches_kind(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Subscriptions, Self::Subscriptions)
            | (Self::Search, Self::Search)
            | (Self::SubscriptionDownloads { .. }, Self::SubscriptionDownloads { .. }) => true,
            (Self::Detail { bangumi: a, .. }, Self::Detail { bangumi: b, .. }) => a == b,
            #[cfg(debug_assertions)]
            (Self::Gallery, Self::Gallery) => true,
            _ => false,
        }
    }
}

/// The app's state: private signals, read and changed through methods.
///
/// Keeping the signals private is what lets the state stay consistent: a
/// screen can only change it through a named operation, and no screen can
/// write a value another screen owns.
#[derive(Clone, Copy)]
pub struct AppState {
    root_owner: Owner,
    routes: Signal<Vec<Route>>,
    query: Signal<String>,
    search_ref: ElementRef,
    subscriptions: Signal<Subscriptions>,
    settings: Signal<Settings>,
    search: Signal<Option<SharedString>>,
    search_page: Signal<usize>,
    settings_open: Signal<bool>,
    dialog_open: Signal<bool>,
    sheet_open: Signal<bool>,
    sheet_present: Signal<bool>,
    pending_unsubscribe: Signal<Option<Subscription>>,
    pending_auto_download: Signal<Option<Subscription>>,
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
            root_owner: Owner::current(),
            routes: signal(Vec::new()),
            query: signal(String::new()),
            search_ref: element_ref(),
            subscriptions: signal(load_subscriptions()),
            settings: signal(load_settings()),
            search: signal(None),
            search_page: signal(1),
            settings_open: signal(false),
            dialog_open: signal(false),
            sheet_open: signal(false),
            sheet_present: signal(false),
            pending_unsubscribe: signal(None),
            pending_auto_download: signal(None),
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
        // Verify completed download paths off the UI thread so episode rows
        // never issue synchronous filesystem `stat` calls.
        downloads.verify_history_in_background();
        // Clean up leftovers from a previous in-place self-update (e.g. Windows).
        let _ = std::thread::Builder::new()
            .name("bango-updater-cleanup".to_owned())
            .spawn(crate::data::updater::cleanup_leftovers);
        // Root-owned effects drive check/install tasks so UI rebuilds never cancel them.
        state.start_updater_effects();
        // The engine publishes snapshots; the interface polls them only while
        // the engine is running, so idle sessions cost zero timer wakeups.
        effect(move || {
            if downloads.is_started() {
                let handle = set_interval(Duration::from_millis(500), move || {
                    downloads.refresh(toasts);
                });
                cleanup(move || handle.cancel());
            }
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

    /// The active secondary route stack (bottom to top).
    pub fn routes(&self) -> Vec<Route> {
        self.routes.get()
    }

    /// Whether the home page is the one on top: no secondary page is open.
    pub fn is_home(&self) -> bool {
        self.routes.with(|routes| routes.is_empty())
    }

    /// Pushes `route` onto the top of the navigation stack (moving an existing
    /// matching route to the top instead of duplicating it).
    fn push_route(&self, route: Route) {
        self.routes.update(|routes| {
            routes.retain(|existing| !existing.matches_kind(&route));
            routes.push(route);
        });
    }

    /// Removes any route matching `pred` from the stack.
    fn remove_routes(&self, mut pred: impl FnMut(&Route) -> bool) {
        self.routes.update(|routes| {
            routes.retain(|route| !pred(route));
        });
    }

    /// Goes back to the home page, closing every secondary page. The next
    /// search starts from an empty field.
    pub fn go_home(&self) {
        batch(|| {
            self.routes.set(Vec::new());
            self.search.set(None);
            self.query.set(String::new());
            self.search_page.set(1);
        });
    }

    /// Opens the subscriptions page.
    pub fn open_subscriptions(&self) {
        self.push_route(Route::Subscriptions);
    }

    /// Closes the subscriptions page.
    pub fn close_subscriptions(&self) {
        self.remove_routes(|route| matches!(route, Route::Subscriptions));
    }

    /// Shows the gallery, or closes it when it is open.
    #[cfg(debug_assertions)]
    pub fn toggle_gallery(&self) {
        let on_top = self
            .routes
            .with(|routes| matches!(routes.last(), Some(Route::Gallery)));
        if on_top {
            self.close_gallery();
        } else {
            self.push_route(Route::Gallery);
        }
    }

    /// Closes the gallery.
    #[cfg(debug_assertions)]
    pub fn close_gallery(&self) {
        self.remove_routes(|route| matches!(route, Route::Gallery));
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

    /// Focuses the search input, returning to the home top bar if currently on
    /// a secondary page that does not mount a search box.
    pub fn focus_search(&self) {
        let has_search_box = self.is_home()
            || self
                .routes
                .with_untracked(|routes| matches!(routes.last(), Some(Route::Search)));
        if has_search_box {
            self.search_ref.focus();
        } else {
            self.go_home();
            let state = *self;
            self.root_owner.run(|| {
                set_timeout(Duration::from_millis(16), move || {
                    state.search_ref().focus();
                });
            });
        }
    }

    /// The query the results page shows.
    pub fn search(&self) -> Option<SharedString> {
        self.search.get()
    }

    /// The results page's local page, from 1.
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
        batch(|| {
            self.search_page.set(1);
            self.search.set(Some(SharedString::from(query)));
            self.push_route(Route::Search);
        });
    }

    /// Closes the results page, leaving the top bar's field empty.
    pub fn close_search(&self) {
        batch(|| {
            self.remove_routes(|route| matches!(route, Route::Search));
            self.search.set(None);
            self.query.set(String::new());
            self.search_page.set(1);
        });
    }

    /// The subtitle group pre-selected on the top detail route, if any.
    pub fn detail_initial_group(&self, bangumi: BangumiId) -> Option<SubgroupId> {
        self.routes.with_untracked(|routes| {
            routes.iter().rev().find_map(|route| match route {
                Route::Detail { bangumi: b, group } if *b == bangumi => *group,
                _ => None,
            })
        })
    }

    /// Pushes a bangumi's detail page.
    pub fn open_detail(&self, id: BangumiId) {
        self.push_route(Route::Detail {
            bangumi: id,
            group: None,
        });
    }

    /// Pushes a bangumi's detail page with `group` pre-selected.
    pub fn open_detail_group(&self, id: BangumiId, group: SubgroupId) {
        self.push_route(Route::Detail {
            bangumi: id,
            group: Some(group),
        });
    }

    /// Pops the detail page for `id` (or the top-most detail page).
    pub fn close_detail(&self, id: BangumiId) {
        self.remove_routes(
            |route| matches!(route, Route::Detail { bangumi, .. } if *bangumi == id),
        );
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
