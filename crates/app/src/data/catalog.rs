//! Catalog API requests for Bangumi.tv metadata and AnimeGarden BT resources.
//!
//! URL builders, wire DTOs, and mappers live in `bango-core::api`; this module
//! executes the HTTP requests through NSH's `fetch`.

use bango_core::{
    ApiError, Bangumi, BangumiId, Episode, Subscription, api, merge_episodes,
    model::UNGROUPED_SUBGROUP_ID,
};
use nsh_core::platform::HttpRequest;
use nsh_core::prelude::*;

/// Number of bangumi subjects requested per Bangumi.tv search page.
pub const SEARCH_PAGE_SIZE: usize = 20;

fn bgm_get(url: String) -> HttpRequest {
    let mut request = HttpRequest::from(url);
    request
        .headers
        .push(("User-Agent".to_owned(), api::BGM_USER_AGENT.to_owned()));
    request
        .headers
        .push(("Accept".to_owned(), "application/json".to_owned()));
    request
        .headers
        .push(("Cache-Control".to_owned(), "no-cache".to_owned()));
    request
}

fn bgm_post_json(url: String, body: String) -> HttpRequest {
    let mut request = HttpRequest::post(url, body.into_bytes());
    request
        .headers
        .push(("User-Agent".to_owned(), api::BGM_USER_AGENT.to_owned()));
    request
        .headers
        .push(("Content-Type".to_owned(), "application/json".to_owned()));
    request
        .headers
        .push(("Accept".to_owned(), "application/json".to_owned()));
    request
        .headers
        .push(("Cache-Control".to_owned(), "no-cache".to_owned()));
    request
}

fn garden_get(url: String) -> HttpRequest {
    let mut request = HttpRequest::from(url);
    request
        .headers
        .push(("Accept".to_owned(), "application/json".to_owned()));
    request
        .headers
        .push(("Cache-Control".to_owned(), "no-cache".to_owned()));
    request
}

async fn send_text(request: HttpRequest) -> Result<String, ApiError> {
    let response = fetch(request).await.map_err(ApiError::Network)?;
    if !response.ok() {
        return Err(ApiError::Status(response.status()));
    }
    Ok(response.text())
}

/// Weekly broadcast listing (`GET /calendar`).
pub async fn home() -> Result<Vec<Bangumi>, ApiError> {
    let text = send_text(bgm_get(api::calendar_url())).await?;
    api::parse_calendar(&text)
}

/// One bangumi subject's full metadata (`GET /v0/subjects/{id}`).
pub async fn detail(id: BangumiId) -> Result<Bangumi, ApiError> {
    let text = send_text(bgm_get(api::detail_url(id))).await?;
    api::parse_detail(&text)
}

/// One page of Bangumi.tv subject search (`POST /v0/search/subjects`).
pub async fn search_bangumi(
    query: &str,
    offset: usize,
) -> Result<api::BangumiSearchPage, ApiError> {
    let url = api::search_url(SEARCH_PAGE_SIZE, offset);
    let body = api::search_request_body(query);
    let text = send_text(bgm_post_json(url, body)).await?;
    api::parse_search(&text)
}

/// One page of AnimeGarden resources for a bangumi, recording whether a title
/// search fallback was used for older subjects without a `subjectId` link.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BangumiResourcesPage {
    /// Episodes returned on this page.
    pub episodes: Vec<Episode>,
    /// True when AnimeGarden reports no further pages exist.
    pub complete: bool,
    /// True when the page came from title-based search instead of `subjectId`.
    pub used_title_fallback: bool,
}

fn collect_titles<'a>(title: &'a str, original_title: Option<&'a str>) -> Vec<&'a str> {
    let mut titles = Vec::new();
    let trimmed = title.trim();
    if !trimmed.is_empty() {
        titles.push(trimmed);
    }
    if let Some(orig) = original_title.map(str::trim).filter(|s| !s.is_empty()) {
        titles.push(orig);
    }
    titles
}

/// Fetches one page of BT resources for a bangumi from AnimeGarden, falling
/// back to title search on page 1 when `subject={id}` returns no matches.
pub async fn bangumi_resources(
    id: BangumiId,
    title: &str,
    original_title: Option<&str>,
    page: usize,
    force_title_fallback: bool,
) -> Result<BangumiResourcesPage, ApiError> {
    let titles = collect_titles(title, original_title);
    if !force_title_fallback {
        let url = api::subject_resources_url(id, None, page, api::GARDEN_PAGE_SIZE);
        let text = send_text(garden_get(url)).await?;
        let parsed = api::parse_resources_page(&text)?;
        if !(page == 1 && parsed.items.is_empty() && !titles.is_empty()) {
            return Ok(BangumiResourcesPage {
                episodes: parsed.items,
                complete: parsed.complete,
                used_title_fallback: false,
            });
        }
    }

    if titles.is_empty() {
        return Ok(BangumiResourcesPage {
            episodes: Vec::new(),
            complete: true,
            used_title_fallback: force_title_fallback,
        });
    }

    let fallback_url = api::title_resources_url(&titles, None, page, api::GARDEN_PAGE_SIZE);
    let text = send_text(garden_get(fallback_url)).await?;
    let parsed = api::parse_resources_page(&text)?;
    Ok(BangumiResourcesPage {
        episodes: parsed.items,
        complete: parsed.complete,
        used_title_fallback: true,
    })
}

/// Fetches recent releases for one subscribed `(bangumi, fansub)` pair, using
/// title-based fallback for older works without a subject link.
pub async fn subscription_episodes(subscription: &Subscription) -> Result<Vec<Episode>, ApiError> {
    let fansub_filter = (subscription.group_id != UNGROUPED_SUBGROUP_ID)
        .then_some(subscription.group_name.as_str());
    let subject_url = api::subject_resources_url(
        subscription.bangumi_id,
        fansub_filter,
        1,
        api::GARDEN_PAGE_SIZE,
    );
    let subject_text = send_text(garden_get(subject_url)).await?;
    let mut items = api::parse_resources_page(&subject_text)?.items;

    if items.is_empty() {
        let titles = collect_titles(
            &subscription.bangumi_title,
            subscription.original_title.as_deref(),
        );
        if !titles.is_empty() {
            let title_url =
                api::title_resources_url(&titles, fansub_filter, 1, api::GARDEN_PAGE_SIZE);
            let title_text = send_text(garden_get(title_url)).await?;
            items = api::parse_resources_page(&title_text)?.items;
        }
    }

    if subscription.group_id == UNGROUPED_SUBGROUP_ID {
        items = api::episodes_for_group(&items, UNGROUPED_SUBGROUP_ID);
    }

    let mut deduped = Vec::with_capacity(items.len());
    merge_episodes(&mut deduped, items);
    Ok(deduped)
}
