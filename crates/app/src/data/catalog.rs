//! Catalog API requests.
//!
//! The URLs and the wire shapes live in `bango-core`; this module performs
//! the request with NSH's `fetch`, so it runs off the UI thread and follows
//! the platform's network stack.

use bango_core::{ApiError, Bangumi, BangumiId, Episode, SubgroupId, api};
use nsh_core::platform::HttpRequest;
use nsh_core::prelude::*;

/// Maximum pages fetched for one subgroup's episode list (5 × 100 = 500 releases).
const MAX_EPISODE_PAGES: usize = 5;

/// The current season's listing.
///
/// Asks intermediate caches to revalidate: upstream caches have answered
/// with a stale season before, and the listing changes all season long.
pub async fn home() -> Result<Vec<Bangumi>, ApiError> {
    let mut request = HttpRequest::from(api::home_url());
    request
        .headers
        .push(("Cache-Control".to_owned(), "no-cache".to_owned()));
    let response = fetch(request).await.map_err(ApiError::Network)?;
    if !response.ok() {
        return Err(ApiError::Status(response.status()));
    }
    api::parse_home(&response.text())
}

/// One bangumi's detail: synopsis, seasons and subtitle groups.
pub async fn detail(id: BangumiId) -> Result<Bangumi, ApiError> {
    let response = fetch(api::detail_url(id))
        .await
        .map_err(ApiError::Network)?;
    if !response.ok() {
        return Err(ApiError::Status(response.status()));
    }
    api::parse_detail(&response.text())
}

/// How many release rows the search endpoint returns per page (its
/// maximum).
pub const SEARCH_PAGE_SIZE: usize = 100;

/// Maximum number of pages the search JSON API serves (10 × 100 = 1,000 rows).
pub const SEARCH_MAX_PAGES: usize = 10;

/// One page of search results.
///
/// Sends `no-cache`: the upstream cache has answered a search with another
/// query's or another page's results before.
pub async fn search(query: &str, page: usize) -> Result<Vec<Episode>, ApiError> {
    let mut request = HttpRequest::from(api::search_url(query, page, SEARCH_PAGE_SIZE));
    request
        .headers
        .push(("Cache-Control".to_owned(), "no-cache".to_owned()));
    let response = fetch(request).await.map_err(ApiError::Network)?;
    if !response.ok() {
        return Err(ApiError::Status(response.status()));
    }
    api::parse_episodes(&response.text())
}

/// Fetches a small batch of search pages concurrently, returning results in
/// the exact order of `pages`.
pub async fn search_pages_batch(
    query: &str,
    pages: &[usize],
) -> Vec<Result<Vec<Episode>, ApiError>> {
    let mut receivers = Vec::with_capacity(pages.len());
    for &page in pages {
        let query = query.to_owned();
        let (tx, rx) = tokio::sync::oneshot::channel();
        spawn(async move {
            let _ = tx.send(search(&query, page).await);
        });
        receivers.push(rx);
    }
    let mut out = Vec::with_capacity(receivers.len());
    for rx in receivers {
        match rx.await {
            Ok(result) => out.push(result),
            Err(_) => out.push(Err(ApiError::Network("请求已取消".to_owned()))),
        }
    }
    out
}

/// A bangumi's episodes, all groups or one of them, following `hasMore`
/// across pages up to [`MAX_EPISODE_PAGES`].
pub async fn episodes(id: BangumiId, group: Option<SubgroupId>) -> Result<Vec<Episode>, ApiError> {
    let mut all = Vec::new();
    for page_number in 1..=MAX_EPISODE_PAGES {
        let url = api::episodes_url(id, page_number, 100, group);
        let mut request = HttpRequest::from(url);
        request
            .headers
            .push(("Cache-Control".to_owned(), "no-cache".to_owned()));
        let response = fetch(request).await.map_err(ApiError::Network)?;
        if !response.ok() {
            if all.is_empty() {
                return Err(ApiError::Status(response.status()));
            }
            break;
        }
        let page = api::parse_episodes_page(&response.text())?;
        all.extend(page.items);
        if !page.has_more {
            break;
        }
    }
    Ok(all)
}
