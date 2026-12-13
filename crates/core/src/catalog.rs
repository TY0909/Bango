//! Local bangumi catalog index: embedded historical seed merged with
//! persisted seasonal deltas in NSH `Storage`, supporting instant offline
//! search across titles and original titles.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::{
    api::{absolute_url, relative_cover_path},
    model::{Bangumi, BangumiId, BangumiKind, Weekday},
    season::{Season, SeasonName},
};

/// Schema version of the persisted `catalog.delta` document.
pub const VERSION: u32 = 1;

/// Maximum number of missed seasons backfilled in one pass.
const MAX_BACKFILL_SEASONS: usize = 8;

/// Historical Mikan catalog snapshot bundled at compile time.
const SEED_CATALOG_JSON: &str = include_str!("../data/mikan_catalog.json");

/// Compact persisted representation of one bangumi in the local catalog index.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CatalogEntry {
    /// Numeric Mikan bangumi id.
    pub id: u32,
    /// Display title (Chinese when available, else original).
    pub title: String,
    /// Original Japanese/foreign title when distinct from `title`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub original_title: Option<String>,
    /// Relative Mikan cover image path (e.g. `/images/Bangumi/202610/a.jpg`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover: Option<String>,
    /// Work type (`tv`, `movie`, `ova`, `web`).
    #[serde(default)]
    pub kind: BangumiKind,
    /// 1-based broadcast weekday (`1` = Monday .. `7` = Sunday), when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weekday: Option<u8>,
    /// Seasons this entry belongs to as `(year, 1..=4)`, sorted newest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub seasons: Vec<(i32, u8)>,
    /// Reserved Bangumi.tv subject id for future cross-source linking (unused).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bgm_id: Option<u32>,
}

impl CatalogEntry {
    /// Converts a domain [`Bangumi`] into a compact [`CatalogEntry`].
    pub fn from_bangumi(bangumi: &Bangumi) -> Self {
        let mut seasons: Vec<(i32, u8)> = bangumi
            .seasons
            .iter()
            .map(|s| (s.year(), s.number()))
            .collect();
        sort_and_dedup_seasons(&mut seasons);

        let title = bangumi.title.trim().to_owned();
        let original_title = bangumi
            .original_title
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty() && *s != title)
            .map(str::to_owned);

        Self {
            id: bangumi.id.get(),
            title,
            original_title,
            cover: bangumi.cover_url.as_deref().and_then(relative_cover_path),
            kind: bangumi.kind,
            weekday: bangumi.broadcast_day.map(Weekday::number),
            seasons,
            bgm_id: None,
        }
    }

    /// Expands this compact entry back into a domain [`Bangumi`] for search cards
    /// and navigation previews.
    pub fn to_bangumi(&self) -> Bangumi {
        let seasons = self
            .seasons
            .iter()
            .filter_map(|&(year, num)| Season::from_year_number(year, num))
            .collect();
        Bangumi {
            id: BangumiId::new(self.id),
            title: self.title.clone(),
            original_title: self.original_title.clone(),
            kind: self.kind,
            cover_url: self.cover.as_deref().map(absolute_url),
            broadcast_day: self.weekday.and_then(Weekday::from_number),
            start_date: None,
            updated_at: None,
            description: None,
            seasons,
            groups: Vec::new(),
        }
    }

    fn newest_season(&self) -> (i32, u8) {
        self.seasons.iter().copied().max().unwrap_or((0, 0))
    }

    fn merge_with(&mut self, incoming: &Self) {
        if !incoming.title.trim().is_empty() {
            self.title = incoming.title.trim().to_owned();
        }
        if let Some(orig) = incoming
            .original_title
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty() && *s != self.title)
        {
            self.original_title = Some(orig.to_owned());
        } else if self.original_title.as_deref() == Some(self.title.as_str()) {
            self.original_title = None;
        }
        if let Some(cover) = incoming.cover.as_deref().filter(|s| !s.trim().is_empty()) {
            self.cover = Some(cover.to_owned());
        }
        self.kind = incoming.kind;
        if let Some(day) = incoming.weekday {
            self.weekday = Some(day);
        } else if matches!(incoming.kind, BangumiKind::Movie | BangumiKind::Ova) {
            self.weekday = None;
        }
        if let Some(bgm_id) = incoming.bgm_id {
            self.bgm_id = Some(bgm_id);
        }
        self.seasons.extend_from_slice(&incoming.seasons);
        sort_and_dedup_seasons(&mut self.seasons);
    }
}

fn sort_and_dedup_seasons(seasons: &mut Vec<(i32, u8)>) {
    seasons.retain(|&(_, num)| (1..=4).contains(&num));
    seasons.sort_unstable_by(|a, b| b.cmp(a));
    seasons.dedup();
}

#[derive(Debug, Deserialize)]
struct SeedDocument {
    #[serde(default)]
    version: u32,
    latest_season: (i32, u8),
    #[serde(default)]
    entries: Vec<CatalogEntry>,
}

#[derive(Debug, Serialize, Deserialize)]
struct DeltaDocument {
    #[serde(default)]
    version: u32,
    synced_season: (i32, u8),
    #[serde(default)]
    entries: Vec<CatalogEntry>,
}

/// Merged in-memory view of the bundled historical seed and persisted deltas.
#[derive(Debug, Clone)]
pub struct CatalogIndex {
    seed: HashMap<BangumiId, CatalogEntry>,
    seed_latest_season: Season,
    delta: HashMap<BangumiId, CatalogEntry>,
    synced_season: Season,
}

impl CatalogIndex {
    /// Builds the catalog index from the bundled historical seed and an optional
    /// persisted `catalog.delta` JSON document.
    ///
    /// Returns `(index, delta_was_broken)`. When `delta_was_broken` is true, the
    /// caller should archive the unreadable JSON aside and continue with the
    /// bundled seed alone.
    pub fn load(delta_json: Option<&str>) -> (Self, bool) {
        Self::from_seed_and_delta(SEED_CATALOG_JSON, delta_json)
    }

    /// Builds a catalog index from explicit seed and delta JSON documents.
    pub fn from_seed_and_delta(seed_json: &str, delta_json: Option<&str>) -> (Self, bool) {
        let default_season = Season::new(2012, SeasonName::Spring);
        let (seed, seed_latest_season) = match serde_json::from_str::<SeedDocument>(seed_json) {
            Ok(doc) if doc.version <= VERSION => {
                let latest = Season::from_year_number(doc.latest_season.0, doc.latest_season.1)
                    .unwrap_or(default_season);
                let mut map = HashMap::with_capacity(doc.entries.len());
                for mut entry in doc.entries {
                    sort_and_dedup_seasons(&mut entry.seasons);
                    map.insert(BangumiId::new(entry.id), entry);
                }
                (map, latest)
            }
            _ => (HashMap::new(), default_season),
        };

        let Some(raw_delta) = delta_json.filter(|s| !s.trim().is_empty()) else {
            return (
                Self {
                    seed,
                    seed_latest_season,
                    delta: HashMap::new(),
                    synced_season: seed_latest_season,
                },
                false,
            );
        };

        match serde_json::from_str::<DeltaDocument>(raw_delta) {
            Ok(doc) if doc.version == VERSION => {
                let delta_season =
                    Season::from_year_number(doc.synced_season.0, doc.synced_season.1)
                        .unwrap_or(seed_latest_season);
                let synced_season = seed_latest_season.max(delta_season);
                let mut delta = HashMap::with_capacity(doc.entries.len());
                for mut entry in doc.entries {
                    sort_and_dedup_seasons(&mut entry.seasons);
                    let id = BangumiId::new(entry.id);
                    if seed.get(&id) != Some(&entry) {
                        delta.insert(id, entry);
                    }
                }
                (
                    Self {
                        seed,
                        seed_latest_season,
                        delta,
                        synced_season,
                    },
                    false,
                )
            }
            _ => (
                Self {
                    seed,
                    seed_latest_season,
                    delta: HashMap::new(),
                    synced_season: seed_latest_season,
                },
                true,
            ),
        }
    }

    /// Total number of unique bangumi entries across seed and delta.
    pub fn len(&self) -> usize {
        self.seed.len()
            + self
                .delta
                .keys()
                .filter(|id| !self.seed.contains_key(id))
                .count()
    }

    /// Whether the index has no entries at all.
    pub fn is_empty(&self) -> bool {
        self.seed.is_empty() && self.delta.is_empty()
    }

    /// Number of entries currently stored in the diff-compacted delta layer.
    pub fn delta_len(&self) -> usize {
        self.delta.len()
    }

    /// Latest season reflected in the index.
    pub fn synced_season(&self) -> Season {
        self.synced_season
    }

    /// Latest season covered by the bundled seed snapshot.
    pub fn seed_latest_season(&self) -> Season {
        self.seed_latest_season
    }

    /// Upserts `incoming` compact entries and optionally advances `synced_season`.
    ///
    /// Returns `true` when any delta entry or `synced_season` changed.
    pub fn upsert_entries(&mut self, incoming: &[CatalogEntry], season: Option<Season>) -> bool {
        let mut changed = false;
        for item in incoming {
            if item.id == 0 || item.title.trim().is_empty() {
                continue;
            }
            let id = BangumiId::new(item.id);
            let mut normalized = item.clone();
            sort_and_dedup_seasons(&mut normalized.seasons);

            let current = self.delta.get(&id).or_else(|| self.seed.get(&id)).cloned();
            let merged = match current {
                Some(mut existing) => {
                    existing.merge_with(&normalized);
                    existing
                }
                None => normalized,
            };

            if self.seed.get(&id) == Some(&merged) {
                if self.delta.remove(&id).is_some() {
                    changed = true;
                }
            } else if self.delta.get(&id) != Some(&merged) {
                self.delta.insert(id, merged);
                changed = true;
            }
        }

        if let Some(season) = season
            && season > self.synced_season
        {
            self.synced_season = season;
            changed = true;
        }
        changed
    }

    /// Upserts domain [`Bangumi`] items (e.g. from the live home listing) and
    /// optionally advances `synced_season`.
    pub fn upsert_bangumi(&mut self, items: &[Bangumi], season: Option<Season>) -> bool {
        let entries: Vec<CatalogEntry> = items.iter().map(CatalogEntry::from_bangumi).collect();
        self.upsert_entries(&entries, season)
    }

    /// Intermediate seasons strictly between `self.synced_season` and `current`
    /// that should be backfilled once when the user opens the app after one or
    /// more missed seasons.
    pub fn missing_seasons(&self, current: Season) -> Vec<Season> {
        let mut missing = Vec::new();
        let mut cursor = self.synced_season.next();
        while cursor < current && missing.len() < MAX_BACKFILL_SEASONS {
            missing.push(cursor);
            cursor = cursor.next();
        }
        missing
    }

    /// Encodes the diff-compacted delta layer for persistence in NSH `Storage`.
    pub fn encode_delta(&self) -> Result<String, serde_json::Error> {
        let mut entries: Vec<CatalogEntry> = self.delta.values().cloned().collect();
        entries.sort_unstable_by_key(|entry| entry.id);
        let doc = DeltaDocument {
            version: VERSION,
            synced_season: (self.synced_season.year(), self.synced_season.number()),
            entries,
        };
        serde_json::to_string(&doc)
    }

    /// Searches all merged entries locally by title and original title.
    pub fn search(&self, query: &str) -> Vec<Bangumi> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return Vec::new();
        }
        let needle = trimmed.to_lowercase();
        let tokens: Vec<&str> = needle.split_whitespace().collect();
        if tokens.is_empty() {
            return Vec::new();
        }

        let mut scored: Vec<(u8, (i32, u8), u32, &CatalogEntry)> = Vec::new();
        for entry in self.merged_entries() {
            let title_lower = entry.title.to_lowercase();
            let orig_lower = entry.original_title.as_deref().map(str::to_lowercase);

            let matches_all = tokens.iter().all(|token| {
                title_lower.contains(token)
                    || orig_lower.as_deref().is_some_and(|o| o.contains(token))
            });
            if !matches_all {
                continue;
            }

            let rank =
                if title_lower == needle || orig_lower.as_deref().is_some_and(|o| o == needle) {
                    0
                } else if title_lower.starts_with(&needle) {
                    1
                } else if orig_lower
                    .as_deref()
                    .is_some_and(|o| o.starts_with(&needle))
                {
                    2
                } else if title_lower.contains(&needle) {
                    3
                } else if orig_lower.as_deref().is_some_and(|o| o.contains(&needle)) {
                    4
                } else {
                    5
                };
            scored.push((rank, entry.newest_season(), entry.id, entry));
        }

        scored.sort_unstable_by(|a, b| {
            a.0.cmp(&b.0)
                .then_with(|| b.1.cmp(&a.1))
                .then_with(|| b.2.cmp(&a.2))
        });
        scored
            .into_iter()
            .map(|(_, _, _, entry)| entry.to_bangumi())
            .collect()
    }

    fn merged_entries(&self) -> impl Iterator<Item = &CatalogEntry> {
        self.delta.values().chain(
            self.seed
                .iter()
                .filter(|(id, _)| !self.delta.contains_key(id))
                .map(|(_, entry)| entry),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_seed() -> &'static str {
        r#"{
          "version": 1,
          "latest_season": [2026, 4],
          "entries": [
            {
              "id": 688,
              "title": "JOJO的奇妙冒险 不灭钻石",
              "cover": "/images/Bangumi/201604/6ba17d4c.jpg",
              "kind": "tv",
              "weekday": 6,
              "seasons": [[2016, 2]]
            },
            {
              "id": 3887,
              "title": "飙马野郎 JOJO的奇妙冒险 第一赛段",
              "original_title": "スティール・ボール・ラン",
              "cover": "/images/Bangumi/202604/sbr.jpg",
              "kind": "tv",
              "weekday": 4,
              "seasons": [[2026, 4]]
            }
          ]
        }"#
    }

    #[test]
    fn bundled_seed_loads_and_finds_historical_series() {
        let (index, broken) = CatalogIndex::load(None);
        assert!(!broken);
        assert!(
            index.len() > 2500,
            "expected bundled historical seed, got {} entries",
            index.len()
        );
        let fanren = index.search("凡人修仙传");
        assert!(
            fanren
                .iter()
                .any(|b| b.id == BangumiId::new(2610) && b.kind == BangumiKind::Web),
            "expected recovered WEB entry 2610 in seed: {fanren:?}"
        );
        assert!(
            fanren.iter().any(|b| b.id == BangumiId::new(2277)),
            "expected recovered entry 2277 in seed: {fanren:?}"
        );

        let frieren_orig = index.search("葬送のフリーレン");
        assert!(
            frieren_orig.iter().any(|b| b.id == BangumiId::new(3821)),
            "expected historical Japanese original_title match: {frieren_orig:?}"
        );

        let jojo = index.search("JOJO");
        assert!(
            jojo.len() >= 5,
            "expected JOJO series in seed: {}",
            jojo.len()
        );
        assert!(jojo.iter().any(|b| b.id == BangumiId::new(688)));
        assert!(jojo.iter().any(|b| b.id == BangumiId::new(3887)));
        for item in &jojo {
            if let Some(cover) = item.cover_url.as_deref() {
                assert!(cover.starts_with("https://mikanime.tv/"), "cover={cover}");
            }
        }
    }

    #[test]
    fn delta_persists_compacts_and_detects_broken_documents() {
        let (mut index, broken) = CatalogIndex::from_seed_and_delta(sample_seed(), None);
        assert!(!broken);
        assert_eq!(index.len(), 2);
        assert_eq!(index.delta_len(), 0);

        // Upserting an entry identical to seed keeps delta empty.
        let identical = CatalogEntry {
            id: 688,
            title: "JOJO的奇妙冒险 不灭钻石".to_owned(),
            original_title: None,
            cover: Some("/images/Bangumi/201604/6ba17d4c.jpg".to_owned()),
            kind: BangumiKind::Tv,
            weekday: Some(6),
            seasons: vec![(2016, 2)],
            bgm_id: None,
        };
        assert!(!index.upsert_entries(&[identical], None));
        assert_eq!(index.delta_len(), 0);

        // Upserting a brand-new season bangumi advances synced_season and writes delta.
        let next_season = Season::new(2027, SeasonName::Winter);
        let new_bangumi = Bangumi {
            id: BangumiId::new(9999),
            title: "新作测试番剧".to_owned(),
            original_title: Some("New Test Anime".to_owned()),
            kind: BangumiKind::Tv,
            cover_url: Some("http://mikanani.me/images/Bangumi/202701/test.jpg".to_owned()),
            broadcast_day: Some(Weekday::Fri),
            start_date: None,
            updated_at: None,
            description: None,
            seasons: vec![next_season],
            groups: Vec::new(),
        };
        assert!(index.upsert_bangumi(&[new_bangumi], Some(next_season)));
        assert_eq!(index.len(), 3);
        assert_eq!(index.delta_len(), 1);
        assert_eq!(index.synced_season(), next_season);

        let encoded = index.encode_delta().expect("encodes delta");
        assert!(!encoded.contains("bgm_id"));

        let (reloaded, broken) = CatalogIndex::from_seed_and_delta(sample_seed(), Some(&encoded));
        assert!(!broken);
        assert_eq!(reloaded.len(), 3);
        assert_eq!(reloaded.synced_season(), next_season);
        let found = reloaded.search("test anime");
        assert_eq!(found.len(), 1);
        assert_eq!(
            found[0].cover_url.as_deref(),
            Some("https://mikanime.tv/images/Bangumi/202701/test.jpg")
        );

        let (fallback, broken) = CatalogIndex::from_seed_and_delta(sample_seed(), Some("{broken"));
        assert!(broken);
        assert_eq!(fallback.len(), 2);
        assert_eq!(fallback.delta_len(), 0);
    }

    #[test]
    fn computes_missing_seasons_and_preserves_reserved_bgm_id_in_serde() {
        let (index, _) = CatalogIndex::from_seed_and_delta(sample_seed(), None);
        assert!(
            index
                .missing_seasons(Season::new(2026, SeasonName::Autumn))
                .is_empty()
        );
        assert!(
            index
                .missing_seasons(Season::new(2027, SeasonName::Winter))
                .is_empty()
        );
        assert_eq!(
            index.missing_seasons(Season::new(2027, SeasonName::Autumn)),
            vec![
                Season::new(2027, SeasonName::Winter),
                Season::new(2027, SeasonName::Spring),
                Season::new(2027, SeasonName::Summer),
            ]
        );
        assert_eq!(
            index
                .missing_seasons(Season::new(2030, SeasonName::Autumn))
                .len(),
            MAX_BACKFILL_SEASONS
        );

        let raw = r#"{"id":1,"title":"Test","kind":"tv","seasons":[[2026,4]],"bgm_id":551918}"#;
        let entry: CatalogEntry = serde_json::from_str(raw).expect("parses reserved bgm_id");
        assert_eq!(entry.bgm_id, Some(551918));
        assert!(
            serde_json::to_string(&entry)
                .unwrap()
                .contains("\"bgm_id\":551918")
        );
    }

    #[test]
    fn searches_across_tokens_and_ranks_exact_and_prefix_matches_first() {
        let (index, _) = CatalogIndex::from_seed_and_delta(sample_seed(), None);
        let multi = index.search("jojo 不灭");
        assert_eq!(multi.len(), 1);
        assert_eq!(multi[0].id, BangumiId::new(688));

        let orig = index.search("スティール");
        assert_eq!(orig.len(), 1);
        assert_eq!(orig[0].id, BangumiId::new(3887));

        let all_jojo = index.search("JOJO");
        assert_eq!(all_jojo[0].id, BangumiId::new(688));
        assert_eq!(all_jojo[1].id, BangumiId::new(3887));
    }
}
