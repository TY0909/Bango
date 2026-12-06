//! Default catalog `/api/v1`: the URLs, the wire shapes and their mapping.
//!
//! Everything here is a pure function over strings; the app performs the
//! requests with NSH's `fetch`, so this crate stays free of transport,
//! runtime and UI types.

mod dto;
mod mapper;

use std::fmt;

use crate::model::{BangumiId, SubgroupId};

pub use mapper::{
    EpisodePage, absolute_url, parse_detail, parse_episodes, parse_episodes_page, parse_home,
    thumbnail_url,
};

/// Default upstream catalog API root. Isolated here so the data source can
/// be replaced without touching the domain model or UI.
pub const BASE_URL: &str = "https://mikanani.me";

/// The current season's home listing; the API answers with the season in
/// progress when no year and season are given.
pub fn home_url() -> String {
    format!("{BASE_URL}/api/v1/bangumi")
}

/// One bangumi's detail.
pub fn detail_url(id: BangumiId) -> String {
    format!("{BASE_URL}/api/v1/bangumi/{}", id.get())
}

/// One page of search results.
pub fn search_url(query: &str, page: usize, page_size: usize) -> String {
    format!(
        "{BASE_URL}/api/v1/search?q={}&page={page}&pageSize={page_size}",
        encode_query(query)
    )
}

/// One page of a bangumi's episodes, optionally filtered to a group.
pub fn episodes_url(
    id: BangumiId,
    page: usize,
    page_size: usize,
    group: Option<SubgroupId>,
) -> String {
    let mut url = format!(
        "{BASE_URL}/api/v1/bangumi/{}/episodes?page={page}&pageSize={page_size}",
        id.get()
    );
    if let Some(group) = group {
        url.push_str(&format!("&subtitleGroupId={}", group.get()));
    }
    url
}

/// Percent-encodes one query value, as the API's examples do.
fn encode_query(value: &str) -> String {
    let mut encoded = String::new();
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                encoded.push(byte as char)
            }
            _ => encoded.push_str(&format!("%{byte:02X}")),
        }
    }
    encoded
}

/// Why a request produced no value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApiError {
    /// The server answered with a status the app does not treat as success.
    Status(u16),
    /// The request never completed: offline, DNS, a broken connection.
    Network(String),
    /// The response was not the JSON the app expected.
    Decode(String),
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Status(status) => write!(f, "数据源返回了错误({status})"),
            Self::Network(reason) => write!(f, "网络请求失败:{reason}"),
            Self::Decode(reason) => write!(f, "数据源响应无法解析:{reason}"),
        }
    }
}

impl std::error::Error for ApiError {}
