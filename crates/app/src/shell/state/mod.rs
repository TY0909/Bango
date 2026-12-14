//! The app-wide state: aggregates focused state slices (`Nav`, `Chrome`)
//! alongside domain data (subscriptions, settings, catalog, updater, downloads).

use bango_core::{AppearanceMode, CatalogIndex, Settings, Subscription, Subscriptions};
use nsh_core::element::Owner;
use nsh_core::prelude::*;
use std::time::Duration;

use crate::ui;

mod catalog;
mod chrome;
mod nav;
mod settings;
mod subscriptions;
mod updater;

pub use chrome::Chrome;
pub use nav::{Nav, Route};
pub use updater::UpdateStatus;

use catalog::load_catalog_index;
use settings::load_settings;
use subscriptions::load_subscriptions;

/// The app's state: private signals, read and changed through methods and
/// focused state handles (`nav()`, `chrome()`).
#[derive(Clone, Copy)]
pub struct AppState {
    root_owner: Owner,
    nav: Nav,
    chrome: Chrome,
    subscriptions: Signal<Subscriptions>,
    settings: Signal<Settings>,
    catalog: Stored<CatalogIndex>,
    catalog_version: Signal<u64>,
    catalog_backfill_started: Stored<bool>,
    media_origin: Signal<&'static str>,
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
        Self::create()
    }
}

impl AppState {
    fn create() -> Self {
        let root_owner = Owner::current();
        let toasts = ui::toasts();
        Self {
            root_owner,
            nav: Nav::new(root_owner, toasts),
            chrome: Chrome::new(),
            subscriptions: signal(load_subscriptions()),
            settings: signal(load_settings()),
            catalog: stored(load_catalog_index()),
            catalog_version: signal(0),
            catalog_backfill_started: stored(false),
            media_origin: signal(bango_core::api::BASE_URL),
            pending_unsubscribe: signal(None),
            pending_auto_download: signal(None),
            new_episodes: signal(std::collections::HashMap::new()),
            auto_checking: signal(false),
            update_status: signal(UpdateStatus::Idle),
            update_check_seq: signal(0),
            update_install_seq: signal(0),
            pending_update: signal(None),
            toasts,
            downloads: crate::data::torrent::Downloads::default(),
        }
    }

    /// Creates the state of one app root and starts the download poll.
    pub fn new() -> Self {
        let state = Self::create();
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

    /// Navigation stack, shared search bar, and Hero transition handle.
    pub fn nav(&self) -> Nav {
        self.nav
    }

    /// Window-level dialogs and downloads drawer handle.
    pub fn chrome(&self) -> Chrome {
        self.chrome
    }

    /// Active Mikan origin used for poster cover and thumbnail URLs.
    pub fn media_origin(&self) -> &'static str {
        self.media_origin.get()
    }

    /// Updates [`Self::media_origin`] when an API response resolved on another
    /// Mikan origin (e.g. Cloudflare redirect to `https://mikanani.me` overseas).
    pub fn observe_media_origin(&self, origin: Option<&'static str>) {
        if let Some(origin) = origin
            && self.media_origin.get_untracked() != origin
        {
            self.media_origin.set(origin);
        }
    }

    /// Resolves `raw` into a Mikan thumbnail URL using the active media origin.
    pub fn thumbnail_url(&self, raw: &str) -> String {
        bango_core::api::thumbnail_url_for_origin(raw, self.media_origin())
    }

    /// The app's toasts.
    pub fn toasts(&self) -> ui::Toasts {
        self.toasts
    }

    /// The download engine's handle.
    pub fn downloads(&self) -> crate::data::torrent::Downloads {
        self.downloads
    }
}
