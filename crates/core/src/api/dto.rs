//! The wire shapes of Mikan Project's `/api/v1` responses.
//!
//! Only what the app reads is described; unknown fields are ignored, and
//! every optional field has a default so a missing one is not an error.

use serde::Deserialize;

/// A list response's envelope (`{ "items": [...] }`), used by both the home
/// bangumi listing and the episode endpoints.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Page<T> {
    pub(super) items: Vec<T>,
    #[serde(default)]
    pub(super) has_more: Option<bool>,
}

/// One bangumi of the home listing, and the detail response's fields.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct BangumiDto {
    pub(super) id: u32,
    #[serde(default)]
    pub(super) title: String,
    #[serde(default)]
    pub(super) title_original: Option<String>,
    #[serde(rename = "type", default)]
    pub(super) kind: Option<String>,
    #[serde(default)]
    pub(super) cover_url: Option<String>,
    #[serde(default)]
    pub(super) day_of_week: Option<String>,
    #[serde(default)]
    pub(super) start_date: Option<String>,
    #[serde(default)]
    pub(super) updated_at: Option<String>,
    #[serde(default)]
    pub(super) description: Option<String>,
    #[serde(default)]
    pub(super) seasons: Vec<SeasonDto>,
    #[serde(default)]
    pub(super) subtitle_groups: Vec<SubtitleGroupDto>,
}

/// One season entry on the wire (`{ "year": 2026, "season": "秋" }`).
#[derive(Debug, Deserialize)]
pub(super) struct SeasonDto {
    pub(super) year: i32,
    #[serde(default)]
    pub(super) season: String,
}

/// One subtitle group in a detail response.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct SubtitleGroupDto {
    pub(super) id: u32,
    #[serde(default)]
    pub(super) name: String,
    #[serde(default)]
    pub(super) episode_count: u32,
    #[serde(default)]
    pub(super) latest_published_at: Option<String>,
}

/// One release row of an episode response.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct EpisodeDto {
    #[serde(default)]
    pub(super) title: String,
    #[serde(default)]
    pub(super) hash: Option<String>,
    #[serde(default)]
    pub(super) magnet_url: Option<String>,
    #[serde(default)]
    pub(super) torrent_url: Option<String>,
    #[serde(default)]
    pub(super) size: Option<String>,
    #[serde(default)]
    pub(super) published_at: Option<String>,
    #[serde(default)]
    pub(super) bangumi_id: Option<u32>,
    #[serde(default)]
    pub(super) subtitle_group_id: Option<u32>,
    #[serde(default)]
    pub(super) subtitle_group_name: Option<String>,
}
