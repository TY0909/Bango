//! What the user subscribed to, and how it is kept.
//!
//! One subscription is one subtitle group of one bangumi. The set is
//! stored as one JSON document under one storage key, so a read is one
//! lookup and a write one value; its version lets a later format change
//! migrate instead of guessing.

use serde::{Deserialize, Serialize};

use crate::{
    download::subscription_folder_name,
    model::{BangumiId, SubgroupId},
};

/// The version of the document [`encode`] writes.
pub const VERSION: u32 = 1;

/// One subtitle group of one bangumi.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Subscription {
    /// The bangumi.
    pub bangumi_id: BangumiId,
    /// Its title, kept so the subscriptions page needn't fetch it again.
    pub bangumi_title: String,
    /// Its cover, when the listing had one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover_url: Option<String>,
    /// The subtitle group.
    pub group_id: SubgroupId,
    /// The group's name, for the same reason.
    pub group_name: String,
    /// Whether new episodes are downloaded automatically.
    #[serde(default)]
    pub auto_download: bool,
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
    /// A subscription to `group_name` of `bangumi_title`.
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
            cover_url,
            group_id,
            group_name: group_name.into(),
            auto_download: false,
            auto_download_include: String::new(),
            auto_download_exclude: String::new(),
            auto_since: None,
        }
    }

    /// Whether a release titled `title` follows the automatic download
    /// rules. Every included word must appear, and no excluded word may.
    pub fn wants(&self, title: &str) -> bool {
        if !self.auto_download {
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

    /// Replaces the automatic download settings of an existing subscription.
    pub fn update_auto(
        &mut self,
        bangumi: BangumiId,
        group: SubgroupId,
        auto_download: bool,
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
        entry.auto_download = auto_download;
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

/// Reads what [`encode`] wrote.
///
/// A document from a newer version is refused rather than half-read: the
/// caller keeps it aside instead of overwriting it.
pub fn decode(json: &str) -> Result<Subscriptions, serde_json::Error> {
    let document: Document = serde_json::from_str(json)?;
    if document.version > VERSION {
        return Err(serde::de::Error::custom(format!(
            "subscriptions from version {} (this app reads up to {VERSION})",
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
    fn manages_collection_and_versioned_serialization() {
        let mut set = Subscriptions::new();
        let sub = Subscription::new(
            BangumiId::new(10),
            "作品",
            None,
            SubgroupId::new(20),
            "字幕组",
        );
        assert!(set.add(sub.clone()));
        assert!(!set.add(sub));
        assert!(set.update_auto(
            BangumiId::new(10),
            SubgroupId::new(20),
            true,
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
}
