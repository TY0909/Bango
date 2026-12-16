//! Catalog API client encapsulating transport, redirect origin tracking, and
//! cover URL resolution so UI layers deal only in domain types.

use bango_core::{
    ApiError, Bangumi, BangumiId, CatalogEntry, Episode, Season, SubgroupId, Subscription, api,
    merge_episodes,
};
use nsh_core::platform::HttpRequest;
use nsh_core::prelude::*;
use nsh_core::storage::Storage;

const CATALOG_ORIGIN_KEY: &str = "catalog.origin";
const BROKEN_CATALOG_ORIGIN_KEY: &str = "catalog.origin.broken";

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

/// Per-app catalog data-source client that executes domain requests and tracks
/// any cross-origin redirect (e.g. domestic vs. international mirror) without
/// leaking source URLs or origins into screens or state slices.
#[derive(Clone, Copy)]
pub struct CatalogClient {
    origin: Signal<&'static str>,
}

impl Default for CatalogClient {
    fn default() -> Self {
        Self::new()
    }
}

impl CatalogClient {
    /// Creates a catalog client rooted at the last persisted Mikan origin
    /// (falling back to [`api::BASE_URL`]), archiving unreadable storage values.
    pub fn new() -> Self {
        Self {
            origin: signal(load_origin()),
        }
    }

    /// Resolves a domain cover URL into a displayable thumbnail URL using the
    /// currently observed media origin.
    pub fn cover_url(self, raw: &str) -> String {
        api::thumbnail_url_for_origin(raw, self.origin.get())
    }

    async fn send_text(self, request: HttpRequest) -> Result<String, ApiError> {
        let response = fetch(request).await.map_err(ApiError::Network)?;
        if !response.ok() {
            return Err(ApiError::Status(response.status()));
        }
        if let Some(observed) = api::origin_from_url(&response.head.url)
            && self.origin.get_untracked() != observed
        {
            self.origin.set(observed);
            if let Ok(encoded) = api::encode_origin(observed) {
                let _ = Storage::set_item(CATALOG_ORIGIN_KEY, encoded);
            }
        }
        Ok(response.text())
    }

    /// Current season's home listing.
    pub async fn home(self) -> Result<Vec<Bangumi>, ApiError> {
        let body = self.send_text(json_get(api::home_url())).await?;
        api::parse_home(&body)
    }

    /// One bangumi's metadata and subtitle groups.
    pub async fn detail(self, id: BangumiId) -> Result<Bangumi, ApiError> {
        let body = self.send_text(json_get(api::detail_url(id))).await?;
        api::parse_detail(&body)
    }

    /// One page of episodes for a bangumi, optionally filtered to one subtitle group.
    pub async fn episodes(
        self,
        id: BangumiId,
        page: usize,
        group: Option<SubgroupId>,
    ) -> Result<api::EpisodePage, ApiError> {
        let url = api::episodes_url(id, page, api::EPISODES_PAGE_SIZE, group);
        let body = self.send_text(json_get(url)).await?;
        let mut page = api::parse_episodes_page(&body)?;
        let active_origin = self.origin.get_untracked();
        for episode in &mut page.items {
            if let Some(torrent) = episode.torrent.as_mut() {
                *torrent = api::absolute_url_for_origin(torrent, active_origin);
            }
        }
        Ok(page)
    }

    /// Fetches recent releases for one subscribed `(bangumi, subtitle_group)` pair.
    pub async fn subscription_episodes(
        self,
        subscription: &Subscription,
    ) -> Result<Vec<Episode>, ApiError> {
        let page = self
            .episodes(subscription.bangumi_id, 1, Some(subscription.group_id))
            .await?;
        let mut deduped = Vec::with_capacity(page.items.len());
        merge_episodes(&mut deduped, page.items);
        Ok(deduped)
    }

    /// Fetches one historical/missed season's catalog entries for cross-season backfill.
    pub async fn season_entries(self, season: Season) -> Result<Vec<CatalogEntry>, ApiError> {
        let body = self
            .send_text(html_get(api::season_html_url(season)))
            .await?;
        Ok(api::parse_season_cover_flow(&body, season))
    }
}

fn load_origin() -> &'static str {
    let Some(raw) = Storage::get_item(CATALOG_ORIGIN_KEY) else {
        return api::BASE_URL;
    };
    match api::decode_origin(&raw) {
        Ok(origin) => origin,
        Err(_) => {
            let _ = Storage::set_item(BROKEN_CATALOG_ORIGIN_KEY, raw);
            api::BASE_URL
        }
    }
}
