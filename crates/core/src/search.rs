//! Search results: episode deduplication across pages and bangumi extraction.

use std::collections::HashSet;

use crate::{
    download::magnet_info_hash,
    model::{BangumiId, Episode},
};

/// A bangumi that appeared in search results.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchBangumi {
    /// The bangumi's id.
    pub id: BangumiId,
    /// Its display title.
    pub title: String,
    /// How many matched release rows belong to it.
    pub releases: usize,
}

/// The bangumi one list of releases belongs to, in the order they first appear.
pub fn bangumi_of(episodes: &[Episode]) -> Vec<SearchBangumi> {
    let mut found: Vec<SearchBangumi> = Vec::new();
    for episode in episodes {
        let (Some(id), Some(title)) = (episode.bangumi_id, episode.bangumi_title.as_deref()) else {
            continue;
        };
        let title = title.trim();
        if title.is_empty() {
            continue;
        }
        match found.iter_mut().find(|bangumi| bangumi.id == id) {
            Some(bangumi) => bangumi.releases += 1,
            None => found.push(SearchBangumi {
                id,
                title: title.to_owned(),
                releases: 1,
            }),
        }
    }
    found
}

/// Appends `incoming` episodes to `target`, skipping duplicates already present.
///
/// Episodes are matched by magnet info-hash when available, falling back to
/// `(title, published_at)` so page-boundary shifts on a live feed never create
/// duplicate rows.
pub fn merge_episodes(target: &mut Vec<Episode>, incoming: Vec<Episode>) {
    let mut seen_hashes: HashSet<String> = HashSet::with_capacity(target.len() + incoming.len());
    let mut seen_fallback: HashSet<(String, Option<String>)> = HashSet::new();

    for ep in target.iter() {
        if let Some(hash) = ep.magnet.as_deref().and_then(magnet_info_hash) {
            seen_hashes.insert(hash);
        } else {
            seen_fallback.insert((ep.title.clone(), ep.published_at.clone()));
        }
    }

    for ep in incoming {
        if let Some(hash) = ep.magnet.as_deref().and_then(magnet_info_hash) {
            if !seen_hashes.insert(hash) {
                continue;
            }
        } else if !seen_fallback.insert((ep.title.clone(), ep.published_at.clone())) {
            continue;
        }
        target.push(ep);
    }
}
