//! The app-wide state: private signals behind named operations.
//!
//! The struct and its navigation live here; settings, subscriptions and the
//! updater each have a file of their own. Child modules may read the private
//! signals, screens may not.

use bango_core::{
    AppearanceMode, Bangumi, BangumiId, CatalogIndex, Settings, SubgroupId, Subscription,
    Subscriptions,
};
use nsh_core::element::Owner;
use nsh_core::prelude::*;
use std::collections::HashMap;
use std::time::Duration;

use super::{
    BangumiPreview, HeroDirection, HeroFlight, HeroOrigin, HeroRect, compute_detail_poster_rect,
};
use crate::ui;

mod catalog;
mod settings;
mod subscriptions;
mod updater;

pub use updater::UpdateStatus;

use catalog::load_catalog_index;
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
        preview: Option<BangumiPreview>,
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
    root_ref: ElementRef,
    routes: Signal<Vec<Route>>,
    active_hero: Signal<Option<HeroFlight>>,
    hero_seq: Signal<u64>,
    hero_origins: Signal<HashMap<String, HeroOrigin>>,
    query: Signal<String>,
    search_ref: ElementRef,
    subscriptions: Signal<Subscriptions>,
    settings: Signal<Settings>,
    catalog: Stored<CatalogIndex>,
    catalog_version: Signal<u64>,
    catalog_backfill_started: Stored<bool>,
    media_origin: Signal<&'static str>,
    search: Signal<Option<SharedString>>,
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
        Self::create()
    }
}

impl AppState {
    fn create() -> Self {
        Self {
            root_owner: Owner::current(),
            root_ref: element_ref(),
            routes: signal(Vec::new()),
            active_hero: signal(None),
            hero_seq: signal(0),
            hero_origins: signal(HashMap::new()),
            query: signal(String::new()),
            search_ref: element_ref(),
            subscriptions: signal(load_subscriptions()),
            settings: signal(load_settings()),
            catalog: stored(load_catalog_index()),
            catalog_version: signal(0),
            catalog_backfill_started: stored(false),
            media_origin: signal(bango_core::api::BASE_URL),
            search: signal(None),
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

    /// The active secondary route stack (bottom to top).
    pub fn routes(&self) -> Vec<Route> {
        self.routes.get()
    }

    /// Whether the home page is the one on top: no secondary page is open.
    pub fn is_home(&self) -> bool {
        self.routes.with(|routes| routes.is_empty())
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
            self.active_hero.set(None);
            self.hero_origins.set(HashMap::new());
            self.routes.set(Vec::new());
            self.search.set(None);
            self.query.set(String::new());
        });
    }

    /// Reference to the root window shell for measuring Hero bounds.
    pub fn root_ref(&self) -> ElementRef {
        self.root_ref
    }

    /// Active shared-element Hero transition, if one is currently playing.
    pub fn active_hero(&self) -> Option<HeroFlight> {
        self.active_hero.get()
    }

    /// Whether `route_key` currently has an entering Hero poster flying over it.
    pub fn is_hero_entering(&self, route_key: &str) -> bool {
        self.active_hero.with(|hero| {
            hero.as_ref().is_some_and(|flight| {
                flight.direction == HeroDirection::Enter && flight.target_route == route_key
            })
        })
    }

    /// Clears the active Hero flight matching `id`.
    pub fn finish_hero(&self, id: u64) {
        self.active_hero.update(|hero| {
            if hero.as_ref().is_some_and(|flight| flight.id == id) {
                *hero = None;
            }
        });
    }

    pub(super) fn launch_hero_enter(
        &self,
        route: Route,
        cover_url: Option<String>,
        cover_ref: ElementRef,
    ) {
        if reduce_motion() {
            batch(|| {
                self.active_hero.set(None);
                self.push_route(route);
            });
            return;
        }
        let state = *self;
        self.root_owner.run(|| {
            spawn(async move {
                let origin_measure = cover_ref.measure().await;
                let root_measure = state.root_ref.measure().await;
                if let (Some(origin), Some(root)) = (origin_measure, root_measure)
                    && origin.frame.size.width.0 > 0.0
                    && origin.frame.size.height.0 > 0.0
                    && root.frame.size.width.0 > 0.0
                    && root.frame.size.height.0 > 0.0
                {
                    let from = HeroRect {
                        x: origin.page.x.0,
                        y: origin.page.y.0,
                        width: origin.frame.size.width.0,
                        height: origin.frame.size.height.0,
                    };
                    let viewport = (root.frame.size.width.0, root.frame.size.height.0);
                    let to = compute_detail_poster_rect(viewport.0);
                    let target_route = route.key();
                    let next_id = state.hero_seq.get_untracked() + 1;
                    batch(|| {
                        state.hero_seq.set(next_id);
                        state.hero_origins.update(|map| {
                            map.insert(
                                target_route.clone(),
                                HeroOrigin {
                                    from,
                                    cover_url: cover_url.clone(),
                                    viewport,
                                },
                            );
                        });
                        state.active_hero.set(Some(HeroFlight {
                            id: next_id,
                            target_route,
                            direction: HeroDirection::Enter,
                            from,
                            to,
                            viewport,
                            cover_url,
                        }));
                        state.push_route(route);
                    });
                } else {
                    state.push_route(route);
                }
            });
        });
    }

    pub(super) fn trigger_hero_exit(&self, route_key: &str) {
        let origin = self.hero_origins.with(|map| map.get(route_key).cloned());
        if let Some(HeroOrigin {
            from,
            cover_url,
            viewport,
        }) = origin
            && !reduce_motion()
        {
            let to = compute_detail_poster_rect(viewport.0);
            let next_id = self.hero_seq.get_untracked() + 1;
            self.hero_seq.set(next_id);
            self.hero_origins.update(|map| {
                map.remove(route_key);
            });
            self.active_hero.set(Some(HeroFlight {
                id: next_id,
                target_route: route_key.to_owned(),
                direction: HeroDirection::Exit,
                from,
                to,
                viewport,
                cover_url,
            }));
        }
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

    /// Searches the field's query, from the first page.
    pub fn open_search(&self) {
        let query = self.query().trim().to_owned();
        if query.is_empty() {
            self.toasts().show("请输入搜索关键词");
            return;
        }
        batch(|| {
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
        });
    }

    /// The subtitle group pre-selected on the top detail route, if any.
    pub fn detail_initial_group(&self, bangumi: BangumiId) -> Option<SubgroupId> {
        self.routes.with_untracked(|routes| {
            routes.iter().rev().find_map(|route| match route {
                Route::Detail {
                    bangumi: b, group, ..
                } if *b == bangumi => *group,
                _ => None,
            })
        })
    }

    /// Pushes a bangumi's detail page.
    pub fn open_detail(&self, id: BangumiId) {
        self.active_hero.set(None);
        self.push_route(Route::Detail {
            bangumi: id,
            group: None,
            preview: None,
        });
    }

    /// Pushes a bangumi's detail page with a shared-element Hero transition
    /// expanding from `cover_ref`.
    pub fn open_detail_from(&self, bangumi: &Bangumi, cover_ref: ElementRef) {
        let route = Route::Detail {
            bangumi: bangumi.id,
            group: None,
            preview: Some(BangumiPreview {
                title: bangumi.title.clone(),
                cover_url: bangumi.cover_url.clone(),
            }),
        };
        self.launch_hero_enter(route, bangumi.cover_url.clone(), cover_ref);
    }

    /// Pushes a bangumi's detail page with `group` pre-selected.
    pub fn open_detail_group(&self, id: BangumiId, group: SubgroupId) {
        self.active_hero.set(None);
        self.push_route(Route::Detail {
            bangumi: id,
            group: Some(group),
            preview: None,
        });
    }

    /// Pops the detail page for `id` (or the top-most detail page).
    pub fn close_detail(&self, id: BangumiId) {
        let route_key = format!("detail-{}", id.get());
        batch(|| {
            self.remove_routes(
                |route| matches!(route, Route::Detail { bangumi, .. } if *bangumi == id),
            );
            self.trigger_hero_exit(&route_key);
        });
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
