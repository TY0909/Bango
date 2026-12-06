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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BangumiKind {
    /// A TV series.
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
            "剧场版" | "MOVIE" | "Movie" => Self::Movie,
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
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

    /// Reads a weekday label (`星期一`), or `None` for another word.
    pub fn from_label(label: &str) -> Option<Self> {
        match label {
            "星期一" => Some(Self::Mon),
            "星期二" => Some(Self::Tue),
            "星期三" => Some(Self::Wed),
            "星期四" => Some(Self::Thu),
            "星期五" => Some(Self::Fri),
            "星期六" => Some(Self::Sat),
            "星期日" | "星期天" => Some(Self::Sun),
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
    /// The bangumi's title as the search response carries it.
    pub bangumi_title: Option<String>,
}

/// A subtitle group releasing one bangumi.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubtitleGroup {
    /// The group's numeric id.
    pub id: SubgroupId,
    /// The group's display name.
    pub name: String,
    /// How many episodes it released.
    pub episode_count: u32,
    /// When it last published one.
    pub latest_published_at: Option<String>,
}

/// A bangumi with what its listing and detail carry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bangumi {
    /// The bangumi's numeric id.
    pub id: BangumiId,
    /// The display title.
    pub title: String,
    /// TV, film, OVA or web.
    pub kind: BangumiKind,
    /// A cover image URL, when the listing carries one.
    pub cover_url: Option<String>,
    /// The day of the week it airs, when known.
    pub broadcast_day: Option<Weekday>,
    /// When its first episode aired (`2026-10-04T00:00:00`).
    pub start_date: Option<String>,
    /// When the catalog last saw an episode for it
    /// (`2026-11-21T18:08:27.109`).
    pub updated_at: Option<String>,
    /// The synopsis, in the detail response only.
    pub description: Option<String>,
    /// The seasons it belongs to.
    pub seasons: Vec<Season>,
    /// The groups releasing it, in the detail response only.
    pub groups: Vec<SubtitleGroup>,
}
