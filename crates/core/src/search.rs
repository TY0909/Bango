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

#[cfg(test)]
mod tests {
    use super::*;

    fn ep(title: &str, magnet: Option<&str>, bangumi: Option<(u32, &str)>) -> Episode {
        Episode {
            title: title.to_owned(),
            magnet: magnet.map(str::to_owned),
            torrent: None,
            size: None,
            published_at: Some("2026-10-01".to_owned()),
            bangumi_id: bangumi.map(|(id, _)| BangumiId::new(id)),
            bangumi_title: bangumi.map(|(_, t)| t.to_owned()),
        }
    }

    #[test]
    fn extracts_bangumi_in_discovery_order_and_counts_releases() {
        let list = vec![
            ep("Ep 1", None, Some((10, "A"))),
            ep("Ep 2", None, Some((20, "B"))),
            ep("Ep 3", None, Some((10, "A"))),
            ep("Orphan", None, Some((30, "   "))),
        ];
        assert_eq!(
            bangumi_of(&list),
            vec![
                SearchBangumi {
                    id: BangumiId::new(10),
                    title: "A".to_owned(),
                    releases: 2,
                },
                SearchBangumi {
                    id: BangumiId::new(20),
                    title: "B".to_owned(),
                    releases: 1,
                },
            ]
        );
    }

    #[test]
    fn merges_and_deduplicates_by_magnet_hash_or_fallback() {
        let h1 = "magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567";
        let h1_upper = "magnet:?xt=urn:btih:0123456789ABCDEF0123456789ABCDEF01234567";
        let mut target = vec![ep("Ep 1", Some(h1), None), ep("No Magnet", None, None)];
        merge_episodes(
            &mut target,
            vec![
                ep("Ep 1 dup", Some(h1_upper), None),
                ep("No Magnet", None, None),
                ep("Ep 2", None, None),
            ],
        );
        assert_eq!(target.len(), 3);
        assert_eq!(target[2].title, "Ep 2");
    }
}
