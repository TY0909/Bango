//! AnimeGarden (`/resources`) URL builders, wire DTOs, episode mappers, and
//! subtitle-group aggregators.

use std::{
    cmp::Ordering,
    collections::{HashMap, HashSet},
};

use serde::Deserialize;

use crate::model::{
    BangumiId, Episode, SubgroupId, SubtitleGroup, UNGROUPED_SUBGROUP_ID, UNGROUPED_SUBGROUP_NAME,
};

use super::{ApiError, GARDEN_BASE_URL, encode_query};

/// Default page size requested from AnimeGarden `/resources`.
pub const GARDEN_PAGE_SIZE: usize = 100;

/// Builds the AnimeGarden query URL by Bangumi.tv `subjectId`.
pub fn subject_resources_url(
    id: BangumiId,
    fansub: Option<&str>,
    page: usize,
    page_size: usize,
) -> String {
    let mut url = format!(
        "{GARDEN_BASE_URL}/resources?subject={}&page={page}&pageSize={page_size}",
        id.get()
    );
    if let Some(name) = fansub.map(str::trim).filter(|s| !s.is_empty()) {
        url.push_str("&fansub=");
        url.push_str(&encode_query(name));
    }
    url
}

/// Builds the AnimeGarden fallback query URL matching anime resources by one or
/// more title variants (`include`) and optional fansub filter.
pub fn title_resources_url(
    titles: &[&str],
    fansub: Option<&str>,
    page: usize,
    page_size: usize,
) -> String {
    let mut url = format!(
        "{GARDEN_BASE_URL}/resources?type={}&page={page}&pageSize={page_size}",
        encode_query("动画")
    );
    let mut seen = HashSet::new();
    for title in titles {
        let trimmed = title.trim();
        if trimmed.is_empty() {
            continue;
        }
        if seen.insert(trimmed.to_lowercase()) {
            url.push_str("&include=");
            url.push_str(&encode_query(trimmed));
        }
    }
    if let Some(name) = fansub.map(str::trim).filter(|s| !s.is_empty()) {
        url.push_str("&fansub=");
        url.push_str(&encode_query(name));
    }
    url
}

/// Formats a byte count (`876_189_696`) into a concise human-readable label.
pub fn format_byte_size(bytes: u64) -> Option<String> {
    if bytes == 0 {
        return None;
    }
    const KIB: f64 = 1024.0;
    const MIB: f64 = 1024.0 * 1024.0;
    const GIB: f64 = 1024.0 * 1024.0 * 1024.0;
    let b = bytes as f64;
    if b >= GIB {
        Some(format!("{:.2} GB", b / GIB))
    } else if b >= MIB {
        Some(format!("{:.1} MB", b / MIB))
    } else if b >= KIB {
        Some(format!("{:.0} KB", b / KIB))
    } else {
        Some(format!("{bytes} B"))
    }
}

#[derive(Debug, Default, Deserialize)]
struct FansubDto {
    #[serde(default)]
    id: u32,
    #[serde(default)]
    name: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ResourceDto {
    #[serde(default)]
    title: String,
    #[serde(default)]
    magnet: Option<String>,
    #[serde(default)]
    size: Option<u64>,
    #[serde(default)]
    created_at: Option<String>,
    #[serde(default)]
    subject_id: Option<u32>,
    #[serde(default)]
    fansub: Option<FansubDto>,
}

#[derive(Debug, Default, Deserialize)]
struct PaginationDto {
    #[serde(default)]
    complete: bool,
}

#[derive(Debug, Deserialize)]
struct ResourcesResponseDto {
    #[serde(default)]
    resources: Vec<ResourceDto>,
    #[serde(default)]
    pagination: PaginationDto,
}

/// One page of AnimeGarden resources along with pagination completion status.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourcePage {
    /// Episodes returned on this page.
    pub items: Vec<Episode>,
    /// True when AnimeGarden reports no further pages exist.
    pub complete: bool,
}

fn decode(error: serde_json::Error) -> ApiError {
    ApiError::Decode(error.to_string())
}

/// Parses an AnimeGarden `/resources` JSON response into a [`ResourcePage`].
pub fn parse_resources_page(json: &str) -> Result<ResourcePage, ApiError> {
    let dto: ResourcesResponseDto = serde_json::from_str(json).map_err(decode)?;
    let items: Vec<Episode> = dto
        .resources
        .into_iter()
        .map(|item| {
            let magnet = item
                .magnet
                .map(|m| m.trim().to_owned())
                .filter(|m| !m.is_empty())
                .map(|m| crate::download::normalize_magnet_btih(&m));
            let (fansub_id, fansub_name) = match item.fansub {
                Some(f) if f.id > 0 && !f.name.trim().is_empty() => {
                    (Some(SubgroupId::new(f.id)), Some(f.name.trim().to_owned()))
                }
                _ => (None, None),
            };
            Episode {
                title: item.title,
                magnet,
                torrent: None,
                size: item.size.and_then(format_byte_size),
                published_at: item.created_at,
                bangumi_id: item.subject_id.filter(|&id| id > 0).map(BangumiId::new),
                fansub_id,
                fansub_name,
            }
        })
        .collect();
    let complete = dto.pagination.complete || items.is_empty();
    Ok(ResourcePage { items, complete })
}

/// Aggregates resources into distinct [`SubtitleGroup`] entries, putting named
/// fansubs first (sorted by episode count descending) and ungrouped publishers
/// last.
pub fn group_episodes_by_fansub(episodes: &[Episode]) -> Vec<SubtitleGroup> {
    struct Acc {
        name: String,
        count: u32,
        latest: Option<String>,
    }

    let mut groups: HashMap<SubgroupId, Acc> = HashMap::new();
    for ep in episodes {
        let (id, default_name) = match (ep.fansub_id, ep.fansub_name.as_deref()) {
            (Some(id), Some(name)) if id != UNGROUPED_SUBGROUP_ID && !name.is_empty() => (id, name),
            _ => (UNGROUPED_SUBGROUP_ID, UNGROUPED_SUBGROUP_NAME),
        };
        let entry = groups.entry(id).or_insert_with(|| Acc {
            name: default_name.to_owned(),
            count: 0,
            latest: None,
        });
        entry.count = entry.count.saturating_add(1);
        if let Some(pub_at) = &ep.published_at
            && entry
                .latest
                .as_deref()
                .is_none_or(|prev| pub_at.as_str() > prev)
        {
            entry.latest = Some(pub_at.clone());
        }
    }

    let mut out: Vec<SubtitleGroup> = groups
        .into_iter()
        .map(|(id, acc)| SubtitleGroup {
            id,
            name: acc.name,
            episode_count: acc.count,
            latest_published_at: acc.latest,
        })
        .collect();

    out.sort_by(|a, b| {
        let a_ungrouped = a.id == UNGROUPED_SUBGROUP_ID;
        let b_ungrouped = b.id == UNGROUPED_SUBGROUP_ID;
        a_ungrouped
            .cmp(&b_ungrouped)
            .then_with(|| match b.episode_count.cmp(&a.episode_count) {
                Ordering::Equal => a.name.cmp(&b.name),
                ord => ord,
            })
    });
    out
}

/// Returns the episodes belonging to `group` (including ungrouped resources when
/// `group == UNGROUPED_SUBGROUP_ID`).
pub fn episodes_for_group(episodes: &[Episode], group: SubgroupId) -> Vec<Episode> {
    episodes
        .iter()
        .filter(|ep| ep.fansub_id.unwrap_or(UNGROUPED_SUBGROUP_ID) == group)
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_subject_and_title_resource_urls() {
        assert_eq!(
            subject_resources_url(BangumiId::new(400602), None, 1, 100),
            format!("{GARDEN_BASE_URL}/resources?subject=400602&page=1&pageSize=100")
        );
        let url = subject_resources_url(BangumiId::new(400602), Some("樱都"), 2, 50);
        assert!(url.contains("subject=400602&page=2&pageSize=50&fansub="));

        let fallback = title_resources_url(
            &["葬送的芙莉莲", "葬送的芙莉莲", "  ", "Frieren"],
            None,
            1,
            100,
        );
        assert!(fallback.contains("type=%E5%8A%A8%E7%94%BB&page=1&pageSize=100"));
        assert_eq!(fallback.matches("&include=").count(), 2);
    }

    #[test]
    fn parses_resources_formats_sizes_and_groups_by_fansub() {
        assert_eq!(format_byte_size(0), None);
        assert_eq!(format_byte_size(1_073_741_824).as_deref(), Some("1.00 GB"));
        assert_eq!(format_byte_size(524_288_000).as_deref(), Some("500.0 MB"));

        let json = r#"{
          "status": "OK",
          "resources": [
            {
              "title": "[桜都字幕组] 芙莉莲 [01]",
              "magnet": "magnet:?xt=urn:btih:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
              "size": 876189696,
              "createdAt": "2026-12-06T10:19:00.000Z",
              "subjectId": 400602,
              "fansub": { "id": 9, "name": "桜都字幕组" }
            },
            {
              "title": "[桜都字幕组] 芙莉莲 [02]",
              "magnet": "magnet:?xt=urn:btih:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
              "size": 1073741824,
              "createdAt": "2026-12-13T10:19:00.000Z",
              "subjectId": 400602,
              "fansub": { "id": 9, "name": "桜都字幕组" }
            },
            {
              "title": "[个人搬运] 芙莉莲 合集",
              "magnet": "magnet:?xt=urn:btih:cccccccccccccccccccccccccccccccccccccccc",
              "size": 2147483648,
              "createdAt": "2026-12-14T00:00:00.000Z",
              "subjectId": 400602,
              "fansub": null
            }
          ],
          "pagination": { "page": 1, "pageSize": 100, "complete": false }
        }"#;
        let page = parse_resources_page(json).expect("parses resources");
        assert!(!page.complete);
        assert_eq!(page.items.len(), 3);
        assert_eq!(page.items[0].size.as_deref(), Some("835.6 MB"));
        assert_eq!(page.items[1].size.as_deref(), Some("1.00 GB"));
        assert_eq!(page.items[2].fansub_id, None);

        let groups = group_episodes_by_fansub(&page.items);
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].id, SubgroupId::new(9));
        assert_eq!(groups[0].name, "桜都字幕组");
        assert_eq!(groups[0].episode_count, 2);
        assert_eq!(groups[1].id, UNGROUPED_SUBGROUP_ID);
        assert_eq!(groups[1].name, UNGROUPED_SUBGROUP_NAME);
        assert_eq!(groups[1].episode_count, 1);

        assert_eq!(episodes_for_group(&page.items, SubgroupId::new(9)).len(), 2);
        assert_eq!(
            episodes_for_group(&page.items, UNGROUPED_SUBGROUP_ID).len(),
            1
        );
    }
}
