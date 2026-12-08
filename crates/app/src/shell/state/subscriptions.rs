//! Subscriptions: what is followed, its automatic downloads and how the
//! document is kept.

use bango_core::{
    BangumiId, SubgroupId, Subscription, Subscriptions, subscriptions as subscription_store,
};
use nsh_core::prelude::*;
use nsh_core::storage::Storage;
use std::time::Duration;

use super::AppState;

/// The storage key the subscriptions document lives under.
const SUBSCRIPTIONS_KEY: &str = "subscriptions";
/// Where a subscriptions document this app cannot read is kept instead of
/// being overwritten.
const BROKEN_SUBSCRIPTIONS_KEY: &str = "subscriptions.broken";

impl AppState {
    /// Every subscription, oldest first.
    pub fn subscriptions(&self) -> Subscriptions {
        self.subscriptions.get()
    }

    /// Whether `group` of `bangumi` is subscribed to.
    pub fn is_subscribed(&self, bangumi: BangumiId, group: SubgroupId) -> bool {
        self.subscriptions.get().contains(bangumi, group)
    }

    /// Whether any subtitle group of `bangumi` is subscribed to.
    pub fn is_bangumi_subscribed(&self, bangumi: BangumiId) -> bool {
        self.subscriptions
            .get()
            .iter()
            .any(|subscription| subscription.bangumi_id == bangumi)
    }

    /// Total unseen new episodes across all subscribed groups of `bangumi`.
    pub fn bangumi_new_episode_count(&self, bangumi: BangumiId) -> usize {
        self.new_episodes
            .get()
            .iter()
            .filter(|((bangumi_id, _), _)| *bangumi_id == bangumi.get())
            .map(|(_, count)| *count)
            .sum()
    }

    /// Subscribes to `subscription`; says so.
    pub fn subscribe(&self, subscription: &Subscription) {
        let mut all = self.subscriptions.get();
        if !all.add(subscription.clone()) {
            return;
        }
        self.subscriptions.set(all.clone());
        if self.keep_subscriptions(&all) {
            self.toasts()
                .show(format!("已订阅「{}」", subscription.group_name));
        } else {
            self.toasts().show("订阅未能保存");
        }
    }

    /// Asks before ending a subscription, so the user can also say whether
    /// its download folder goes.
    pub fn request_unsubscribe(&self, subscription: &Subscription) {
        let current = self
            .subscriptions
            .get()
            .get(subscription.bangumi_id, subscription.group_id)
            .cloned()
            .unwrap_or_else(|| subscription.clone());
        self.pending_auto_download.set(None);
        self.pending_unsubscribe.set(Some(current));
    }

    /// The subscription the confirmation dialog is about.
    pub fn pending_unsubscribe(&self) -> Option<Subscription> {
        self.pending_unsubscribe.get()
    }

    /// Closes the confirmation dialog without ending anything.
    pub fn cancel_unsubscribe(&self) {
        self.pending_unsubscribe.set(None);
    }

    /// Ends the subscription the dialog is about; when `remove_folder` is
    /// true, also deletes the folder its automatic downloads use.
    pub fn confirm_unsubscribe(&self, remove_folder: bool) {
        let Some(subscription) = self.pending_unsubscribe.get() else {
            return;
        };
        self.pending_unsubscribe.set(None);
        self.remove_routes(|route| {
            matches!(
                route,
                super::Route::SubscriptionDownloads { bangumi, group }
                    if *bangumi == subscription.bangumi_id && *group == subscription.group_id
            )
        });
        let mut all = self.subscriptions.get();
        if !all.remove(subscription.bangumi_id, subscription.group_id) {
            return;
        }
        self.subscriptions.set(all.clone());
        let kept = self.keep_subscriptions(&all);
        if kept {
            self.toasts()
                .show(format!("已取消订阅「{}」", subscription.group_name));
        } else {
            self.toasts().show("订阅未能保存");
        }
        if remove_folder {
            let folder = self.subscription_folder(&subscription);
            self.downloads().remove_folder(folder, self.toasts());
        }
    }

    /// The folder a subscription's downloads use.
    pub fn subscription_folder(&self, subscription: &Subscription) -> std::path::PathBuf {
        self.download_dir().join(subscription.folder_name())
    }

    /// Opens the downloaded episodes of `subscription`.
    pub fn open_subscription_downloads(&self, subscription: &Subscription) {
        self.new_episodes.update(|counts| {
            counts.remove(&(subscription.bangumi_id.get(), subscription.group_id.get()));
        });
        self.push_route(super::Route::SubscriptionDownloads {
            bangumi: subscription.bangumi_id,
            group: subscription.group_id,
        });
    }

    /// How many new episodes a subscription has since its last check.
    pub fn new_episode_count(&self, subscription: &Subscription) -> usize {
        self.new_episodes
            .get()
            .get(&(subscription.bangumi_id.get(), subscription.group_id.get()))
            .copied()
            .unwrap_or(0)
    }

    /// Closes the downloaded episodes page.
    pub fn close_subscription_downloads(&self) {
        self.remove_routes(|route| matches!(route, super::Route::SubscriptionDownloads { .. }));
    }

    /// The subscription whose downloaded episodes are shown.
    pub fn subscription_downloads(&self) -> Option<Subscription> {
        let (bangumi, group) = self.routes.with(|routes| {
            routes.iter().rev().find_map(|route| match route {
                super::Route::SubscriptionDownloads { bangumi, group } => Some((*bangumi, *group)),
                _ => None,
            })
        })?;
        self.subscriptions.get().get(bangumi, group).cloned()
    }

    /// Opens the automatic download settings of `subscription`.
    pub fn request_auto_download(&self, subscription: &Subscription) {
        let current = self
            .subscriptions
            .get()
            .get(subscription.bangumi_id, subscription.group_id)
            .cloned()
            .unwrap_or_else(|| subscription.clone());
        self.pending_unsubscribe.set(None);
        self.pending_auto_download.set(Some(current));
    }

    /// The subscription whose automatic download settings are open.
    pub fn pending_auto_download(&self) -> Option<Subscription> {
        self.pending_auto_download.get()
    }

    /// Closes the automatic download settings without saving.
    pub fn close_auto_download(&self) {
        self.pending_auto_download.set(None);
    }

    /// Keeps the automatic download settings of `subscription`.
    /// When `download_existing` is true, immediately queues all matching
    /// episodes not already downloaded.
    pub fn save_auto_download(
        &self,
        subscription: &Subscription,
        auto_download: bool,
        include: String,
        exclude: String,
        download_existing: bool,
        fetched_episodes: Option<Vec<bango_core::Episode>>,
    ) {
        let mut all = self.subscriptions.get();
        if all.update_auto(
            subscription.bangumi_id,
            subscription.group_id,
            auto_download,
            include.clone(),
            exclude.clone(),
        ) {
            self.subscriptions.set(all.clone());
            if !self.keep_subscriptions(&all) {
                self.toasts().show("自动下载设置未能保存");
                return;
            }
            self.toasts().show("自动下载设置已保存");
        }
        self.pending_auto_download.set(None);
        if !auto_download {
            return;
        }
        if download_existing {
            let current = self
                .subscriptions()
                .get(subscription.bangumi_id, subscription.group_id)
                .cloned()
                .unwrap_or_else(|| subscription.clone());
            if let Some(episodes) = fetched_episodes {
                self.backfill_existing(current, episodes);
            } else {
                // Run under the root owner so unmounting the dialog never cancels the fetch.
                let state = *self;
                self.root_owner.run(|| {
                    spawn(async move {
                        match crate::data::catalog::episodes(
                            current.bangumi_id,
                            Some(current.group_id),
                        )
                        .await
                        {
                            Ok(episodes) => state.backfill_existing(current, episodes),
                            Err(_) => state.toasts().show("获取已有剧集失败，请稍后重试"),
                        }
                    });
                });
            }
        } else {
            let state = *self;
            self.root_owner.run(|| {
                set_timeout(Duration::from_millis(300), move || {
                    state.check_subscriptions();
                });
            });
        }
    }

    /// Downloads existing episodes matching `subscription`'s rules that are not
    /// already active, in the completed ledger, or already present on disk, and
    /// advances the baseline so they are not re-queued.
    fn backfill_existing(&self, subscription: Subscription, episodes: Vec<bango_core::Episode>) {
        let folder = self.subscription_folder(&subscription);
        let local_episodes = crate::data::library::local_episode_labels(&folder);
        let latest = episodes
            .iter()
            .filter_map(|episode| episode.published_at.clone())
            .max();
        let mut added = 0usize;
        let mut skipped = 0usize;
        for episode in &episodes {
            if !subscription.wants(&episode.title) {
                continue;
            }
            let Some(magnet) = episode.magnet.clone() else {
                continue;
            };
            let on_disk = bango_core::release::parse_release(&episode.title)
                .episode
                .is_some_and(|ep| local_episodes.contains(&ep));
            if on_disk
                || self.downloads().task_for_magnet(&magnet).is_some()
                || self.downloads().completed_for_magnet(&magnet).is_some()
            {
                skipped += 1;
                continue;
            }
            self.downloads().add_episode(
                episode.title.clone(),
                magnet,
                episode.torrent.clone(),
                folder.clone(),
            );
            added += 1;
        }
        if let Some(latest) = latest {
            self.remember_auto_since(&subscription, latest);
        }
        if added > 0 {
            self.toasts()
                .show(format!("已加入 {added} 集符合规则的剧集"));
        } else if skipped > 0 {
            self.toasts().show("符合规则的已有剧集均已下载");
        } else {
            self.toasts().show("没有匹配当前规则的已有剧集");
        }
    }

    /// Checks every subscription for episodes newer than its last check.
    /// The first check only records the newest episode; later ones download
    /// what the automatic rules accept, and every subscription gets the new
    /// episode badge.
    pub fn check_subscriptions(&self) {
        if self.auto_checking.get() {
            return;
        }
        let subscriptions = self.subscriptions.get().iter().cloned().collect::<Vec<_>>();
        if subscriptions.is_empty() {
            return;
        }
        self.auto_checking.set(true);
        let state = *self;
        spawn(async move {
            for subscription in subscriptions {
                let Some(current) = state
                    .subscriptions()
                    .get(subscription.bangumi_id, subscription.group_id)
                    .cloned()
                else {
                    continue;
                };
                if let Ok(episodes) =
                    crate::data::catalog::episodes(current.bangumi_id, Some(current.group_id)).await
                {
                    state.apply_auto_check(current, episodes);
                }
            }
            state.auto_checking.set(false);
        });
    }

    /// Judges one automatic subscription's fetched episodes.
    fn apply_auto_check(&self, subscription: Subscription, episodes: Vec<bango_core::Episode>) {
        let Some(latest) = episodes
            .iter()
            .filter_map(|episode| episode.published_at.clone())
            .max()
        else {
            return;
        };
        let Some(since) = subscription.auto_since.clone() else {
            self.remember_auto_since(&subscription, latest);
            return;
        };
        let folder = self.subscription_folder(&subscription);
        let mut new_count = 0usize;
        let mut added = 0usize;
        for episode in &episodes {
            let newer = episode
                .published_at
                .as_deref()
                .is_some_and(|published| published > since.as_str());
            if !newer {
                continue;
            }
            new_count += 1;
            let Some(magnet) = episode.magnet.clone() else {
                continue;
            };
            if !subscription.wants(&episode.title) {
                continue;
            }
            self.downloads().add_episode(
                episode.title.clone(),
                magnet,
                episode.torrent.clone(),
                folder.clone(),
            );
            added += 1;
        }
        if new_count > 0 {
            let key = (subscription.bangumi_id.get(), subscription.group_id.get());
            self.new_episodes.update(|counts| {
                *counts.entry(key).or_insert(0) += new_count;
            });
        }
        if latest > since {
            self.remember_auto_since(&subscription, latest);
        }
        if added > 0 {
            self.toasts().show(format!("自动下载:新增 {added} 集"));
        }
    }

    /// Keeps the newest already-seen episode of an automatic subscription.
    fn remember_auto_since(&self, subscription: &Subscription, latest: String) {
        let mut all = self.subscriptions.get();
        if all.set_auto_since(subscription.bangumi_id, subscription.group_id, Some(latest)) {
            self.subscriptions.set(all.clone());
            let _ = self.keep_subscriptions(&all);
        }
    }

    /// Writes the subscriptions document; `false` when it could not be kept.
    fn keep_subscriptions(&self, all: &Subscriptions) -> bool {
        subscription_store::encode(all)
            .map_err(|error| error.to_string())
            .and_then(|json| Storage::set_item(SUBSCRIPTIONS_KEY, json).map_err(|e| e.to_string()))
            .is_ok()
    }
}

/// Reads the subscriptions the storage holds, keeping a document this app
/// cannot read aside rather than losing it.
pub(super) fn load_subscriptions() -> Subscriptions {
    let Some(json) = Storage::get_item(SUBSCRIPTIONS_KEY) else {
        return Subscriptions::new();
    };
    match subscription_store::decode(&json) {
        Ok(subscriptions) => subscriptions,
        Err(_) => {
            let _ = Storage::set_item(BROKEN_SUBSCRIPTIONS_KEY, json);
            Subscriptions::new()
        }
    }
}
