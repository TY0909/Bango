//! Catalog API requests for Mikan Project (`https://mikanime.tv`).
//!
//! URL builders, wire DTOs, HTML parsers, and mappers live in
//! `bango-core::api`; this module executes the HTTP requests through NSH's
//! `fetch`.

use bango_core::{
    ApiError, Bangumi, BangumiId, CatalogEntry, Episode, Season, SubgroupId, Subscription, api,
    merge_episodes,
};
use nsh_core::platform::HttpRequest;
use nsh_core::prelude::*;

fn json_get(url: String) -> HttpRequest {
    let mut request = HttpRequest::from(url);
    request
        .headers
        .push(("Accept".to_owned(), "application/json".to_owned()));
    request
        .headers
        .push(("Cache-Control".to_owned(), "no-cache".to_owned()));
    request
}

fn html_get(url: String) -> HttpRequest {
    let mut request = HttpRequest::from(url);
    request
        .headers
        .push(("Accept".to_owned(), "text/html".to_owned()));
    request
        .headers
        .push(("Cache-Control".to_owned(), "no-cache".to_owned()));
    request
}

/// A fetched catalog payload alongside the final Mikan origin observed after
/// HTTP redirects (`https://mikanime.tv` in China, `https://mikanani.me`
/// when redirected overseas).
#[derive(Debug, Clone)]
pub struct CatalogResponse<T> {
    /// Parsed response payload.
    pub data: T,
    /// Detected Mikan origin from `response.head.url`, if recognized.
    pub origin: Option<&'static str>,
}

async fn send_text(request: HttpRequest) -> Result<CatalogResponse<String>, ApiError> {
    let response = fetch(request).await.map_err(ApiError::Network)?;
    if !response.ok() {
        return Err(ApiError::Status(response.status()));
    }
    let origin = api::origin_from_url(&response.head.url);
    Ok(CatalogResponse {
        data: response.text(),
        origin,
    })
}

/// Current season's home listing (`GET /api/v1/bangumi`).
pub async fn home() -> Result<CatalogResponse<Vec<Bangumi>>, ApiError> {
    let fetched = send_text(json_get(api::home_url())).await?;
    Ok(CatalogResponse {
        data: api::parse_home(&fetched.data)?,
        origin: fetched.origin,
    })
}

/// One bangumi's metadata and subtitle groups (`GET /api/v1/bangumi/{id}`).
pub async fn detail(id: BangumiId) -> Result<CatalogResponse<Bangumi>, ApiError> {
    let fetched = send_text(json_get(api::detail_url(id))).await?;
    Ok(CatalogResponse {
        data: api::parse_detail(&fetched.data)?,
        origin: fetched.origin,
    })
}

/// One page of episodes for a bangumi, optionally filtered to one subtitle group.
pub async fn episodes(
    id: BangumiId,
    page: usize,
    group: Option<SubgroupId>,
) -> Result<api::EpisodePage, ApiError> {
    let url = api::episodes_url(id, page, api::EPISODES_PAGE_SIZE, group);
    let fetched = send_text(json_get(url)).await?;
    let mut page = api::parse_episodes_page(&fetched.data)?;
    if let Some(origin) = fetched.origin {
        for episode in &mut page.items {
            if let Some(torrent) = episode.torrent.as_mut() {
                *torrent = api::absolute_url_for_origin(torrent, origin);
            }
        }
    }
    Ok(page)
}

/// Fetches recent releases for one subscribed `(bangumi, subtitle_group)` pair.
pub async fn subscription_episodes(subscription: &Subscription) -> Result<Vec<Episode>, ApiError> {
    let page = episodes(subscription.bangumi_id, 1, Some(subscription.group_id)).await?;
    let mut deduped = Vec::with_capacity(page.items.len());
    merge_episodes(&mut deduped, page.items);
    Ok(deduped)
}

/// Fetches one historical/missed season's bangumi entries from Mikan's cover-flow
/// HTML endpoint for cross-season catalog backfill.
pub async fn season_entries(season: Season) -> Result<Vec<CatalogEntry>, ApiError> {
    let fetched = send_text(html_get(api::season_html_url(season))).await?;
    Ok(api::parse_season_cover_flow(&fetched.data, season))
}
