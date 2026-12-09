//! What the user subscribed to, and how it is kept.
//!
//! One subscription is one subtitle group of one bangumi. The set is
//! stored as one JSON document under one storage key, so a read is one
//! lookup and a write one value; its version lets a later format change
//! migrate instead of guessing.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::{
    download::subscription_folder_name,
    model::{BangumiId, Episode, SubgroupId},
    release::{ReleaseLanguage, parse_release},
    settings::{AutoDownloadPrefs, FormatPref, LanguagePref, ResolutionPref},
};

/// The version of the document [`encode`] writes.
pub const VERSION: u32 = 2;

/// How a subscription decides which new episodes to download automatically.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AutoDownloadMode {
    /// Follow the global automatic-download switch and quality/subtitle preferences.
    #[default]
    Inherit,
    /// Use this subscription's own include/exclude keyword rules (highest priority).
    Custom,
    /// Never automatically download for this subscription, even when global is on.
    Disabled,
}

impl AutoDownloadMode {
    /// Every mode in display order.
    pub const ALL: [Self; 3] = [Self::Inherit, Self::Custom, Self::Disabled];

    /// Stable tab id.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Inherit => "inherit",
            Self::Custom => "custom",
            Self::Disabled => "disabled",
        }
    }

    /// Display label in the UI.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Inherit => "跟随全局",
            Self::Custom => "自定义",
            Self::Disabled => "关闭",
        }
    }

    /// Parses a tab id back into an [`AutoDownloadMode`].
    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "inherit" => Some(Self::Inherit),
            "custom" => Some(Self::Custom),
            "disabled" => Some(Self::Disabled),
            _ => None,
        }
    }
}

/// One subtitle group of one bangumi.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Subscription {
    /// The bangumi.
    pub bangumi_id: BangumiId,
    /// Its title, kept so the subscriptions page needn't fetch it again.
    pub bangumi_title: String,
    /// Its original title when distinct, used for fallback title search on
    /// older works without a Bangumi subject link in AnimeGarden.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub original_title: Option<String>,
    /// Its cover, when the listing had one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover_url: Option<String>,
    /// The subtitle group.
    pub group_id: SubgroupId,
    /// The group's name, for the same reason.
    pub group_name: String,
    /// Legacy boolean kept for backward-compatible serialization (`true` when `Custom`).
    #[serde(default)]
    pub auto_download: bool,
    /// Override mode (`None` on legacy documents: `true` maps to `Custom`, `false` to `Inherit`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_download_mode: Option<AutoDownloadMode>,
    /// Words a release title must contain to be downloaded automatically.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub auto_download_include: String,
    /// Words a release title must not contain to be downloaded
    /// automatically.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub auto_download_exclude: String,
    /// The newest episode already seen by automatic downloading; `None`
    /// until its first check establishes the baseline.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_since: Option<String>,
}

impl Subscription {
    /// A subscription to `group_name` of `bangumi_title`, inheriting global
    /// automatic-download preferences by default.
    pub fn new(
        bangumi_id: BangumiId,
        bangumi_title: impl Into<String>,
        cover_url: Option<String>,
        group_id: SubgroupId,
        group_name: impl Into<String>,
    ) -> Self {
        Self {
            bangumi_id,
            bangumi_title: bangumi_title.into(),
            original_title: None,
            cover_url,
            group_id,
            group_name: group_name.into(),
            auto_download: false,
            auto_download_mode: Some(AutoDownloadMode::Inherit),
            auto_download_include: String::new(),
            auto_download_exclude: String::new(),
            auto_since: None,
        }
    }

    /// Attaches the bangumi's original title for AnimeGarden fallback queries.
    pub fn with_original_title(mut self, original_title: Option<String>) -> Self {
        self.original_title = original_title;
        self
    }

    /// Resolves the effective override mode, migrating legacy documents without
    /// `auto_download_mode` cleanly (`auto_download == true` → `Custom`, `false` → `Inherit`).
    pub fn effective_mode(&self) -> AutoDownloadMode {
        match self.auto_download_mode {
            Some(mode) => mode,
            None if self.auto_download => AutoDownloadMode::Custom,
            None => AutoDownloadMode::Inherit,
        }
    }

    /// Whether automatic downloading is active for this subscription under `global`.
    pub fn is_auto_active(&self, global: &AutoDownloadPrefs) -> bool {
        match self.effective_mode() {
            AutoDownloadMode::Custom => true,
            AutoDownloadMode::Disabled => false,
            AutoDownloadMode::Inherit => global.enabled,
        }
    }

    /// Whether a release titled `title` matches this subscription's custom
    /// rules (legacy helper when using custom mode).
    pub fn wants(&self, title: &str) -> bool {
        if self.effective_mode() != AutoDownloadMode::Custom {
            return false;
        }
        matches_rules(
            title,
            &self.auto_download_include,
            &self.auto_download_exclude,
        )
    }

    /// The folder this subscription's downloads go into, under the app's
    /// download directory.
    pub fn folder_name(&self) -> String {
        subscription_folder_name(&self.bangumi_title, &self.group_name)
    }
}

/// Whether `title` matches the given `include` and `exclude` rule strings.
/// Every included word must appear, and no excluded word may (case-insensitive).
pub fn matches_rules(title: &str, include: &str, exclude: &str) -> bool {
    let title = title.to_lowercase();
    let words = |value: &str| {
        value
            .split(|c: char| c == ',' || c == '，' || c == ';' || c == '；' || c.is_whitespace())
            .map(str::trim)
            .filter(|word| !word.is_empty())
            .map(str::to_lowercase)
            .collect::<Vec<_>>()
    };
    let include = words(include);
    if !include.is_empty() && !include.iter().all(|word| title.contains(word)) {
        return false;
    }
    let exclude = words(exclude);
    !exclude.iter().any(|word| title.contains(word))
}

/// Scores a release title against global `prefs`.
///
/// Returns `None` when the title explicitly conflicts with a preference (for
/// instance, `繁体` when `Simplified` is chosen, or `720p` when `1080p` is
/// chosen). Releases missing a tag receive `0` for that dimension so groups
/// that omit language/resolution markers are not silently dropped when no better
/// tagged release exists for the same episode.
pub fn score_global_prefs(title: &str, prefs: &AutoDownloadPrefs) -> Option<i32> {
    let parsed = parse_release(title);
    let mut score = 0;

    if prefs.language != LanguagePref::Any
        && parsed.language_kind == Some(ReleaseLanguage::NoChinese)
    {
        return None;
    }

    score += match (prefs.language, parsed.language_kind) {
        (LanguagePref::Any, _) => 0,
        (
            LanguagePref::Simplified,
            Some(ReleaseLanguage::Simplified | ReleaseLanguage::SimplifiedJapanese),
        ) => 32,
        (LanguagePref::Simplified, Some(ReleaseLanguage::BothChinese)) => 28,
        (LanguagePref::Simplified, None) => 0,
        (
            LanguagePref::Simplified,
            Some(
                ReleaseLanguage::Traditional
                | ReleaseLanguage::TraditionalJapanese
                | ReleaseLanguage::NoChinese,
            ),
        ) => return None,
        (LanguagePref::SimplifiedJapanese, Some(ReleaseLanguage::SimplifiedJapanese)) => 35,
        (
            LanguagePref::SimplifiedJapanese,
            Some(ReleaseLanguage::Simplified | ReleaseLanguage::BothChinese),
        ) => 20,
        (LanguagePref::SimplifiedJapanese, None) => 0,
        (
            LanguagePref::SimplifiedJapanese,
            Some(
                ReleaseLanguage::Traditional
                | ReleaseLanguage::TraditionalJapanese
                | ReleaseLanguage::NoChinese,
            ),
        ) => return None,
        (
            LanguagePref::Traditional,
            Some(ReleaseLanguage::Traditional | ReleaseLanguage::TraditionalJapanese),
        ) => 32,
        (LanguagePref::Traditional, Some(ReleaseLanguage::BothChinese)) => 28,
        (LanguagePref::Traditional, None) => 0,
        (
            LanguagePref::Traditional,
            Some(
                ReleaseLanguage::Simplified
                | ReleaseLanguage::SimplifiedJapanese
                | ReleaseLanguage::NoChinese,
            ),
        ) => return None,
    };

    score += match (prefs.resolution, parsed.resolution) {
        (ResolutionPref::Any, _) => 0,
        (ResolutionPref::P1080, Some("1080p")) => 20,
        (ResolutionPref::P2160, Some("2160p" | "4320p")) => 20,
        (ResolutionPref::P720, Some("720p")) => 20,
        (_, None) => 0,
        (_, Some(_)) => return None,
    };

    score += match (prefs.format, parsed.format) {
        (FormatPref::Any, _) => 0,
        (FormatPref::Mp4, Some("MP4")) => 10,
        (FormatPref::Mkv, Some("MKV")) => 10,
        (_, None) => 0,
        (_, Some(_)) => return None,
    };

    Some(score)
}

/// Selects episodes to download under `mode`, keeping at most one best-scoring
/// release per parsed episode label so dual-format/multi-resolution feeds never
/// queue duplicate copies of the same episode.
pub fn select_episodes_for_auto<'a>(
    episodes: &'a [Episode],
    mode: AutoDownloadMode,
    include: &str,
    exclude: &str,
    global: &AutoDownloadPrefs,
) -> Vec<&'a Episode> {
    if mode == AutoDownloadMode::Disabled {
        return Vec::new();
    }

    struct Candidate<'a> {
        index: usize,
        episode: &'a Episode,
        label: Option<String>,
        score: i32,
    }

    let mut candidates = Vec::new();
    for (index, episode) in episodes.iter().enumerate() {
        let score = match mode {
            AutoDownloadMode::Custom => {
                if matches_rules(&episode.title, include, exclude) {
                    Some(0)
                } else {
                    None
                }
            }
            AutoDownloadMode::Inherit => score_global_prefs(&episode.title, global),
            AutoDownloadMode::Disabled => None,
        };
        let Some(score) = score else {
            continue;
        };
        let label = parse_release(&episode.title).episode;
        candidates.push(Candidate {
            index,
            episode,
            label,
            score,
        });
    }

    // Track the best candidate index per episode label (score desc, published_at desc, index asc).
    let mut best_by_label: HashMap<String, (i32, &str, usize)> = HashMap::new();
    for candidate in &candidates {
        let Some(label) = candidate.label.as_ref() else {
            continue;
        };
        let published = candidate.episode.published_at.as_deref().unwrap_or("");
        let replace = match best_by_label.get(label) {
            None => true,
            Some(&(best_score, best_pub, best_idx)) => {
                candidate.score > best_score
                    || (candidate.score == best_score
                        && (published > best_pub
                            || (published == best_pub && candidate.index < best_idx)))
            }
        };
        if replace {
            best_by_label.insert(label.clone(), (candidate.score, published, candidate.index));
        }
    }

    candidates
        .into_iter()
        .filter(|candidate| match candidate.label.as_ref() {
            None => true,
            Some(label) => best_by_label
                .get(label)
                .is_some_and(|&(_, _, best_idx)| best_idx == candidate.index),
        })
        .map(|candidate| candidate.episode)
        .collect()
}

/// Every subscription, in the order they were made.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Subscriptions {
    #[serde(default)]
    entries: Vec<Subscription>,
}

impl Subscriptions {
    /// An empty set.
    pub fn new() -> Self {
        Self::default()
    }

    /// How many there are.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether there are none.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Every subscription, oldest first.
    pub fn iter(&self) -> impl DoubleEndedIterator<Item = &Subscription> {
        self.entries.iter()
    }

    /// Whether `group` of `bangumi` is subscribed to.
    pub fn contains(&self, bangumi: BangumiId, group: SubgroupId) -> bool {
        self.entries
            .iter()
            .any(|entry| entry.bangumi_id == bangumi && entry.group_id == group)
    }

    /// Adds `subscription`; `false` when it was already there.
    pub fn add(&mut self, subscription: Subscription) -> bool {
        if self.contains(subscription.bangumi_id, subscription.group_id) {
            return false;
        }
        self.entries.push(subscription);
        true
    }

    /// Removes `group` of `bangumi`; `false` when it was not there.
    pub fn remove(&mut self, bangumi: BangumiId, group: SubgroupId) -> bool {
        let before = self.entries.len();
        self.entries
            .retain(|entry| !(entry.bangumi_id == bangumi && entry.group_id == group));
        self.entries.len() != before
    }

    /// The subscription to `group` of `bangumi`, when there is one.
    pub fn get(&self, bangumi: BangumiId, group: SubgroupId) -> Option<&Subscription> {
        self.entries
            .iter()
            .find(|entry| entry.bangumi_id == bangumi && entry.group_id == group)
    }

    /// Replaces the automatic download mode and custom rules of an existing subscription.
    pub fn update_auto(
        &mut self,
        bangumi: BangumiId,
        group: SubgroupId,
        mode: AutoDownloadMode,
        include: String,
        exclude: String,
    ) -> bool {
        let Some(entry) = self
            .entries
            .iter_mut()
            .find(|entry| entry.bangumi_id == bangumi && entry.group_id == group)
        else {
            return false;
        };
        entry.auto_download_mode = Some(mode);
        entry.auto_download = mode == AutoDownloadMode::Custom;
        entry.auto_download_include = include;
        entry.auto_download_exclude = exclude;
        true
    }

    /// Records the newest episode an automatic check has seen.
    pub fn set_auto_since(
        &mut self,
        bangumi: BangumiId,
        group: SubgroupId,
        since: Option<String>,
    ) -> bool {
        let Some(entry) = self
            .entries
            .iter_mut()
            .find(|entry| entry.bangumi_id == bangumi && entry.group_id == group)
        else {
            return false;
        };
        entry.auto_since = since;
        true
    }
}

/// The document written under the app's subscriptions key.
#[derive(Debug, Serialize, Deserialize)]
struct Document {
    #[serde(default)]
    version: u32,
    #[serde(default)]
    subscriptions: Vec<Subscription>,
}

/// Writes the set as the JSON document the app keeps.
pub fn encode(subscriptions: &Subscriptions) -> Result<String, serde_json::Error> {
    let document = Document {
        version: VERSION,
        subscriptions: subscriptions.entries.clone(),
    };
    serde_json::to_string(&document)
}

/// Result of inspecting a persisted subscriptions JSON document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DecodedSubscriptions {
    /// Current v2 Bangumi + AnimeGarden subscriptions.
    Current(Subscriptions),
    /// Legacy v1 Mikan subscriptions (carrying whether the document held any entries).
    LegacyV1 {
        /// Whether any v1 subscription entries existed.
        had_entries: bool,
    },
}

/// Inspects a persisted subscriptions JSON document, distinguishing legacy v1
/// Mikan data from current v2 data and rejecting unknown future versions.
pub fn decode_document(json: &str) -> Result<DecodedSubscriptions, serde_json::Error> {
    let document: Document = serde_json::from_str(json)?;
    if document.version > VERSION {
        return Err(serde::de::Error::custom(format!(
            "subscriptions from version {} (this app reads up to {VERSION})",
            document.version
        )));
    }
    if document.version == 1 {
        return Ok(DecodedSubscriptions::LegacyV1 {
            had_entries: !document.subscriptions.is_empty(),
        });
    }
    Ok(DecodedSubscriptions::Current(Subscriptions {
        entries: document.subscriptions,
    }))
}

/// Reads a current v2 subscriptions document written by [`encode`].
///
/// Legacy v1 documents or documents from a newer version return `Err` so the
/// caller archives them instead of mixing incompatible IDs.
pub fn decode(json: &str) -> Result<Subscriptions, serde_json::Error> {
    match decode_document(json)? {
        DecodedSubscriptions::Current(subscriptions) => Ok(subscriptions),
        DecodedSubscriptions::LegacyV1 { .. } => Err(serde::de::Error::custom(
            "legacy v1 Mikan subscriptions require backup migration",
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ep(title: &str, published_at: Option<&str>) -> Episode {
        Episode {
            title: title.to_owned(),
            magnet: Some("magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567".to_owned()),
            torrent: None,
            size: None,
            published_at: published_at.map(str::to_owned),
            bangumi_id: None,
            fansub_id: None,
            fansub_name: None,
        }
    }

    #[test]
    fn matches_include_and_exclude_rules_case_insensitively() {
        assert!(matches_rules("[ANi] Title - 01 [1080p][CHS]", "", ""));
        assert!(matches_rules(
            "[ANi] Title - 01 [1080p][CHS]",
            "1080p, chs",
            "720p; cht"
        ));
        assert!(!matches_rules(
            "[ANi] Title - 01 [1080p][CHS]",
            "1080p 繁中",
            ""
        ));
        assert!(!matches_rules(
            "[ANi] Title - 01 [1080p][CHT]",
            "1080p",
            "cht"
        ));
    }

    #[test]
    fn archives_legacy_v1_and_migrates_auto_download_mode_in_v2() {
        let v1_non_empty = r#"{
          "version": 1,
          "subscriptions": [
            {
              "bangumi_id": 1,
              "bangumi_title": "A",
              "group_id": 10,
              "group_name": "G1"
            }
          ]
        }"#;
        assert_eq!(
            decode_document(v1_non_empty).expect("inspects v1"),
            DecodedSubscriptions::LegacyV1 { had_entries: true }
        );
        assert!(decode(v1_non_empty).is_err());

        let v1_empty = r#"{"version":1,"subscriptions":[]}"#;
        assert_eq!(
            decode_document(v1_empty).expect("inspects empty v1"),
            DecodedSubscriptions::LegacyV1 { had_entries: false }
        );

        let v2_legacy_fields = r#"{
          "version": 2,
          "subscriptions": [
            {
              "bangumi_id": 1,
              "bangumi_title": "A",
              "group_id": 10,
              "group_name": "G1",
              "auto_download": true,
              "auto_download_include": "1080p"
            },
            {
              "bangumi_id": 2,
              "bangumi_title": "B",
              "group_id": 20,
              "group_name": "G2",
              "auto_download": false
            }
          ]
        }"#;
        let decoded = decode(v2_legacy_fields).expect("decodes v2");
        let s1 = decoded.get(BangumiId::new(1), SubgroupId::new(10)).unwrap();
        let s2 = decoded.get(BangumiId::new(2), SubgroupId::new(20)).unwrap();
        assert_eq!(s1.effective_mode(), AutoDownloadMode::Custom);
        assert_eq!(s2.effective_mode(), AutoDownloadMode::Inherit);

        let global_off = AutoDownloadPrefs {
            enabled: false,
            ..Default::default()
        };
        assert!(s1.is_auto_active(&global_off));
        assert!(!s2.is_auto_active(&global_off));

        let global_on = AutoDownloadPrefs {
            enabled: true,
            ..Default::default()
        };
        assert!(s2.is_auto_active(&global_on));
    }

    #[test]
    fn manages_collection_and_versioned_serialization() {
        let mut set = Subscriptions::new();
        let sub = Subscription::new(
            BangumiId::new(10),
            "作品",
            None,
            SubgroupId::new(20),
            "字幕组",
        )
        .with_original_title(Some("Original Title".to_owned()));
        assert!(set.add(sub.clone()));
        assert!(!set.add(sub));
        assert!(set.update_auto(
            BangumiId::new(10),
            SubgroupId::new(20),
            AutoDownloadMode::Custom,
            "1080p".to_owned(),
            "720p".to_owned(),
        ));
        assert!(set.set_auto_since(
            BangumiId::new(10),
            SubgroupId::new(20),
            Some("2026-10-01".to_owned()),
        ));
        let found = set
            .get(BangumiId::new(10), SubgroupId::new(20))
            .expect("exists");
        assert!(found.wants("[Group] 作品 - 01 [1080p]"));
        assert!(!found.wants("[Group] 作品 - 01 [720p]"));
        assert_eq!(found.folder_name(), "作品 - 字幕组");

        let json = encode(&set).expect("encodes");
        assert_eq!(decode(&json).expect("decodes"), set);
        assert!(decode(r#"{"version":99,"subscriptions":[]}"#).is_err());

        assert!(set.remove(BangumiId::new(10), SubgroupId::new(20)));
        assert!(set.is_empty());
    }

    #[test]
    fn deduplicates_per_episode_and_picks_best_matching_global_prefs() {
        let global = AutoDownloadPrefs {
            enabled: true,
            language: LanguagePref::Simplified,
            resolution: ResolutionPref::P1080,
            format: FormatPref::Mp4,
        };
        let eps = vec![
            ep(
                "[Group] 番 - 07 [1080p][繁日][MP4]",
                Some("2026-10-07T10:00"),
            ),
            ep(
                "[Group] 番 - 07 [1080p][简日][MKV]",
                Some("2026-10-07T10:01"),
            ),
            ep("[Group] 番 - 07 [1080p]", Some("2026-10-07T10:02")),
            ep(
                "[Group] 番 - 07 [1080p][简日][MP4]",
                Some("2026-10-07T10:03"),
            ),
            // Episode 08 only has an unlabelled release: should still be selected cleanly.
            ep("[Group] 番 - 08 [1080p]", Some("2026-10-14T10:00")),
            // Episode 09 only has no-Chinese: excluded.
            ep(
                "[Group] 番 - 09 [1080p][无中文字幕]",
                Some("2026-10-21T10:00"),
            ),
        ];

        let selected = select_episodes_for_auto(&eps, AutoDownloadMode::Inherit, "", "", &global);
        assert_eq!(selected.len(), 2);
        assert_eq!(selected[0].title, "[Group] 番 - 07 [1080p][简日][MP4]");
        assert_eq!(selected[1].title, "[Group] 番 - 08 [1080p]");

        // Disabled returns nothing even when global is enabled.
        assert!(
            select_episodes_for_auto(&eps, AutoDownloadMode::Disabled, "", "", &global).is_empty()
        );

        // Custom ignores global prefs and matches its own keyword rules.
        let custom = select_episodes_for_auto(&eps, AutoDownloadMode::Custom, "繁日", "", &global);
        assert_eq!(custom.len(), 1);
        assert_eq!(custom[0].title, "[Group] 番 - 07 [1080p][繁日][MP4]");
    }
}
