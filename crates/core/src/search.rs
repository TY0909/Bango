//! Search and resource list deduplication across pages and providers.

use std::collections::HashSet;

use crate::{
    download::magnet_info_hash,
    model::{Bangumi, BangumiId, Episode},
};

/// Appends `incoming` bangumi entries to `target`, skipping duplicate ids while
/// preserving server relevance order.
pub fn merge_bangumi(target: &mut Vec<Bangumi>, incoming: Vec<Bangumi>) {
    let mut seen: HashSet<BangumiId> = target.iter().map(|b| b.id).collect();
    for item in incoming {
        if seen.insert(item.id) {
            target.push(item);
        }
    }
}

/// Appends `incoming` episodes to `target`, skipping duplicates already present.
///
/// Episodes are matched by magnet info-hash when available, falling back to
/// `(title, published_at)` so cross-provider mirrors or page-boundary shifts
/// never create duplicate rows.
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
    use crate::model::BangumiKind;

    fn ep(title: &str, magnet: Option<&str>) -> Episode {
        Episode {
            title: title.to_owned(),
            magnet: magnet.map(str::to_owned),
            torrent: None,
            size: None,
            published_at: Some("2026-10-01".to_owned()),
            bangumi_id: None,
            fansub_id: None,
            fansub_name: None,
        }
    }

    fn bg(id: u32, title: &str) -> Bangumi {
        Bangumi {
            id: BangumiId::new(id),
            title: title.to_owned(),
            original_title: None,
            kind: BangumiKind::Tv,
            cover_url: None,
            broadcast_day: None,
            start_date: None,
            updated_at: None,
            description: None,
            seasons: Vec::new(),
            groups: Vec::new(),
        }
    }

    #[test]
    fn merges_bangumi_without_duplicating_ids() {
        let mut target = vec![bg(10, "A"), bg(20, "B")];
        merge_bangumi(&mut target, vec![bg(20, "B dup"), bg(30, "C")]);
        assert_eq!(
            target.iter().map(|b| b.id.get()).collect::<Vec<_>>(),
            vec![10, 20, 30]
        );
    }

    #[test]
    fn merges_and_deduplicates_by_magnet_hash_or_fallback() {
        let h1 = "magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567";
        let h1_upper = "magnet:?xt=urn:btih:0123456789ABCDEF0123456789ABCDEF01234567";
        let dmhy_base32 = "magnet:?xt=urn:btih:6PEKWTKYEMWUY5M2YDCV23YSSWHJTSTI";
        let mikan_hex = "magnet:?xt=urn:btih:f3c8ab4d58232d4c759ac0c55d6f12958e99ca68";
        let mut target = vec![
            ep("Ep 1", Some(h1)),
            ep("No Magnet", None),
            ep("Ep 3", Some(dmhy_base32)),
        ];
        merge_episodes(
            &mut target,
            vec![
                ep("Ep 1 dup", Some(h1_upper)),
                ep("Ep 3 dup hex", Some(mikan_hex)),
                ep("No Magnet", None),
                ep("Ep 2", None),
            ],
        );
        assert_eq!(target.len(), 4);
        assert_eq!(target[3].title, "Ep 2");
    }
}
