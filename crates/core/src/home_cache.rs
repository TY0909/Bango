//! Persistent cache for the home page's current season listing.
//!
//! Versioned JSON codec stored under NSH's `Storage` (`home.cache`) so cold
//! launches render the current season immediately without skeleton wait and
//! only revalidate over the network after the 6-hour TTL or season rollover.

use serde::{Deserialize, Serialize};

use crate::{model::Bangumi, season::Season};

/// Schema version of the persisted `home.cache` document.
pub const VERSION: u32 = 1;

/// Freshness window for cached home listings (6 hours).
pub const HOME_CACHE_TTL_SECS: i64 = 6 * 60 * 60;

/// Cached home listing together with its fetch timestamp and season.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HomeCache {
    /// Unix timestamp (seconds) when `items` were fetched.
    pub fetched_at_unix: i64,
    /// Season that `items` belong to.
    pub season: Season,
    /// Cached current-season bangumi items.
    pub items: Vec<Bangumi>,
}

#[derive(Debug, Serialize, Deserialize)]
struct Document {
    #[serde(default)]
    version: u32,
    fetched_at_unix: i64,
    season: Season,
    #[serde(default)]
    items: Vec<Bangumi>,
}

/// Encodes `cache` as a versioned JSON document.
pub fn encode(cache: &HomeCache) -> Result<String, serde_json::Error> {
    let doc = Document {
        version: VERSION,
        fetched_at_unix: cache.fetched_at_unix,
        season: cache.season,
        items: cache.items.clone(),
    };
    serde_json::to_string(&doc)
}

/// Decodes a `home.cache` JSON document, rejecting mismatched versions so the
/// caller archives unreadable data aside instead of silently overwriting it.
pub fn decode(json: &str) -> Result<HomeCache, serde_json::Error> {
    let doc: Document = serde_json::from_str(json)?;
    if doc.version != VERSION {
        return Err(serde::de::Error::custom(format!(
            "home cache from version {} (this app reads version {VERSION})",
            doc.version
        )));
    }
    Ok(HomeCache {
        fetched_at_unix: doc.fetched_at_unix,
        season: doc.season,
        items: doc.items,
    })
}

/// Returns whether `cache` is still fresh at `now_unix` for `current_season`.
pub fn is_fresh(cache: &HomeCache, now_unix: i64, current_season: Season) -> bool {
    !cache.items.is_empty()
        && cache.season == current_season
        && now_unix >= cache.fetched_at_unix
        && (now_unix - cache.fetched_at_unix) < HOME_CACHE_TTL_SECS
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        model::{BangumiId, BangumiKind, Weekday},
        season::SeasonName,
    };

    fn sample_cache(fetched_at_unix: i64, season: Season) -> HomeCache {
        HomeCache {
            fetched_at_unix,
            season,
            items: vec![Bangumi {
                id: BangumiId::new(4111),
                title: "葬送的芙莉莲".to_owned(),
                original_title: Some("葬送のフリーレン".to_owned()),
                kind: BangumiKind::Tv,
                cover_url: Some("/images/Bangumi/202610/frieren.jpg".to_owned()),
                broadcast_day: Some(Weekday::Fri),
                start_date: None,
                updated_at: None,
                description: None,
                seasons: vec![season],
                groups: Vec::new(),
            }],
        }
    }

    #[test]
    fn encodes_decodes_and_rejects_mismatched_versions() {
        let season = Season::new(2026, SeasonName::Autumn);
        let cache = sample_cache(1_700_000_000, season);
        let encoded = encode(&cache).expect("encodes");
        assert!(encoded.contains("\"version\":1"), "encoded: {encoded}");
        assert_eq!(decode(&encoded).expect("decodes"), cache);

        let wrong_version = r#"{"version":99,"fetched_at_unix":1700000000,"season":{"year":2026,"name":"autumn"},"items":[]}"#;
        assert!(decode(wrong_version).is_err());
    }

    #[test]
    fn checks_ttl_clock_rollback_empty_items_and_season_rollover() {
        let autumn = Season::new(2026, SeasonName::Autumn);
        let winter = Season::new(2027, SeasonName::Winter);
        let base = 1_700_000_000_i64;
        let cache = sample_cache(base, autumn);

        assert!(is_fresh(&cache, base, autumn));
        assert!(is_fresh(&cache, base + HOME_CACHE_TTL_SECS - 1, autumn));
        assert!(!is_fresh(&cache, base + HOME_CACHE_TTL_SECS, autumn));
        // Clock rollback must treat cache as stale rather than overflowing or panicking.
        assert!(!is_fresh(&cache, base - 1, autumn));
        // Season change invalidates freshness immediately.
        assert!(!is_fresh(&cache, base + 60, winter));
        // Empty items are never considered fresh.
        let mut empty = cache.clone();
        empty.items.clear();
        assert!(!is_fresh(&empty, base, autumn));
    }
}
