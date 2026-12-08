//! Wire shapes to the domain model: pure functions, testable without a
//! network.

use crate::{
    model::{Bangumi, BangumiId, BangumiKind, Episode, SubgroupId, SubtitleGroup, Weekday},
    season::{Season, SeasonName},
};

use super::{
    ApiError,
    dto::{BangumiDto, EpisodeDto, Page, SubtitleGroupDto},
};

/// Joins a listing path (`/images/a.jpg`) to the site, passing absolute
/// URLs through unchanged.
pub fn absolute_url(path: &str) -> String {
    let path = path.trim();
    let lower = path.to_ascii_lowercase();
    if lower.starts_with("https://") || lower.starts_with("http://") {
        path.to_owned()
    } else if lower.starts_with("//") {
        format!("https:{path}")
    } else {
        format!("{}{path}", super::BASE_URL)
    }
}

/// Reads the home listing (`GET /api/v1/bangumi`).
pub fn parse_home(json: &str) -> Result<Vec<Bangumi>, ApiError> {
    let page: Page<BangumiDto> = serde_json::from_str(json).map_err(decode)?;
    Ok(page.items.into_iter().map(bangumi).collect())
}

/// Reads one bangumi's detail (`GET /api/v1/bangumi/{id}`), which is a bare
/// object rather than a list envelope.
pub fn parse_detail(json: &str) -> Result<Bangumi, ApiError> {
    let dto: BangumiDto = serde_json::from_str(json).map_err(decode)?;
    Ok(bangumi(dto))
}

/// One page of episodes along with the server's `hasMore` signal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EpisodePage {
    /// Episodes on this page.
    pub items: Vec<Episode>,
    /// Whether the server reports more pages after this one.
    pub has_more: bool,
}

/// Rewrites a catalog cover image URL into a lightweight portrait WebP
/// thumbnail (`400×560`), leaving third-party URLs unchanged.
pub fn thumbnail_url(url: &str) -> String {
    let trimmed = url.trim();
    let base = trimmed.split_once('?').map_or(trimmed, |(b, _)| b);
    if base.starts_with(super::BASE_URL) && base.contains("/images/") {
        format!("{base}?format=webp&width=400&height=560")
    } else {
        trimmed.to_owned()
    }
}

/// Reads one page of search or episode rows, preserving `hasMore`.
pub fn parse_episodes_page(json: &str) -> Result<EpisodePage, ApiError> {
    let page: Page<EpisodeDto> = serde_json::from_str(json).map_err(decode)?;
    let count = page.items.len();
    let has_more = page.has_more.unwrap_or(false) && count > 0;
    Ok(EpisodePage {
        items: page.items.into_iter().map(episode).collect(),
        has_more,
    })
}

/// Reads one page of search or episode rows.
pub fn parse_episodes(json: &str) -> Result<Vec<Episode>, ApiError> {
    parse_episodes_page(json).map(|page| page.items)
}

/// Why a response was not the JSON the app expected.
fn decode(error: serde_json::Error) -> ApiError {
    ApiError::Decode(error.to_string())
}

/// One bangumi DTO as the domain model.
fn bangumi(dto: BangumiDto) -> Bangumi {
    Bangumi {
        id: BangumiId::new(dto.id),
        title: dto.title,
        kind: dto
            .kind
            .as_deref()
            .map(BangumiKind::from_label)
            .unwrap_or(BangumiKind::Tv),
        cover_url: dto.cover_url.as_deref().map(absolute_url),
        broadcast_day: dto.day_of_week.as_deref().and_then(Weekday::from_label),
        start_date: dto.start_date,
        updated_at: dto.updated_at,
        description: dto.description,
        seasons: dto.seasons.into_iter().filter_map(season).collect(),
        groups: dto.subtitle_groups.into_iter().map(group).collect(),
    }
}

/// One season DTO, when its name matches a known season label.
fn season(dto: super::dto::SeasonDto) -> Option<Season> {
    SeasonName::from_short_label(&dto.season).map(|name| Season::new(dto.year, name))
}

/// One subtitle-group DTO as the domain model.
fn group(dto: SubtitleGroupDto) -> SubtitleGroup {
    SubtitleGroup {
        id: SubgroupId::new(dto.id),
        name: dto.name,
        episode_count: dto.episode_count,
        latest_published_at: dto.latest_published_at,
    }
}

/// One release DTO as the domain model.
fn episode(dto: EpisodeDto) -> Episode {
    let magnet = dto.magnet_url.or_else(|| {
        dto.hash
            .as_deref()
            .filter(|h| !h.trim().is_empty())
            .map(|h| format!("magnet:?xt=urn:btih:{}", h.trim()))
    });
    Episode {
        title: dto.title,
        magnet,
        torrent: dto.torrent_url.as_deref().map(absolute_url),
        size: dto.size,
        published_at: dto.published_at,
        bangumi_id: dto.bangumi_id.filter(|id| *id > 0).map(BangumiId::new),
        bangumi_title: dto.bangumi_title.filter(|title| !title.trim().is_empty()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rewrites_catalog_urls_and_thumbnails() {
        assert_eq!(
            absolute_url("/images/a.jpg"),
            format!("{}/images/a.jpg", super::super::BASE_URL)
        );
        assert_eq!(absolute_url("//cdn.test/a.jpg"), "https://cdn.test/a.jpg");
        assert_eq!(
            thumbnail_url("https://mikanani.me/images/Bangumi/a.jpg?old=1"),
            "https://mikanani.me/images/Bangumi/a.jpg?format=webp&width=400&height=560"
        );
        assert_eq!(
            thumbnail_url("https://other.example/cover.png"),
            "https://other.example/cover.png"
        );
    }

    #[test]
    fn parses_home_detail_and_episodes_fixtures() {
        let home = parse_home(
            r#"{
              "items": [{
                "id": 4111,
                "title": "葬送的芙莉莲",
                "type": "TV",
                "dayOfWeek": "星期五",
                "coverUrl": "/images/Bangumi/frieren.jpg",
                "seasons": [{ "year": 2026, "season": "秋" }]
              }]
            }"#,
        )
        .expect("parses home");
        assert_eq!(home.len(), 1);
        assert_eq!(home[0].id, BangumiId::new(4111));
        assert_eq!(home[0].broadcast_day, Some(Weekday::Fri));
        assert_eq!(
            home[0].cover_url.as_deref(),
            Some("https://mikanani.me/images/Bangumi/frieren.jpg")
        );

        let detail = parse_detail(
            r#"{
              "id": 4111,
              "title": "葬送的芙莉莲",
              "type": "剧场版",
              "subtitleGroups": [{ "id": 615, "name": "樱都字幕组", "episodeCount": 21 }]
            }"#,
        )
        .expect("parses detail");
        assert_eq!(detail.kind, BangumiKind::Movie);
        assert_eq!(detail.groups[0].id, SubgroupId::new(615));

        let page = parse_episodes_page(
            r#"{
              "hasMore": true,
              "items": [{
                "title": "Ep 01",
                "hash": "0123456789abcdef0123456789abcdef01234567",
                "torrentUrl": "/Download/1.torrent",
                "bangumiId": 0,
                "bangumiTitle": "   "
              }]
            }"#,
        )
        .expect("parses episodes");
        assert!(page.has_more);
        assert_eq!(
            page.items[0].magnet.as_deref(),
            Some("magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567")
        );
        assert_eq!(page.items[0].bangumi_id, None);
        assert_eq!(page.items[0].bangumi_title, None);
    }
}
