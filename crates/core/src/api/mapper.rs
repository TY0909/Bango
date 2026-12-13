//! Wire shapes to the domain model: pure functions, testable without a
//! network.

use crate::{
    model::{Bangumi, BangumiId, BangumiKind, Episode, SubgroupId, SubtitleGroup, Weekday},
    season::{Season, SeasonName},
};

use super::{
    ApiError, absolute_url,
    dto::{BangumiDto, EpisodeDto, Page, SubtitleGroupDto},
};

/// One page of episodes along with the server's `hasMore` signal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EpisodePage {
    /// Episodes on this page.
    pub items: Vec<Episode>,
    /// Whether the server reports more pages after this one.
    pub has_more: bool,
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

/// Reads one page of episode rows, preserving `hasMore`.
pub fn parse_episodes_page(json: &str) -> Result<EpisodePage, ApiError> {
    let page: Page<EpisodeDto> = serde_json::from_str(json).map_err(decode)?;
    let count = page.items.len();
    let has_more = page.has_more.unwrap_or(false) && count > 0;
    Ok(EpisodePage {
        items: page.items.into_iter().map(episode).collect(),
        has_more,
    })
}

/// Reads one page of episode rows.
pub fn parse_episodes(json: &str) -> Result<Vec<Episode>, ApiError> {
    parse_episodes_page(json).map(|page| page.items)
}

fn decode(error: serde_json::Error) -> ApiError {
    ApiError::Decode(error.to_string())
}

fn bangumi(dto: BangumiDto) -> Bangumi {
    let title = dto.title.trim().to_owned();
    let original_title = dto
        .title_original
        .as_deref()
        .map(str::trim)
        .filter(|orig| !orig.is_empty() && *orig != title)
        .map(str::to_owned);
    Bangumi {
        id: BangumiId::new(dto.id),
        title,
        original_title,
        kind: dto
            .kind
            .as_deref()
            .map(BangumiKind::from_label)
            .unwrap_or(BangumiKind::Tv),
        cover_url: dto
            .cover_url
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(absolute_url),
        broadcast_day: dto.day_of_week.as_deref().and_then(Weekday::from_label),
        start_date: dto.start_date,
        updated_at: dto.updated_at,
        description: dto.description,
        seasons: dto.seasons.into_iter().filter_map(season).collect(),
        groups: dto.subtitle_groups.into_iter().map(group).collect(),
    }
}

fn season(dto: super::dto::SeasonDto) -> Option<Season> {
    SeasonName::from_short_label(dto.season.trim()).map(|name| Season::new(dto.year, name))
}

fn group(dto: SubtitleGroupDto) -> SubtitleGroup {
    SubtitleGroup {
        id: SubgroupId::new(dto.id),
        name: dto.name,
        episode_count: dto.episode_count,
        latest_published_at: dto.latest_published_at,
    }
}

fn episode(dto: EpisodeDto) -> Episode {
    let magnet = dto.magnet_url.filter(|m| !m.trim().is_empty()).or_else(|| {
        dto.hash
            .as_deref()
            .map(str::trim)
            .filter(|h| !h.is_empty())
            .map(|h| format!("magnet:?xt=urn:btih:{h}"))
    });
    Episode {
        title: dto.title,
        magnet,
        torrent: dto
            .torrent_url
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(absolute_url),
        size: dto.size,
        published_at: dto.published_at,
        bangumi_id: dto.bangumi_id.filter(|id| *id > 0).map(BangumiId::new),
        fansub_id: dto
            .subtitle_group_id
            .filter(|id| *id > 0)
            .map(SubgroupId::new),
        fansub_name: dto
            .subtitle_group_name
            .map(|name| name.trim().to_owned())
            .filter(|name| !name.is_empty()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::{
        BASE_URL, MIRROR_BASE_URL, absolute_url_for_origin, origin_from_url, relative_cover_path,
        thumbnail_url, thumbnail_url_for_origin,
    };

    #[test]
    fn rewrites_mikan_urls_and_thumbnails() {
        assert_eq!(
            absolute_url("/images/Bangumi/a.jpg"),
            format!("{BASE_URL}/images/Bangumi/a.jpg")
        );
        assert_eq!(
            absolute_url("http://mikanani.me/Download/20261210/abc.torrent"),
            format!("{BASE_URL}/Download/20261210/abc.torrent")
        );
        assert_eq!(
            absolute_url("https://mikanani.me/images/Bangumi/a.jpg"),
            format!("{BASE_URL}/images/Bangumi/a.jpg")
        );
        assert_eq!(absolute_url("//cdn.test/a.jpg"), "https://cdn.test/a.jpg");
        assert_eq!(
            thumbnail_url("https://mikanani.me/images/Bangumi/a.jpg?old=1"),
            format!("{BASE_URL}/images/Bangumi/a.jpg?format=webp&width=400&height=560")
        );
        assert_eq!(
            thumbnail_url("https://other.example/cover.png?v=1"),
            "https://other.example/cover.png?v=1"
        );
        assert_eq!(
            relative_cover_path(
                "https://mikanani.me/images/Bangumi/202610/a.jpg?width=400&height=400"
            ),
            Some("/images/Bangumi/202610/a.jpg".to_owned())
        );
        assert_eq!(
            relative_cover_path("/images/Bangumi/202610/a.jpg"),
            Some("/images/Bangumi/202610/a.jpg".to_owned())
        );
        assert_eq!(relative_cover_path("   "), None);
    }

    #[test]
    fn detects_mikan_origins_and_preserves_path_case() {
        assert_eq!(
            origin_from_url("https://mikanani.me/api/v1/bangumi"),
            Some(MIRROR_BASE_URL)
        );
        assert_eq!(
            origin_from_url("http://mikanani.me?x=1"),
            Some(MIRROR_BASE_URL)
        );
        assert_eq!(
            origin_from_url("https://mikanime.tv/api/v1/bangumi"),
            Some(BASE_URL)
        );
        assert_eq!(origin_from_url("https://example.com/api"), None);

        assert_eq!(
            thumbnail_url_for_origin("/images/Bangumi/202610/a.jpg", MIRROR_BASE_URL),
            "https://mikanani.me/images/Bangumi/202610/a.jpg?format=webp&width=400&height=560"
        );
        assert_eq!(
            thumbnail_url_for_origin(
                "https://mikanime.tv/images/Bangumi/202610/a.jpg",
                MIRROR_BASE_URL
            ),
            "https://mikanani.me/images/Bangumi/202610/a.jpg?format=webp&width=400&height=560"
        );
        assert_eq!(
            thumbnail_url_for_origin("https://mikanani.me/images/Bangumi/202610/a.jpg", BASE_URL),
            "https://mikanime.tv/images/Bangumi/202610/a.jpg?format=webp&width=400&height=560"
        );
        assert_eq!(
            absolute_url_for_origin(
                "https://mikanime.tv/Download/20261002/abc.torrent",
                MIRROR_BASE_URL
            ),
            "https://mikanani.me/Download/20261002/abc.torrent"
        );
    }

    #[test]
    fn parses_home_detail_and_episodes_fixtures() {
        let home = parse_home(
            r#"{
              "items": [{
                "id": 4111,
                "title": "葬送的芙莉莲",
                "titleOriginal": "葬送のフリーレン",
                "type": "TV",
                "dayOfWeek": "星期五",
                "coverUrl": "/images/Bangumi/frieren.jpg",
                "seasons": [{ "year": 2026, "season": "秋" }]
              }, {
                "id": 4112,
                "title": "同一标题",
                "titleOriginal": "同一标题",
                "type": "WEB",
                "dayOfWeek": "星期一",
                "coverUrl": "http://mikanani.me/images/Bangumi/same.jpg",
                "seasons": [{ "year": 2026, "season": "秋" }]
              }]
            }"#,
        )
        .expect("parses home");
        assert_eq!(home.len(), 2);
        assert_eq!(home[0].id, BangumiId::new(4111));
        assert_eq!(home[0].original_title.as_deref(), Some("葬送のフリーレン"));
        assert_eq!(home[0].broadcast_day, Some(Weekday::Fri));
        assert_eq!(
            home[0].cover_url.as_deref(),
            Some("https://mikanime.tv/images/Bangumi/frieren.jpg")
        );
        assert_eq!(home[1].original_title, None);
        assert_eq!(home[1].kind, BangumiKind::Web);
        assert_eq!(
            home[1].cover_url.as_deref(),
            Some("https://mikanime.tv/images/Bangumi/same.jpg")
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
                "torrentUrl": "http://mikanani.me/Download/1.torrent",
                "bangumiId": 4111,
                "subtitleGroupId": 615,
                "subtitleGroupName": "樱都字幕组"
              }]
            }"#,
        )
        .expect("parses episodes");
        assert!(page.has_more);
        assert_eq!(
            page.items[0].magnet.as_deref(),
            Some("magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567")
        );
        assert_eq!(
            page.items[0].torrent.as_deref(),
            Some("https://mikanime.tv/Download/1.torrent")
        );
        assert_eq!(page.items[0].bangumi_id, Some(BangumiId::new(4111)));
        assert_eq!(page.items[0].fansub_id, Some(SubgroupId::new(615)));
        assert_eq!(page.items[0].fansub_name.as_deref(), Some("樱都字幕组"));
    }
}
