//! What the user subscribed to, and how it is kept.
//!
//! One subscription is one subtitle group of one bangumi. The set is
//! stored as one JSON document under one storage key, so a read is one
//! lookup and a write one value; its version lets a later format change
//! migrate instead of guessing.

use std::collections::{BTreeSet, HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::{
    download::{magnet_info_hash, subscription_folder_name},
    model::{BangumiId, Episode, SubgroupId},
    release::{ReleaseLanguage, parse_release},
    settings::{AutoDownloadPrefs, FormatPref, LanguagePref, ResolutionPref},
};

/// The version of the document [`encode`] writes.
pub const VERSION: u32 = 4;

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
    /// Its original title when distinct, kept for display and search matching.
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
    /// Canonical keys of episodes already processed (queued for automatic
    /// download, already found locally/in completed history, or notified when
    /// automatic downloading is off), e.g. `"第 10 话"`, `"剧场版"`, or
    /// `"btih:<40-hex>"`.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub handled_episodes: BTreeSet<String>,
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
            handled_episodes: BTreeSet::new(),
        }
    }

    /// Attaches the bangumi's original title.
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
    if parsed.is_batch {
        return None;
    }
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

/// Canonical tracking key for an episode release: parsed episode label when
/// available (e.g. `"第 10 话"`, `"剧场版"`), otherwise `"btih:<hash>"`,
/// otherwise `"title:<trimmed title>"`.
pub fn episode_tracking_key(episode: &Episode) -> Option<String> {
    if let Some(ep) = parse_release(&episode.title).episode {
        return Some(ep);
    }
    if let Some(hash) = episode.magnet.as_deref().and_then(magnet_info_hash) {
        return Some(format!("btih:{hash}"));
    }
    let trimmed = episode.title.trim();
    (!trimmed.is_empty()).then(|| format!("title:{trimmed}"))
}

/// Output of planning one subscription's update check via set difference
/// against `subscription.handled_episodes`, local disk files, and active/completed
/// torrent records.
#[derive(Debug, Default)]
pub struct AutoCheckPlan<'a> {
    /// Matching episodes to queue into the torrent engine now.
    pub to_download: Vec<&'a Episode>,
    /// Keys to record into `subscription.handled_episodes`.
    pub newly_handled: BTreeSet<String>,
    /// Unseen episode count to add to the UI `"X 新"` badge.
    pub new_badge_count: usize,
}

/// Computes which fetched `episodes` need to be downloaded or recorded as
/// handled for `subscription` by comparing against `handled_episodes`, local
/// disk progress, and active/completed torrent records.
pub fn plan_subscription_check<'a>(
    subscription: &Subscription,
    episodes: &'a [Episode],
    global: &AutoDownloadPrefs,
    local_episode_labels: &HashSet<String>,
    has_unnumbered_local_video: bool,
    is_in_engine_or_history: impl Fn(&Episode) -> bool,
) -> AutoCheckPlan<'a> {
    let mut plan = AutoCheckPlan::default();
    let is_on_disk = |episode: &Episode| match parse_release(&episode.title).episode.as_deref() {
        Some(ep) => local_episode_labels.contains(ep),
        None => has_unnumbered_local_video,
    };

    if subscription.is_auto_active(global) {
        let selected = select_episodes_for_auto(
            episodes,
            subscription.effective_mode(),
            &subscription.auto_download_include,
            &subscription.auto_download_exclude,
            global,
        );
        for episode in selected {
            let Some(key) = episode_tracking_key(episode) else {
                continue;
            };
            if subscription.handled_episodes.contains(&key) {
                continue;
            }
            if is_on_disk(episode) || is_in_engine_or_history(episode) {
                plan.newly_handled.insert(key);
                continue;
            }
            if episode.magnet.is_none() {
                continue;
            }
            plan.newly_handled.insert(key);
            plan.to_download.push(episode);
            plan.new_badge_count += 1;
        }
    } else {
        let mut seen_in_feed = HashSet::new();
        for episode in episodes {
            if parse_release(&episode.title).is_batch {
                continue;
            }
            let Some(key) = episode_tracking_key(episode) else {
                continue;
            };
            if !seen_in_feed.insert(key.clone()) || subscription.handled_episodes.contains(&key) {
                continue;
            }
            if is_on_disk(episode) || is_in_engine_or_history(episode) {
                plan.newly_handled.insert(key);
                continue;
            }
            plan.newly_handled.insert(key);
            plan.new_badge_count += 1;
        }
    }

    plan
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

    /// Records `keys` as processed for `(bangumi, group)`; returns `true`
    /// when at least one new key was inserted.
    pub fn record_handled_episodes<I>(
        &mut self,
        bangumi: BangumiId,
        group: SubgroupId,
        keys: I,
    ) -> bool
    where
        I: IntoIterator<Item = String>,
    {
        let Some(entry) = self
            .entries
            .iter_mut()
            .find(|entry| entry.bangumi_id == bangumi && entry.group_id == group)
        else {
            return false;
        };
        let mut changed = false;
        for key in keys {
            if entry.handled_episodes.insert(key) {
                changed = true;
            }
        }
        changed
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

/// Reads a v4 (or migrates a v3) subscriptions document, rejecting unknown or
/// older versions so the caller backs them up as unreadable instead of mixing
/// schemas.
pub fn decode(json: &str) -> Result<Subscriptions, serde_json::Error> {
    let document: Document = serde_json::from_str(json)?;
    if !matches!(document.version, 3 | VERSION) {
        return Err(serde::de::Error::custom(format!(
            "subscriptions from version {} (this app reads versions 3..={VERSION})",
            document.version
        )));
    }
    Ok(Subscriptions {
        entries: document.subscriptions,
    })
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
    fn rejects_unsupported_subscription_versions_and_resolves_auto_modes() {
        for unsupported in [0, 1, 2, 99] {
            let doc = format!(r#"{{"version":{unsupported},"subscriptions":[]}}"#);
            assert!(
                decode(&doc).is_err(),
                "expected version {unsupported} to be rejected"
            );
        }

        let v3 = r#"{
          "version": 3,
          "subscriptions": [
            {
              "bangumi_id": 1,
              "bangumi_title": "A",
              "cover_url": "https://mikanime.tv/images/Bangumi/a.jpg",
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
            },
            {
              "bangumi_id": 3,
              "bangumi_title": "C",
              "group_id": 30,
              "group_name": "G3",
              "auto_download_mode": "disabled"
            }
          ]
        }"#;
        let decoded = decode(v3).expect("decodes v3");
        let s1 = decoded.get(BangumiId::new(1), SubgroupId::new(10)).unwrap();
        let s2 = decoded.get(BangumiId::new(2), SubgroupId::new(20)).unwrap();
        let s3 = decoded.get(BangumiId::new(3), SubgroupId::new(30)).unwrap();
        assert_eq!(s1.effective_mode(), AutoDownloadMode::Custom);
        assert_eq!(s2.effective_mode(), AutoDownloadMode::Inherit);
        assert_eq!(s3.effective_mode(), AutoDownloadMode::Disabled);

        let global_off = AutoDownloadPrefs {
            enabled: false,
            ..Default::default()
        };
        assert!(s1.is_auto_active(&global_off));
        assert!(!s2.is_auto_active(&global_off));
        assert!(!s3.is_auto_active(&global_off));

        let global_on = AutoDownloadPrefs {
            enabled: true,
            ..Default::default()
        };
        assert!(s2.is_auto_active(&global_on));
        assert!(!s3.is_auto_active(&global_on));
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
        assert!(set.record_handled_episodes(
            BangumiId::new(10),
            SubgroupId::new(20),
            ["第 01 话".to_owned()],
        ));
        assert!(!set.record_handled_episodes(
            BangumiId::new(10),
            SubgroupId::new(20),
            ["第 01 话".to_owned()],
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

    fn ep_with_hash(title: &str, hash: &str, published_at: Option<&str>) -> Episode {
        Episode {
            title: title.to_owned(),
            magnet: Some(format!("magnet:?xt=urn:btih:{hash}")),
            torrent: None,
            size: None,
            published_at: published_at.map(str::to_owned),
            bangumi_id: None,
            fansub_id: None,
            fansub_name: None,
        }
    }

    #[test]
    fn migrates_v3_with_auto_since_to_v4() {
        let v3 = r#"{
          "version": 3,
          "subscriptions": [
            {
              "bangumi_id": 4064,
              "bangumi_title": "学生会也有洞！",
              "group_id": 382,
              "group_name": "喵萌奶茶屋",
              "auto_download": false,
              "auto_download_mode": "inherit",
              "auto_since": "2026-12-16T00:42:00"
            }
          ]
        }"#;
        let decoded = decode(v3).expect("v3 migrates cleanly");
        let sub = decoded
            .get(BangumiId::new(4064), SubgroupId::new(382))
            .unwrap();
        assert!(sub.handled_episodes.is_empty());
        let encoded = encode(&decoded).expect("encodes v4");
        assert!(encoded.contains("\"version\":4"), "encoded: {encoded}");
        assert!(!encoded.contains("auto_since"), "encoded: {encoded}");
        assert_eq!(decode(&encoded).expect("decodes v4"), decoded);
    }

    #[test]
    fn backfills_missing_episodes_skips_batches_and_survives_deleted_files() {
        let mut sub = Subscription::new(
            BangumiId::new(4064),
            "学生会也有洞！",
            None,
            SubgroupId::new(382),
            "喵萌奶茶屋",
        );
        let global = AutoDownloadPrefs::default(); // enabled=true, Simplified + 1080p
        let feed = vec![
            ep_with_hash(
                "[喵萌奶茶屋] 学生会也有洞！ [01-12 Fin][1080p][简日]",
                "1111111111111111111111111111111111111111",
                Some("2026-12-16T12:00:00"),
            ),
            ep_with_hash(
                "[喵萌奶茶屋] 学生会也有洞！ [10][1080p][繁日双语]",
                "2222222222222222222222222222222222222222",
                Some("2026-12-16T00:42:00"),
            ),
            ep_with_hash(
                "[喵萌奶茶屋] 学生会也有洞！ [10][1080p][简日双语]",
                "3333333333333333333333333333333333333333",
                Some("2026-12-13T13:45:00"),
            ),
            ep_with_hash(
                "[喵萌奶茶屋] 学生会也有洞！ [09][1080p][简日双语]",
                "4444444444444444444444444444444444444444",
                Some("2026-12-06T13:45:00"),
            ),
            ep_with_hash(
                "[喵萌奶茶屋] 学生会也有洞！ [08][1080p][简日双语]",
                "5555555555555555555555555555555555555555",
                Some("2026-11-29T13:45:00"),
            ),
        ];

        // Case 1: brand new subscription with empty disk backfills 08, 09, 10 Simp, skipping batch.
        let empty_local = HashSet::new();
        let fresh_plan =
            plan_subscription_check(&sub, &feed, &global, &empty_local, false, |_| false);
        assert_eq!(fresh_plan.to_download.len(), 3);
        assert_eq!(fresh_plan.new_badge_count, 3);
        assert!(fresh_plan.newly_handled.contains("第 08 话"));
        assert!(fresh_plan.newly_handled.contains("第 09 话"));
        assert!(fresh_plan.newly_handled.contains("第 10 话"));

        // Case 2: local disk has 08 and 09, missing 10; only 10 Simp is queued while 08..10 are recorded.
        let mut local = HashSet::new();
        local.insert("第 08 话".to_owned());
        local.insert("第 09 话".to_owned());
        let catchup_plan = plan_subscription_check(&sub, &feed, &global, &local, false, |_| false);
        assert_eq!(catchup_plan.to_download.len(), 1);
        assert_eq!(
            catchup_plan.to_download[0].title,
            "[喵萌奶茶屋] 学生会也有洞！ [10][1080p][简日双语]"
        );
        assert_eq!(catchup_plan.new_badge_count, 1);
        assert!(catchup_plan.newly_handled.contains("第 08 话"));
        assert!(catchup_plan.newly_handled.contains("第 09 话"));
        assert!(catchup_plan.newly_handled.contains("第 10 话"));

        // Apply newly_handled, then simulate deleting watched files from disk.
        sub.handled_episodes.extend(catchup_plan.newly_handled);
        let after_delete =
            plan_subscription_check(&sub, &feed, &global, &empty_local, false, |_| false);
        assert!(after_delete.to_download.is_empty());
        assert!(after_delete.newly_handled.is_empty());
        assert_eq!(after_delete.new_badge_count, 0);
    }

    #[test]
    fn staggered_traditional_then_simplified_downloads_when_simplified_arrives() {
        let mut sub = Subscription::new(
            BangumiId::new(1),
            "新番",
            None,
            SubgroupId::new(10),
            "字幕组",
        );
        let global = AutoDownloadPrefs::default();
        let local = HashSet::new();

        // Check #1: only Traditional is out -> rejected, not marked handled, 0 badge.
        let trad_only = vec![ep_with_hash(
            "[组] 新番 - 10 [1080p][繁日]",
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            Some("2026-12-16T00:00:00"),
        )];
        let plan_1 = plan_subscription_check(&sub, &trad_only, &global, &local, false, |_| false);
        assert!(plan_1.to_download.is_empty());
        assert!(plan_1.newly_handled.is_empty());
        assert_eq!(plan_1.new_badge_count, 0);

        // Check #2: Simplified arrives later -> picked and recorded.
        let with_simp = vec![
            trad_only[0].clone(),
            ep_with_hash(
                "[组] 新番 - 10 [1080p][简日]",
                "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
                Some("2026-12-16T01:00:00"),
            ),
        ];
        let plan_2 = plan_subscription_check(&sub, &with_simp, &global, &local, false, |_| false);
        assert_eq!(plan_2.to_download.len(), 1);
        assert_eq!(plan_2.to_download[0].title, "[组] 新番 - 10 [1080p][简日]");
        assert_eq!(plan_2.new_badge_count, 1);
        assert!(plan_2.newly_handled.contains("第 10 话"));

        sub.handled_episodes.extend(plan_2.newly_handled);
        let plan_3 = plan_subscription_check(&sub, &with_simp, &global, &local, false, |_| false);
        assert!(plan_3.to_download.is_empty());
        assert_eq!(plan_3.new_badge_count, 0);
    }

    #[test]
    fn movie_variants_deduplicate_and_skip_when_local_unnumbered_video_exists() {
        let sub = Subscription::new(
            BangumiId::new(4128),
            "GROTESQQQUE",
            None,
            SubgroupId::new(611),
            "北宇治字幕组",
        );
        let global = AutoDownloadPrefs::default();
        let movies = vec![
            ep_with_hash(
                "[北宇治字幕组] GROTESQQQUE [Movie][WebRip][简繁日内封]",
                "1111111111111111111111111111111111111111",
                None,
            ),
            ep_with_hash(
                "[北宇治字幕组] GROTESQQQUE [Movie][WebRip][繁日内嵌]",
                "2222222222222222222222222222222222222222",
                None,
            ),
            ep_with_hash(
                "[北宇治字幕组] GROTESQQQUE [Movie][WebRip][简日内嵌]",
                "3333333333333333333333333333333333333333",
                None,
            ),
        ];

        let mut local = HashSet::new();
        let picked = plan_subscription_check(&sub, &movies, &global, &local, false, |_| false);
        assert_eq!(picked.to_download.len(), 1);
        assert_eq!(
            picked.to_download[0].title,
            "[北宇治字幕组] GROTESQQQUE [Movie][WebRip][简日内嵌]"
        );

        // Once the movie file is on disk (parsed as "剧场版"), skip without re-downloading.
        local.insert("剧场版".to_owned());
        let already_local =
            plan_subscription_check(&sub, &movies, &global, &local, false, |_| false);
        assert!(already_local.to_download.is_empty());
        assert!(already_local.newly_handled.contains("剧场版"));
    }
}
