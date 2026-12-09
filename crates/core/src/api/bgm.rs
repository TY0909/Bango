//! Bangumi.tv (`/calendar`, `/v0/subjects/{id}`, `/v0/search/subjects`) URLs,
//! request bodies, wire DTOs, and pure domain mappers.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::{
    model::{Bangumi, BangumiId, BangumiKind, Weekday},
    season::Season,
};

use super::{ApiError, BGM_BASE_URL};

/// Weekly broadcast calendar endpoint (`GET /calendar`).
pub fn calendar_url() -> String {
    format!("{BGM_BASE_URL}/calendar")
}

/// One bangumi subject's full metadata endpoint (`GET /v0/subjects/{id}`).
pub fn detail_url(id: BangumiId) -> String {
    format!("{BGM_BASE_URL}/v0/subjects/{}", id.get())
}

/// Subject search endpoint (`POST /v0/search/subjects?limit=..&offset=..`).
pub fn search_url(limit: usize, offset: usize) -> String {
    format!("{BGM_BASE_URL}/v0/search/subjects?limit={limit}&offset={offset}")
}

#[derive(Serialize)]
struct SearchFilter {
    #[serde(rename = "type")]
    kind: [u8; 1],
}

#[derive(Serialize)]
struct SearchBody<'a> {
    keyword: &'a str,
    sort: &'a str,
    filter: SearchFilter,
}

/// JSON body for anime subject search (`type = [2]`).
pub fn search_request_body(keyword: &str) -> String {
    serde_json::to_string(&SearchBody {
        keyword,
        sort: "match",
        filter: SearchFilter { kind: [2] },
    })
    .unwrap_or_else(|_| r#"{"keyword":"","sort":"match","filter":{"type":[2]}}"#.to_owned())
}

/// Normalizes a Bangumi cover URL to HTTPS.
fn normalize_cover_url(url: &str) -> Option<String> {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some(rest) = trimmed.strip_prefix("http://lain.bgm.tv/") {
        Some(format!("https://lain.bgm.tv/{rest}"))
    } else if trimmed.starts_with("//") {
        Some(format!("https:{trimmed}"))
    } else {
        Some(trimmed.to_owned())
    }
}

/// Rewrites a Bangumi `lain.bgm.tv` large cover URL into its lightweight 400px
/// resized CDN variant while upgrading `http://` to `https://`.
pub fn thumbnail_url(url: &str) -> String {
    let Some(normalized) = normalize_cover_url(url) else {
        return String::new();
    };
    let base = normalized
        .split_once('?')
        .map_or(normalized.as_str(), |(b, _)| b);
    if let Some(rest) = base.strip_prefix("https://lain.bgm.tv/pic/cover/l/") {
        format!("https://lain.bgm.tv/r/400/pic/cover/l/{rest}")
    } else {
        normalized
    }
}

fn season_from_date(date: &str) -> Option<Season> {
    let mut parts = date.trim().split('-');
    let year = parts.next()?.parse::<i32>().ok()?;
    let month = parts.next()?.parse::<u8>().ok()?;
    Season::from_year_month(year, month)
}

#[derive(Debug, Default, Deserialize)]
struct ImagesDto {
    #[serde(default)]
    large: Option<String>,
    #[serde(default)]
    common: Option<String>,
    #[serde(default)]
    medium: Option<String>,
}

fn pick_cover(images: Option<&ImagesDto>, fallback: Option<&str>) -> Option<String> {
    images
        .and_then(|imgs| {
            imgs.large
                .as_deref()
                .or(imgs.common.as_deref())
                .or(imgs.medium.as_deref())
        })
        .or(fallback)
        .and_then(normalize_cover_url)
}

#[derive(Debug, Default, Deserialize)]
struct CalendarWeekdayDto {
    #[serde(default)]
    id: u8,
}

#[derive(Debug, Deserialize)]
struct CalendarItemDto {
    id: u32,
    #[serde(default)]
    name: String,
    #[serde(default)]
    name_cn: String,
    #[serde(default)]
    summary: String,
    #[serde(default)]
    air_date: String,
    #[serde(default)]
    air_weekday: Option<u8>,
    #[serde(default)]
    images: Option<ImagesDto>,
}

#[derive(Debug, Deserialize)]
struct CalendarDayDto {
    #[serde(default)]
    weekday: CalendarWeekdayDto,
    #[serde(default)]
    items: Vec<CalendarItemDto>,
}

#[derive(Debug, Deserialize)]
struct InfoboxItemDto {
    #[serde(default)]
    key: String,
    #[serde(default)]
    value: serde_json::Value,
}

#[derive(Debug, Deserialize)]
struct SubjectDto {
    id: u32,
    #[serde(default)]
    name: String,
    #[serde(default)]
    name_cn: String,
    #[serde(default)]
    platform: Option<String>,
    #[serde(default)]
    date: Option<String>,
    #[serde(default)]
    summary: Option<String>,
    #[serde(default)]
    images: Option<ImagesDto>,
    #[serde(default)]
    image: Option<String>,
    #[serde(default)]
    infobox: Vec<InfoboxItemDto>,
}

#[derive(Debug, Deserialize)]
struct SearchPageDto {
    #[serde(default)]
    total: usize,
    #[serde(default)]
    limit: usize,
    #[serde(default)]
    offset: usize,
    #[serde(default)]
    data: Vec<SubjectDto>,
}

/// One page of Bangumi.tv subject search results.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BangumiSearchPage {
    /// Matched bangumi subjects on this page.
    pub items: Vec<Bangumi>,
    /// Total matched subjects reported by Bangumi.tv.
    pub total: usize,
    /// Requested page size.
    pub limit: usize,
    /// Current result offset.
    pub offset: usize,
}

fn resolve_titles(name: &str, name_cn: &str) -> (String, Option<String>) {
    let raw_name = name.trim();
    let cn_name = name_cn.trim();
    let title = if cn_name.is_empty() {
        raw_name.to_owned()
    } else {
        cn_name.to_owned()
    };
    let original = (!raw_name.is_empty() && raw_name != title).then(|| raw_name.to_owned());
    (title, original)
}

fn non_empty(text: Option<String>) -> Option<String> {
    text.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty())
}

fn decode(error: serde_json::Error) -> ApiError {
    ApiError::Decode(error.to_string())
}

/// Parses Bangumi.tv `GET /calendar` response into the seasonal weekday listing.
pub fn parse_calendar(json: &str) -> Result<Vec<Bangumi>, ApiError> {
    let days: Vec<CalendarDayDto> = serde_json::from_str(json).map_err(decode)?;
    let mut seen = HashSet::new();
    let mut items = Vec::new();
    for day in days {
        let day_weekday = Weekday::from_number(day.weekday.id);
        for item in day.items {
            let Some(cover_url) = pick_cover(item.images.as_ref(), None) else {
                continue;
            };
            let id = BangumiId::new(item.id);
            if !seen.insert(id) {
                continue;
            }
            let (title, original_title) = resolve_titles(&item.name, &item.name_cn);
            let start_date = non_empty(Some(item.air_date));
            let seasons = start_date
                .as_deref()
                .and_then(season_from_date)
                .into_iter()
                .collect();
            let broadcast_day =
                day_weekday.or_else(|| item.air_weekday.and_then(Weekday::from_number));
            items.push(Bangumi {
                id,
                title,
                original_title,
                kind: BangumiKind::Tv,
                cover_url: Some(cover_url),
                broadcast_day,
                start_date,
                updated_at: None,
                description: non_empty(Some(item.summary)),
                seasons,
                groups: Vec::new(),
            });
        }
    }
    Ok(items)
}

fn map_subject(dto: SubjectDto) -> Bangumi {
    let (title, original_title) = resolve_titles(&dto.name, &dto.name_cn);
    let start_date = non_empty(dto.date);
    let seasons = start_date
        .as_deref()
        .and_then(season_from_date)
        .into_iter()
        .collect();
    let broadcast_day = dto
        .infobox
        .iter()
        .find(|item| item.key == "放送星期")
        .and_then(|item| item.value.as_str())
        .and_then(Weekday::from_label);
    Bangumi {
        id: BangumiId::new(dto.id),
        title,
        original_title,
        kind: dto
            .platform
            .as_deref()
            .map(BangumiKind::from_label)
            .unwrap_or(BangumiKind::Tv),
        cover_url: pick_cover(dto.images.as_ref(), dto.image.as_deref()),
        broadcast_day,
        start_date,
        updated_at: None,
        description: non_empty(dto.summary),
        seasons,
        groups: Vec::new(),
    }
}

/// Parses Bangumi.tv `GET /v0/subjects/{id}` metadata response.
pub fn parse_detail(json: &str) -> Result<Bangumi, ApiError> {
    let dto: SubjectDto = serde_json::from_str(json).map_err(decode)?;
    Ok(map_subject(dto))
}

/// Parses Bangumi.tv `POST /v0/search/subjects` paginated response.
pub fn parse_search(json: &str) -> Result<BangumiSearchPage, ApiError> {
    let dto: SearchPageDto = serde_json::from_str(json).map_err(decode)?;
    Ok(BangumiSearchPage {
        items: dto.data.into_iter().map(map_subject).collect(),
        total: dto.total,
        limit: dto.limit,
        offset: dto.offset,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::season::SeasonName;

    #[test]
    fn upgrades_and_resizes_bgm_cover_urls() {
        assert_eq!(
            thumbnail_url("http://lain.bgm.tv/pic/cover/l/13/c5/400602_ZI8Y9.jpg"),
            "https://lain.bgm.tv/r/400/pic/cover/l/13/c5/400602_ZI8Y9.jpg"
        );
        assert_eq!(
            thumbnail_url("https://lain.bgm.tv/r/400/pic/cover/l/13/c5/400602_ZI8Y9.jpg"),
            "https://lain.bgm.tv/r/400/pic/cover/l/13/c5/400602_ZI8Y9.jpg"
        );
        assert_eq!(
            thumbnail_url("https://other.example/cover.png"),
            "https://other.example/cover.png"
        );
    }

    #[test]
    fn parses_calendar_deduplicating_and_deriving_seasons() {
        let json = r#"[
          {
            "weekday": { "id": 5, "cn": "星期五" },
            "items": [
              {
                "id": 400602,
                "name": "葬送のフリーレン",
                "name_cn": "葬送的芙莉莲",
                "summary": "",
                "air_date": "2023-09-29",
                "air_weekday": 5,
                "images": { "large": "http://lain.bgm.tv/pic/cover/l/13/c5/400602_ZI8Y9.jpg" }
              },
              {
                "id": 400602,
                "name": "葬送のフリーレン",
                "name_cn": "葬送的芙莉莲",
                "air_date": "2023-09-29",
                "images": { "large": "http://lain.bgm.tv/pic/cover/l/13/c5/400602_ZI8Y9.jpg" }
              },
              {
                "id": 498559,
                "name": "Electro Andes",
                "name_cn": "",
                "air_date": "2024-01-01",
                "images": null
              }
            ]
          }
        ]"#;
        let items = parse_calendar(json).expect("parses calendar");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, BangumiId::new(400602));
        assert_eq!(items[0].title, "葬送的芙莉莲");
        assert_eq!(items[0].original_title.as_deref(), Some("葬送のフリーレン"));
        assert_eq!(items[0].broadcast_day, Some(Weekday::Fri));
        assert_eq!(
            items[0].cover_url.as_deref(),
            Some("https://lain.bgm.tv/pic/cover/l/13/c5/400602_ZI8Y9.jpg")
        );
        assert_eq!(
            items[0].seasons,
            vec![Season::new(2023, SeasonName::Summer)]
        );
    }

    #[test]
    fn parses_detail_with_mixed_infobox_types_and_search_page() {
        let detail_json = r#"{
          "id": 400602,
          "name": "葬送のフリーレン",
          "name_cn": "葬送的芙莉莲",
          "platform": "剧场版",
          "date": "2026-10-02",
          "summary": "旅途继续。",
          "images": { "large": "https://lain.bgm.tv/pic/cover/l/a.jpg" },
          "infobox": [
            { "key": "别名", "value": [{ "v": "Frieren" }] },
            { "key": "放送星期", "value": "星期五" }
          ]
        }"#;
        let detail = parse_detail(detail_json).expect("parses detail");
        assert_eq!(detail.kind, BangumiKind::Movie);
        assert_eq!(detail.broadcast_day, Some(Weekday::Fri));
        assert_eq!(detail.description.as_deref(), Some("旅途继续。"));
        assert_eq!(detail.seasons, vec![Season::new(2026, SeasonName::Autumn)]);

        let search_json = r#"{
          "total": 17,
          "limit": 20,
          "offset": 0,
          "data": [
            {
              "id": 43558,
              "name": "ジョジョの奇妙な冒険",
              "name_cn": "",
              "platform": "TV",
              "date": "2012-10-05",
              "image": "http://lain.bgm.tv/pic/cover/l/jojo.jpg"
            }
          ]
        }"#;
        let page = parse_search(search_json).expect("parses search");
        assert_eq!(page.total, 17);
        assert_eq!(page.items.len(), 1);
        assert_eq!(page.items[0].title, "ジョジョの奇妙な冒険");
        assert_eq!(page.items[0].original_title, None);
        assert_eq!(
            page.items[0].cover_url.as_deref(),
            Some("https://lain.bgm.tv/pic/cover/l/jojo.jpg")
        );

        let body: serde_json::Value =
            serde_json::from_str(&search_request_body("JOJO")).expect("valid search json");
        assert_eq!(body["keyword"], "JOJO");
        assert_eq!(body["filter"]["type"], serde_json::json!([2]));
    }
}
