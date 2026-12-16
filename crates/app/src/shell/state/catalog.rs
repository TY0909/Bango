//! Local bangumi catalog persistence (`catalog.delta`), instant local search,
//! and background cross-season backfill.

use std::collections::HashMap;

use bango_core::{Bangumi, CatalogEntry, CatalogIndex, HomeCache, Season, home_cache};
use nsh_core::prelude::*;
use nsh_core::storage::Storage;

use super::AppState;

/// Storage key holding incremental bangumi entries beyond the bundled seed.
const CATALOG_DELTA_KEY: &str = "catalog.delta";
/// Backup key when an existing `catalog.delta` document cannot be read.
const BROKEN_CATALOG_DELTA_KEY: &str = "catalog.delta.broken";
/// Storage key holding the cached home listing.
const HOME_CACHE_KEY: &str = "home.cache";
/// Backup key when an existing `home.cache` document cannot be read.
const BROKEN_HOME_CACHE_KEY: &str = "home.cache.broken";

impl AppState {
    /// Returns the locally cached home items (if any) and whether they are still
    /// within the 6-hour freshness window for the current season.
    pub fn cached_home(&self) -> (Option<Vec<Bangumi>>, bool) {
        let now_unix = now_unix_secs();
        let current_season = Season::current();
        self.home_cache.with(|cache| match cache.as_ref() {
            Some(cached) if !cached.items.is_empty() => (
                Some(cached.items.clone()),
                home_cache::is_fresh(cached, now_unix, current_season),
            ),
            _ => (None, false),
        })
    }

    /// Updates both the local search catalog and the persisted home listing
    /// cache from a freshly fetched home season response.
    pub fn save_home_season(&self, items: &[Bangumi]) {
        self.record_home_season(items);
        if items.is_empty() {
            return;
        }
        let cache = HomeCache {
            fetched_at_unix: now_unix_secs(),
            season: infer_listing_season(items).unwrap_or_else(Season::current),
            items: items.to_vec(),
        };
        if let Ok(encoded) = home_cache::encode(&cache) {
            let _ = Storage::set_item(HOME_CACHE_KEY, encoded);
        }
        self.home_cache.replace(Some(cache));
    }
    /// Searches the merged local catalog (bundled seed + persisted delta + live
    /// current season) without making network requests.
    pub fn search_catalog(&self, query: &str) -> Vec<Bangumi> {
        let _ = self.catalog_version.get();
        self.catalog.with(|idx| idx.search(query))
    }

    /// Merges the freshly fetched home season listing into the local catalog,
    /// persists diffs to `Storage`, and schedules a one-time backfill if any
    /// intermediate seasons were skipped since the last sync.
    pub fn record_home_season(&self, items: &[Bangumi]) {
        if items.is_empty() {
            return;
        }
        let current_season = infer_listing_season(items).unwrap_or_else(Season::current);
        let changed = self
            .catalog
            .with(|idx| idx.upsert_bangumi(items, Some(current_season)));
        if changed {
            self.persist_catalog_delta();
            self.bump_catalog_version();
        }

        if !self.catalog_backfill_started.with(|started| *started) {
            let missing = self.catalog.with(|idx| idx.missing_seasons(current_season));
            if !missing.is_empty() {
                self.catalog_backfill_started.replace(true);
                let state = *self;
                self.root_owner.run(|| {
                    spawn(async move {
                        for season in missing {
                            match state.catalog().season_entries(season).await {
                                Ok(entries) => state.merge_backfilled_season(season, &entries),
                                Err(_) => break,
                            }
                        }
                    });
                });
            }
        }
    }

    fn merge_backfilled_season(&self, season: Season, entries: &[CatalogEntry]) {
        let changed = self
            .catalog
            .with(|idx| idx.upsert_entries(entries, Some(season)));
        if changed {
            self.persist_catalog_delta();
            self.bump_catalog_version();
        }
    }

    fn bump_catalog_version(&self) {
        let next = self.catalog_version.get_untracked().wrapping_add(1);
        self.catalog_version.set(next);
    }

    fn persist_catalog_delta(&self) {
        if let Ok(encoded) = self.catalog.with(|idx| idx.encode_delta()) {
            // Silently skip persistence if storage quota is full so user
            // settings, subscriptions, and download history are never affected.
            let _ = Storage::set_item(CATALOG_DELTA_KEY, encoded);
        }
    }
}

/// Loads the persisted home listing cache, archiving unreadable documents aside
/// rather than overwriting them.
pub(super) fn load_home_cache() -> Option<HomeCache> {
    let raw = Storage::get_item(HOME_CACHE_KEY)?;
    match home_cache::decode(&raw) {
        Ok(cache) => Some(cache),
        Err(_) => {
            let _ = Storage::set_item(BROKEN_HOME_CACHE_KEY, raw);
            None
        }
    }
}

/// Loads the local catalog index from the bundled seed and persisted delta,
/// archiving unreadable delta documents aside rather than overwriting them.
pub(super) fn load_catalog_index() -> CatalogIndex {
    let raw = Storage::get_item(CATALOG_DELTA_KEY);
    let (index, broken) = CatalogIndex::load(raw.as_deref());
    if broken && let Some(raw) = raw {
        let _ = Storage::set_item(BROKEN_CATALOG_DELTA_KEY, raw);
    }
    index
}

fn now_unix_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs() as i64)
}

fn infer_listing_season(items: &[Bangumi]) -> Option<Season> {
    let mut counts: HashMap<Season, usize> = HashMap::new();
    for item in items {
        for &season in &item.seasons {
            *counts.entry(season).or_insert(0) += 1;
        }
    }
    counts
        .into_iter()
        .max_by(|(sa, ca), (sb, cb)| ca.cmp(cb).then_with(|| sa.cmp(sb)))
        .map(|(season, _)| season)
}
