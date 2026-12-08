//! Bango's framework-independent core.
//!
//! This crate never depends on NSH: the domain model, the catalog API shapes
//! and their mapping, and the storage and torrent rules live here,
//! so `bango-core` stays clean and decoupled from any UI framework.

pub mod api;
pub mod download;
pub mod model;
pub mod release;
pub mod search;
pub mod season;
pub mod settings;
pub mod subscriptions;

pub use api::ApiError;
pub use download::{TaskState, TaskView};
pub use model::{Bangumi, BangumiId, BangumiKind, Episode, SubgroupId, SubtitleGroup, Weekday};
pub use search::{SearchBangumi, bangumi_of, merge_episodes};
pub use season::{Season, SeasonName};
pub use settings::{
    AppearanceMode, AutoDownloadPrefs, FormatPref, LanguagePref, ResolutionPref, Settings,
};
pub use subscriptions::{AutoDownloadMode, Subscription, Subscriptions};
