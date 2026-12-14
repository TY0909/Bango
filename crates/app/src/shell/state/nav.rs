//! Navigation stack, shared search field, and Hero shared-element transitions.

use std::collections::HashMap;
use std::time::Duration;

use bango_core::{Bangumi, BangumiId, SubgroupId};
use nsh_core::element::Owner;
use nsh_core::prelude::*;

use crate::shell::{
    BangumiPreview, HeroDirection, HeroFlight, HeroOrigin, HeroRect, compute_detail_poster_rect,
};
use crate::ui;

/// A secondary route pushed on top of the home listing in LIFO order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Route {
    /// The subscriptions poster wall.
    Subscriptions,
    /// Progressive search results.
    Search,
    /// Downloaded episodes for one subscription.
    SubscriptionDownloads {
        /// Subscribed bangumi id.
        bangumi: BangumiId,
        /// Subscribed subtitle group id.
        group: SubgroupId,
    },
    /// One bangumi's detail page with an optional pre-selected subtitle group.
    Detail {
        /// Bangumi id being inspected.
        bangumi: BangumiId,
        /// Optional pre-selected subtitle group.
        group: Option<SubgroupId>,
        /// Optional preview metadata carried from the originating card.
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

/// Private signals owning route navigation, the search bar query, and Hero flights.
#[derive(Clone, Copy)]
pub struct Nav {
    root_owner: Owner,
    toasts: ui::Toasts,
    root_ref: ElementRef,
    routes: Signal<Vec<Route>>,
    active_hero: Signal<Option<HeroFlight>>,
    hero_seq: Signal<u64>,
    hero_origins: Signal<HashMap<String, HeroOrigin>>,
    query: Signal<String>,
    search_ref: ElementRef,
    search: Signal<Option<SharedString>>,
}

impl Nav {
    /// Creates the navigation and Hero state under `root_owner`.
    pub(super) fn new(root_owner: Owner, toasts: ui::Toasts) -> Self {
        Self {
            root_owner,
            toasts,
            root_ref: element_ref(),
            routes: signal(Vec::new()),
            active_hero: signal(None),
            hero_seq: signal(0),
            hero_origins: signal(HashMap::new()),
            query: signal(String::new()),
            search_ref: element_ref(),
            search: signal(None),
        }
    }

    /// Reference to the root window shell for measuring Hero bounds.
    pub fn root_ref(&self) -> ElementRef {
        self.root_ref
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
    pub(super) fn push_route(&self, route: Route) {
        self.routes.update(|routes| {
            routes.retain(|existing| !existing.matches_kind(&route));
            routes.push(route);
        });
    }

    /// Removes any route matching `pred` from the stack.
    pub(super) fn remove_routes(&self, mut pred: impl FnMut(&Route) -> bool) {
        self.routes.update(|routes| {
            routes.retain(|route| !pred(route));
        });
    }

    pub(super) fn clear_hero(&self) {
        self.active_hero.set(None);
    }

    pub(super) fn top_subscription_downloads(&self) -> Option<(BangumiId, SubgroupId)> {
        self.routes.with(|routes| {
            routes.iter().rev().find_map(|route| match route {
                Route::SubscriptionDownloads { bangumi, group } => Some((*bangumi, *group)),
                _ => None,
            })
        })
    }

    pub(super) fn closing_subscription_downloads_key(&self) -> Option<String> {
        self.routes.with_untracked(|routes| {
            routes.iter().rev().find_map(|route| match route {
                Route::SubscriptionDownloads { .. } => Some(route.key()),
                _ => None,
            })
        })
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
        let nav = *self;
        self.root_owner.run(|| {
            spawn(async move {
                let origin_measure = cover_ref.measure().await;
                let root_measure = nav.root_ref.measure().await;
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
                    let next_id = nav.hero_seq.get_untracked() + 1;
                    batch(|| {
                        nav.hero_seq.set(next_id);
                        nav.hero_origins.update(|map| {
                            map.insert(
                                target_route.clone(),
                                HeroOrigin {
                                    from,
                                    cover_url: cover_url.clone(),
                                    viewport,
                                },
                            );
                        });
                        nav.active_hero.set(Some(HeroFlight {
                            id: next_id,
                            target_route,
                            direction: HeroDirection::Enter,
                            from,
                            to,
                            viewport,
                            cover_url,
                        }));
                        nav.push_route(route);
                    });
                } else {
                    nav.push_route(route);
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
            let nav = *self;
            self.root_owner.run(|| {
                set_timeout(Duration::from_millis(16), move || {
                    nav.search_ref().focus();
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
            self.toasts.show("请输入搜索关键词");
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
}
