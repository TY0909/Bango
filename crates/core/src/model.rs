//! The domain model: bangumi, subtitle groups and releases, with no UI or
//! transport types.
//!
//! Every type here is plain data. The app turns it into interface text
//! (`SharedString`) at the rendering boundary, so nothing in this crate
//! depends on NSH.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::season::Season;

/// The identifier of a bangumi (`bangumiId`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct BangumiId(u32);

impl BangumiId {
    /// Wraps a numeric bangumi id.
    pub const fn new(value: u32) -> Self {
        Self(value)
    }

    /// The numeric id used in catalog URLs.
    pub const fn get(self) -> u32 {
        self.0
    }
}

impl fmt::Display for BangumiId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// The identifier of a subtitle group (`subgroupId`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SubgroupId(u32);

impl SubgroupId {
    /// Wraps a numeric subtitle-group id.
    pub const fn new(value: u32) -> Self {
        Self(value)
    }

    /// The numeric id used in catalog URLs.
    pub const fn get(self) -> u32 {
        self.0
    }
}

impl fmt::Display for SubgroupId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// What kind of work a bangumi is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BangumiKind {
    /// A TV series.
    #[default]
    Tv,
    /// A theatrical film.
    Movie,
    /// An original video animation.
    Ova,
    /// A web-only series.
    Web,
}

impl BangumiKind {
    /// Reads a catalog type label (`"TV"`, `"剧场版"`, …); unknown labels are
    /// TV, which is what the listing shows by default.
    pub fn from_label(label: &str) -> Self {
        match label.trim() {
            "剧场版" | "电影" | "MOVIE" | "Movie" => Self::Movie,
            "OVA" | "OAD" => Self::Ova,
            "WEB" | "Web" => Self::Web,
            _ => Self::Tv,
        }
    }

    /// The label the interface shows.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Tv => "TV",
            Self::Movie => "剧场版",
            Self::Ova => "OVA",
            Self::Web => "WEB",
        }
    }
}

/// A day of the week a bangumi broadcasts on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Weekday {
    /// Monday.
    Mon,
    /// Tuesday.
    Tue,
    /// Wednesday.
    Wed,
    /// Thursday.
    Thu,
    /// Friday.
    Fri,
    /// Saturday.
    Sat,
    /// Sunday.
    Sun,
}

impl Weekday {
    /// All seven, in the order a week runs.
    pub const ALL: [Self; 7] = [
        Self::Mon,
        Self::Tue,
        Self::Wed,
        Self::Thu,
        Self::Fri,
        Self::Sat,
        Self::Sun,
    ];

    /// Today's weekday in the user's local timezone.
    pub fn today() -> Self {
        use chrono::Datelike;
        let num = chrono::Local::now().weekday().number_from_monday() as u8;
        Self::from_number(num).unwrap_or(Self::Mon)
    }

    /// The 1-based weekday number (`1` = Monday .. `7` = Sunday).
    pub const fn number(self) -> u8 {
        match self {
            Self::Mon => 1,
            Self::Tue => 2,
            Self::Wed => 3,
            Self::Thu => 4,
            Self::Fri => 5,
            Self::Sat => 6,
            Self::Sun => 7,
        }
    }

    /// Reads a 1-based weekday number (`1` = Monday .. `7` = Sunday).
    pub const fn from_number(day: u8) -> Option<Self> {
        match day {
            1 => Some(Self::Mon),
            2 => Some(Self::Tue),
            3 => Some(Self::Wed),
            4 => Some(Self::Thu),
            5 => Some(Self::Fri),
            6 => Some(Self::Sat),
            7 => Some(Self::Sun),
            _ => None,
        }
    }

    /// Stable tab key (`mon`..`sun`).
    pub const fn key(self) -> &'static str {
        match self {
            Self::Mon => "mon",
            Self::Tue => "tue",
            Self::Wed => "wed",
            Self::Thu => "thu",
            Self::Fri => "fri",
            Self::Sat => "sat",
            Self::Sun => "sun",
        }
    }

    /// Parses a tab key (`mon`..`sun`).
    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "mon" => Some(Self::Mon),
            "tue" => Some(Self::Tue),
            "wed" => Some(Self::Wed),
            "thu" => Some(Self::Thu),
            "fri" => Some(Self::Fri),
            "sat" => Some(Self::Sat),
            "sun" => Some(Self::Sun),
            _ => None,
        }
    }

    /// Compact Chinese tab label (`周一`..`周日`).
    pub const fn short_label(self) -> &'static str {
        match self {
            Self::Mon => "周一",
            Self::Tue => "周二",
            Self::Wed => "周三",
            Self::Thu => "周四",
            Self::Fri => "周五",
            Self::Sat => "周六",
            Self::Sun => "周日",
        }
    }

    /// The next day in the week (`Sun` wraps to `Mon`).
    pub const fn next(self) -> Self {
        match self {
            Self::Mon => Self::Tue,
            Self::Tue => Self::Wed,
            Self::Wed => Self::Thu,
            Self::Thu => Self::Fri,
            Self::Fri => Self::Sat,
            Self::Sat => Self::Sun,
            Self::Sun => Self::Mon,
        }
    }

    /// Reads a weekday label (`星期一` / `周一` / `每周一`), or `None` for another word.
    pub fn from_label(label: &str) -> Option<Self> {
        match label.trim() {
            "星期一" | "周一" | "每周一" => Some(Self::Mon),
            "星期二" | "周二" | "每周二" => Some(Self::Tue),
            "星期三" | "周三" | "每周三" => Some(Self::Wed),
            "星期四" | "周四" | "每周四" => Some(Self::Thu),
            "星期五" | "周五" | "每周五" => Some(Self::Fri),
            "星期六" | "周六" | "每周六" => Some(Self::Sat),
            "星期日" | "星期天" | "周日" | "周天" | "每周日" => Some(Self::Sun),
            _ => None,
        }
    }

    /// The label the interface shows.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Mon => "星期一",
            Self::Tue => "星期二",
            Self::Wed => "星期三",
            Self::Thu => "星期四",
            Self::Fri => "星期五",
            Self::Sat => "星期六",
            Self::Sun => "星期日",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weekday_roundtrips_keys_numbers_and_today() {
        for day in Weekday::ALL {
            assert_eq!(Weekday::from_number(day.number()), Some(day));
            assert_eq!(Weekday::from_key(day.key()), Some(day));
            assert!(!day.short_label().is_empty());
        }
        assert_eq!(Weekday::Sun.next(), Weekday::Mon);
        let today = Weekday::today();
        assert!(Weekday::ALL.contains(&today));
    }
}

/// One episode of a subtitle group's release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Episode {
    /// The release title, as the subtitle group wrote it.
    pub title: String,
    /// The magnet link, when the listing carries one.
    pub magnet: Option<String>,
    /// The torrent file's URL, when it carries one instead.
    pub torrent: Option<String>,
    /// The release's size as the listing prints it (`7.6GB`).
    pub size: Option<String>,
    /// The publish timestamp (`2026-11-21T18:08:27`), when available.
    pub published_at: Option<String>,
    /// The bangumi this release belongs to, when the API links one.
    pub bangumi_id: Option<BangumiId>,
    /// The subtitle group's id, when tagged by the resource source.
    pub fansub_id: Option<SubgroupId>,
    /// The subtitle group's display name, when tagged by the resource source.
    pub fansub_name: Option<String>,
}

/// A subtitle group releasing one bangumi.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubtitleGroup {
    /// The group's numeric id.
    pub id: SubgroupId,
    /// The group's display name.
    pub name: String,
    /// How many episodes it released.
    pub episode_count: u32,
    /// When it last published one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latest_published_at: Option<String>,
}

/// A bangumi with what its listing and detail carry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bangumi {
    /// The bangumi's numeric id.
    pub id: BangumiId,
    /// The display title (Chinese when available, else original).
    pub title: String,
    /// The original title when it differs from `title`, used as a search
    /// fallback for older works without a subject link.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub original_title: Option<String>,
    /// TV, film, OVA or web.
    pub kind: BangumiKind,
    /// A cover image URL, when the listing carries one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover_url: Option<String>,
    /// The day of the week it airs, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub broadcast_day: Option<Weekday>,
    /// When its first episode aired (`2026-10-04T00:00:00`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_date: Option<String>,
    /// When the catalog last saw an episode for it
    /// (`2026-11-21T18:08:27.109`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<String>,
    /// The synopsis, in the detail response only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// The seasons it belongs to.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub seasons: Vec<Season>,
    /// The groups releasing it, in the detail response only.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<SubtitleGroup>,
}
