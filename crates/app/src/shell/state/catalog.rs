//! Local bangumi catalog persistence (`catalog.delta`), instant local search,
//! and background cross-season backfill.

use std::collections::HashMap;

use bango_core::{Bangumi, CatalogEntry, CatalogIndex, Season};
use nsh_core::prelude::*;
use nsh_core::storage::Storage;

use super::AppState;

/// Storage key holding incremental bangumi entries beyond the bundled seed.
const CATALOG_DELTA_KEY: &str = "catalog.delta";
/// Backup key when an existing `catalog.delta` document cannot be read.
const BROKEN_CATALOG_DELTA_KEY: &str = "catalog.delta.broken";

impl AppState {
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
                            match crate::data::catalog::season_entries(season).await {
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
