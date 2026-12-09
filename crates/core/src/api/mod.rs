//! Catalog metadata (Bangumi.tv) and BT resource aggregation (AnimeGarden).
//!
//! Everything here is pure functions over strings and domain models; the app
//! executes the HTTP requests via NSH's `fetch` so `bango-core` stays free of
//! transport and UI dependencies.

mod bgm;
mod garden;

use std::fmt;

pub use bgm::{
    BangumiSearchPage, calendar_url, detail_url, parse_calendar, parse_detail, parse_search,
    search_request_body, search_url, thumbnail_url,
};
pub use garden::{
    GARDEN_PAGE_SIZE, ResourcePage, episodes_for_group, format_byte_size, group_episodes_by_fansub,
    parse_resources_page, subject_resources_url, title_resources_url,
};

/// Bangumi.tv API root.
pub const BGM_BASE_URL: &str = "https://api.bgm.tv";

/// AnimeGarden API root.
pub const GARDEN_BASE_URL: &str = "https://api.animes.garden";

/// User-Agent sent to Bangumi.tv API requests, as required by its API guidelines.
pub const BGM_USER_AGENT: &str = concat!(
    "Bango/",
    env!("CARGO_PKG_VERSION"),
    " (https://github.com/TY0909/Bango)"
);

/// Percent-encodes one query parameter value.
pub(crate) fn encode_query(value: &str) -> String {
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
