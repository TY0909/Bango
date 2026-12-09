//! Subscriptions: what is followed, its automatic downloads and how the
//! document is kept.

use bango_core::{
    AutoDownloadMode, BangumiId, SubgroupId, Subscription, Subscriptions,
    subscriptions::{self as subscription_store, DecodedSubscriptions, select_episodes_for_auto},
};
use nsh_core::prelude::*;
use nsh_core::storage::Storage;
use std::time::Duration;

use super::AppState;

/// The storage key the subscriptions document lives under.
const SUBSCRIPTIONS_KEY: &str = "subscriptions";
/// Where legacy v1 Mikan subscriptions are archived on upgrade to v2.
const LEGACY_V1_SUBSCRIPTIONS_KEY: &str = "subscriptions.v1.mikan.bak";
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
        self.active_hero.set(None);
        self.push_route(super::Route::SubscriptionDownloads {
            bangumi: subscription.bangumi_id,
            group: subscription.group_id,
        });
    }

    /// Opens the downloaded episodes of `subscription` with a Hero transition
    /// expanding from `cover_ref`.
    pub fn open_subscription_downloads_from(
        &self,
        subscription: &Subscription,
        cover_ref: ElementRef,
    ) {
        self.new_episodes.update(|counts| {
            counts.remove(&(subscription.bangumi_id.get(), subscription.group_id.get()));
        });
        self.launch_hero_enter(
            super::Route::SubscriptionDownloads {
                bangumi: subscription.bangumi_id,
                group: subscription.group_id,
            },
            subscription.cover_url.clone(),
            cover_ref,
        );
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
        let closing_key = self.routes.with_untracked(|routes| {
            routes.iter().rev().find_map(|route| match route {
                super::Route::SubscriptionDownloads { .. } => Some(route.key()),
                _ => None,
            })
        });
        batch(|| {
            self.remove_routes(|route| matches!(route, super::Route::SubscriptionDownloads { .. }));
            if let Some(key) = closing_key {
                self.trigger_hero_exit(&key);
            }
        });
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

    /// Keeps the automatic download mode and custom rules of `subscription`.
    /// When `download_existing` is true and automatic downloading is active,
    /// immediately queues all matching episodes not already downloaded.
    pub fn save_auto_download(
        &self,
        subscription: &Subscription,
        mode: AutoDownloadMode,
        include: String,
        exclude: String,
        download_existing: bool,
        fetched_episodes: Option<Vec<bango_core::Episode>>,
    ) {
        let mut all = self.subscriptions.get();
        if all.update_auto(
            subscription.bangumi_id,
            subscription.group_id,
            mode,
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
        let global_prefs = self.auto_download_prefs();
        let active = match mode {
            AutoDownloadMode::Custom => true,
            AutoDownloadMode::Disabled => false,
            AutoDownloadMode::Inherit => global_prefs.enabled,
        };
        if !active {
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
                        match crate::data::catalog::subscription_episodes(&current).await {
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

    /// Downloads existing episodes matching `subscription`'s effective rules
    /// (deduplicated per episode) that are not already active, in the
    /// completed ledger, or already present on disk, and advances the baseline.
    fn backfill_existing(&self, subscription: Subscription, episodes: Vec<bango_core::Episode>) {
        let folder = self.subscription_folder(&subscription);
        let local_episodes = crate::data::library::local_episode_labels(&folder);
        let latest = episodes
            .iter()
            .filter_map(|episode| episode.published_at.clone())
            .max();
        let global_prefs = self.auto_download_prefs();
        let selected = select_episodes_for_auto(
            &episodes,
            subscription.effective_mode(),
            &subscription.auto_download_include,
            &subscription.auto_download_exclude,
            &global_prefs,
        );
        let mut added = 0usize;
        let mut skipped = 0usize;
        for episode in selected {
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

    /// Whether a subscription update check is currently in flight.
    pub fn is_checking_subscriptions(&self) -> bool {
        self.auto_checking.get()
    }

    /// Checks every subscription for episodes newer than its last check.
    /// The first check only records the newest episode; later ones download
    /// what the automatic rules accept, and every subscription gets the new
    /// episode badge.
    pub fn check_subscriptions(&self) {
        self.run_subscription_check(false);
    }

    /// Manually checks every subscription for new episodes and reports progress
    /// and outcome toasts to the user.
    pub fn check_subscriptions_now(&self) {
        self.run_subscription_check(true);
    }

    fn run_subscription_check(&self, announce: bool) {
        if self.auto_checking.get() {
            return;
        }
        let subscriptions = self.subscriptions.get().iter().cloned().collect::<Vec<_>>();
        if subscriptions.is_empty() {
            return;
        }
        self.auto_checking.set(true);
        if announce {
            self.toasts().show("正在检查新剧集…");
        }
        let state = *self;
        spawn(async move {
            let mut total_new = 0usize;
            let mut total_added = 0usize;
            let mut succeeded = 0usize;
            let mut failed = 0usize;
            for subscription in subscriptions {
                let Some(current) = state
                    .subscriptions()
                    .get(subscription.bangumi_id, subscription.group_id)
                    .cloned()
                else {
                    continue;
                };
                match crate::data::catalog::subscription_episodes(&current).await {
                    Ok(episodes) => {
                        succeeded += 1;
                        let (new_count, added) = state.apply_auto_check(current, episodes);
                        total_new += new_count;
                        total_added += added;
                    }
                    Err(_) => {
                        failed += 1;
                    }
                }
            }
            state.auto_checking.set(false);
            if total_added > 0 {
                state
                    .toasts()
                    .show(format!("自动下载：新增 {total_added} 集"));
            } else if announce {
                if total_new > 0 {
                    state.toasts().show(format!("发现 {total_new} 集新剧集"));
                } else if failed > 0 && succeeded == 0 {
                    state.toasts().show("检查新剧集失败，请稍后重试");
                } else {
                    state.toasts().show("已是最新，暂无新剧集");
                }
            }
        });
    }

    /// Judges one subscription's fetched episodes against its effective rules,
    /// returning `(new_count, added)`.
    fn apply_auto_check(
        &self,
        subscription: Subscription,
        episodes: Vec<bango_core::Episode>,
    ) -> (usize, usize) {
        let Some(latest) = episodes
            .iter()
            .filter_map(|episode| episode.published_at.clone())
            .max()
        else {
            return (0, 0);
        };
        let Some(since) = subscription.auto_since.clone() else {
            self.remember_auto_since(&subscription, latest);
            return (0, 0);
        };
        let newer_episodes: Vec<bango_core::Episode> = episodes
            .into_iter()
            .filter(|episode| {
                episode
                    .published_at
                    .as_deref()
                    .is_some_and(|published| published > since.as_str())
            })
            .collect();
        let new_count = newer_episodes.len();
        let mut added = 0usize;
        let global_prefs = self.auto_download_prefs();
        if new_count > 0 && subscription.is_auto_active(&global_prefs) {
            let folder = self.subscription_folder(&subscription);
            let local_episodes = crate::data::library::local_episode_labels(&folder);
            let selected = select_episodes_for_auto(
                &newer_episodes,
                subscription.effective_mode(),
                &subscription.auto_download_include,
                &subscription.auto_download_exclude,
                &global_prefs,
            );
            for episode in selected {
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
        (new_count, added)
    }

    /// Keeps the newest already-seen episode of an automatic subscription.
    fn remember_auto_since(&self, subscription: &Subscription, latest: String) {
        let mut all = self.subscriptions.get();
        if all.set_auto_since(subscription.bangumi_id, subscription.group_id, Some(latest)) {
            self.subscriptions.set(all.clone());
            let _ = self.keep_subscriptions(&all);
        }
    }

    /// Opens a local video or folder via the OS handler under the root owner
    /// so UI rebuilds cannot cancel the launch task.
    pub fn open_local_path(&self, path: std::path::PathBuf, is_video: bool) {
        let state = *self;
        self.root_owner.run(|| {
            spawn(async move {
                if open_path(path).await.is_err() {
                    let message = if is_video {
                        "无法播放这个视频文件"
                    } else {
                        "无法打开这个文件夹"
                    };
                    state.toasts().show(message);
                }
            });
        });
    }

    /// Writes the subscriptions document; `false` when it could not be kept.
    fn keep_subscriptions(&self, all: &Subscriptions) -> bool {
        subscription_store::encode(all)
            .map_err(|error| error.to_string())
            .and_then(|json| Storage::set_item(SUBSCRIPTIONS_KEY, json).map_err(|e| e.to_string()))
            .is_ok()
    }
}

/// Reads the subscriptions the storage holds, archiving legacy v1 Mikan
/// documents or unreadable documents aside rather than losing them.
///
/// Returns `(subscriptions, migrated_non_empty_v1)`.
pub(super) fn load_subscriptions() -> (Subscriptions, bool) {
    let Some(json) = Storage::get_item(SUBSCRIPTIONS_KEY) else {
        return (Subscriptions::new(), false);
    };
    match subscription_store::decode_document(&json) {
        Ok(DecodedSubscriptions::Current(subscriptions)) => (subscriptions, false),
        Ok(DecodedSubscriptions::LegacyV1 { had_entries }) => {
            if had_entries {
                let _ = Storage::set_item(LEGACY_V1_SUBSCRIPTIONS_KEY, json);
            }
            let empty = Subscriptions::new();
            if let Ok(encoded) = subscription_store::encode(&empty) {
                let _ = Storage::set_item(SUBSCRIPTIONS_KEY, encoded);
            }
            (empty, had_entries)
        }
        Err(_) => {
            let _ = Storage::set_item(BROKEN_SUBSCRIPTIONS_KEY, json);
            (Subscriptions::new(), false)
        }
    }
}
