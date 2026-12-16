//! Mikan Project (`https://mikanime.tv`) catalog endpoints, wire DTOs, and
//! pure domain mappers.
//!
//! Everything here is pure functions over strings and domain models; the app
//! executes HTTP requests via NSH's `fetch` so `bango-core` stays free of
//! transport and UI dependencies.

mod dto;
mod mapper;
mod season_html;

use std::fmt;

use crate::{
    model::{BangumiId, SubgroupId},
    season::Season,
};

pub use mapper::{EpisodePage, parse_detail, parse_episodes, parse_episodes_page, parse_home};
pub use season_html::parse_season_cover_flow;

/// Mikan Project domestic API and web root.
pub const BASE_URL: &str = "https://mikanime.tv";

/// Mikan Project international origin, reached directly from overseas IPs
/// when `mikanime.tv` redirects across origins.
pub const MIRROR_BASE_URL: &str = "https://mikanani.me";

/// Schema version of the persisted `catalog.origin` document.
pub const ORIGIN_VERSION: u32 = 1;

/// Default page size requested from `/api/v1/bangumi/{id}/episodes`.
pub const EPISODES_PAGE_SIZE: usize = 50;

/// The current season's home listing (`GET /api/v1/bangumi`).
pub fn home_url() -> String {
    format!("{BASE_URL}/api/v1/bangumi")
}

/// One bangumi's metadata and subtitle groups (`GET /api/v1/bangumi/{id}`).
pub fn detail_url(id: BangumiId) -> String {
    format!("{BASE_URL}/api/v1/bangumi/{}", id.get())
}

/// One page of a bangumi's episodes, optionally filtered to a subtitle group.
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

/// Mikan seasonal cover-flow HTML endpoint used to backfill missed seasons.
pub fn season_html_url(season: Season) -> String {
    format!(
        "{BASE_URL}/Home/BangumiCoverFlowByDayOfWeek?year={}&seasonStr={}",
        season.year(),
        encode_query(season.name().short_label())
    )
}

/// Detects which Mikan origin a resolved URL points to (`mikanime.tv` in
/// China or `mikanani.me` overseas).
pub fn origin_from_url(url: &str) -> Option<&'static str> {
    let trimmed = url.trim();
    let lower = trimmed.to_ascii_lowercase();
    for (origin, canonical) in [
        ("https://mikanani.me", MIRROR_BASE_URL),
        ("http://mikanani.me", MIRROR_BASE_URL),
        ("https://mikanime.tv", BASE_URL),
        ("http://mikanime.tv", BASE_URL),
    ] {
        if let Some(rest) = lower.strip_prefix(origin)
            && (rest.is_empty() || rest.starts_with('/') || rest.starts_with('?'))
        {
            return Some(canonical);
        }
    }
    None
}

#[derive(serde::Serialize, serde::Deserialize)]
struct OriginDoc<'a> {
    #[serde(default)]
    version: u32,
    origin: &'a str,
}

#[derive(serde::Deserialize)]
struct OwnedOriginDoc {
    #[serde(default)]
    version: u32,
    origin: String,
}

/// Encodes the active Mikan origin into a versioned JSON document.
pub fn encode_origin(origin: &str) -> Result<String, serde_json::Error> {
    serde_json::to_string(&OriginDoc {
        version: ORIGIN_VERSION,
        origin,
    })
}

/// Decodes a persisted Mikan origin document, rejecting mismatched versions
/// or unknown origins so invalid values are quarantined safely.
pub fn decode_origin(json: &str) -> Result<&'static str, serde_json::Error> {
    let doc: OwnedOriginDoc = serde_json::from_str(json)?;
    if doc.version != ORIGIN_VERSION {
        return Err(serde::de::Error::custom(format!(
            "catalog origin from version {} (this app reads version {ORIGIN_VERSION})",
            doc.version
        )));
    }
    origin_from_url(&doc.origin)
        .ok_or_else(|| serde::de::Error::custom("unrecognized Mikan origin"))
}

/// Joins a catalog path (`/images/a.jpg`) to [`BASE_URL`] and rewrites legacy
/// `mikanani.me` or plaintext `http://mikanime.tv` URLs to `https://mikanime.tv`.
pub fn absolute_url(path: &str) -> String {
    absolute_url_for_origin(path, BASE_URL)
}

/// Joins a catalog path (`/images/a.jpg`) to `origin` and rewrites any
/// `mikanime.tv` / `mikanani.me` origin to `origin` while preserving path case.
pub fn absolute_url_for_origin(path: &str, origin: &str) -> String {
    let origin = origin.trim_end_matches('/');
    let trimmed = path.trim();
    if let Some(rest) = strip_mikan_origin(trimmed) {
        return if rest.is_empty() {
            origin.to_owned()
        } else if rest.starts_with('/') {
            format!("{origin}{rest}")
        } else {
            format!("{origin}/{rest}")
        };
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("https://") || lower.starts_with("http://") {
        trimmed.to_owned()
    } else if lower.starts_with("//") {
        format!("https:{trimmed}")
    } else if trimmed.starts_with('/') {
        format!("{origin}{trimmed}")
    } else if trimmed.is_empty() {
        String::new()
    } else {
        format!("{origin}/{trimmed}")
    }
}

/// Extracts a clean relative `/images/...` path for compact local storage.
pub fn relative_cover_path(url: &str) -> Option<String> {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return None;
    }
    let without_query = trimmed.split_once('?').map_or(trimmed, |(b, _)| b).trim();
    if without_query.is_empty() {
        return None;
    }
    if let Some(rest) = strip_mikan_origin(without_query) {
        if rest.is_empty() {
            return None;
        }
        return Some(if rest.starts_with('/') {
            rest.to_owned()
        } else {
            format!("/{rest}")
        });
    }
    Some(without_query.to_owned())
}

/// Rewrites a Mikan cover image URL into its lightweight portrait WebP
/// thumbnail (`400×560`), leaving third-party URLs unchanged.
pub fn thumbnail_url(url: &str) -> String {
    thumbnail_url_for_origin(url, BASE_URL)
}

/// Rewrites a Mikan cover image URL against `origin` into its lightweight
/// portrait WebP thumbnail (`400×560`), preserving path case.
pub fn thumbnail_url_for_origin(url: &str, origin: &str) -> String {
    let origin = origin.trim_end_matches('/');
    let normalized = absolute_url_for_origin(url, origin);
    if normalized.is_empty() {
        return String::new();
    }
    let base = normalized
        .split_once('?')
        .map_or(normalized.as_str(), |(b, _)| b);
    if let Some(rest) = strip_mikan_origin(base)
        && rest.starts_with("/images/")
    {
        format!("{origin}{rest}?format=webp&width=400&height=560")
    } else {
        normalized
    }
}

fn strip_mikan_origin(url: &str) -> Option<&str> {
    let lower = url.to_ascii_lowercase();
    for origin in [
        "https://mikanime.tv",
        "http://mikanime.tv",
        "https://mikanani.me",
        "http://mikanani.me",
    ] {
        if let Some(rest) = lower.strip_prefix(origin)
            && (rest.is_empty() || rest.starts_with('/'))
        {
            return Some(&url[origin.len()..]);
        }
    }
    None
}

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
    /// The response was not the JSON or HTML the app expected.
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_and_decodes_persisted_origin() {
        let domestic = encode_origin(BASE_URL).expect("encodes domestic");
        assert_eq!(decode_origin(&domestic).expect("decodes"), BASE_URL);

        let mirror = encode_origin(MIRROR_BASE_URL).expect("encodes mirror");
        assert_eq!(decode_origin(&mirror).expect("decodes"), MIRROR_BASE_URL);

        assert!(decode_origin(r#"{"version":99,"origin":"https://mikanani.me"}"#).is_err());
        assert!(decode_origin(r#"{"version":1,"origin":"https://evil.example"}"#).is_err());
    }
}
