//! The download engine: one librqbit session, on a thread of its own, and
//! a snapshot the interface polls.
//!
//! The engine never touches UI types. It publishes [`Snapshot`]s through a
//! mutex; the app polls them from a timer (only while started) and moves them
//! into signals. Business metadata (display title and output folder) is
//! persisted beside the session so tasks retain their names and playable paths
//! across restarts.

mod engine;
mod history;
mod meta;

use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use bango_core::download::{CompletedRecord, TaskState, TaskView, magnet_info_hash};
use nsh_core::element::Owner;
use nsh_core::prelude::*;
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};

use crate::ui::toast::Toasts;
use engine::{Command, run, state_rank};
use history::{load_history, save_history, verify_completed_records};

pub use history::VerifiedCompleted;

/// How long an optimistic `Fetching` placeholder stays visible before yielding
/// to the engine's snapshot if the engine hasn't reported it yet.
const OPTIMISTIC_TTL: Duration = Duration::from_secs(3);

/// What the engine did, for the interface to say.
#[derive(Debug, Default)]
pub struct Snapshot {
    /// Every task, sorted with active tasks first and then by title.
    pub tasks: Vec<TaskView>,
    /// What happened since the last poll, oldest first.
    pub notices: Vec<String>,
    /// Why the engine is not running, when it failed to start.
    pub error: Option<String>,
}

/// The app's handle on the download engine.
///
/// Owns the command channel and the shared snapshot; starts automatically on
/// launch if a previous session exists, otherwise lazily on the first download.
#[derive(Clone, Copy)]
pub struct Downloads {
    root_owner: Owner,
    sender: Stored<Option<UnboundedSender<Command>>>,
    snapshot: Stored<Option<Arc<Mutex<Snapshot>>>>,
    started: Signal<bool>,
    tasks: Signal<Vec<TaskView>>,
    optimistic: Stored<HashMap<String, (Instant, TaskView)>>,
    completed: Signal<HashMap<String, CompletedRecord>>,
    verified_completed: Signal<HashMap<String, VerifiedCompleted>>,
    error: Signal<Option<SharedString>>,
    /// The upload limit to apply when the engine starts (it starts lazily).
    upload_limit: Stored<Option<u32>>,
}

impl Default for Downloads {
    fn default() -> Self {
        Self {
            root_owner: Owner::current(),
            sender: stored(None),
            snapshot: stored(None),
            started: signal(false),
            upload_limit: stored(None),
            tasks: signal(Vec::new()),
            optimistic: stored(HashMap::new()),
            completed: signal(load_history()),
            verified_completed: signal(HashMap::new()),
            error: signal(None),
        }
    }
}

impl Downloads {
    /// Verifies completed download records on disk off the UI thread so row
    /// lookups never perform synchronous filesystem `stat` calls.
    pub fn verify_history_in_background(&self) {
        let history = self.completed.get_untracked();
        if history.is_empty() {
            return;
        }
        let verified_signal = self.verified_completed;
        spawn(async move {
            if let Ok(verified) = blocking(move || verify_completed_records(history)).await {
                verified_signal.update(|current| {
                    for (hash, entry) in verified {
                        current.entry(hash).or_insert(entry);
                    }
                });
            }
        });
    }

    /// Starts the engine immediately when a previous persisted session already
    /// exists on disk, so interrupted or completed downloads reappear after restart.
    pub fn restore_if_present(&self) {
        let Some(base) = data_dir().map(|dir| dir.join("torrents")) else {
            return;
        };
        let session_dir = base.join("session");
        let has_saved = std::fs::read_dir(&session_dir)
            .map(|mut entries| entries.next().is_some())
            .unwrap_or(false);
        if has_saved {
            self.start();
        }
    }

    /// Whether the download engine thread has been started.
    pub fn is_started(&self) -> bool {
        self.started.get()
    }

    /// The tasks of the last poll.
    pub fn tasks(&self) -> Vec<TaskView> {
        self.tasks.get()
    }

    /// Tasks that are still in progress (fetching, downloading, paused, or failed).
    /// Completed tasks are omitted from the downloads center and continue seeding silently.
    pub fn active_tasks(&self) -> Vec<TaskView> {
        self.tasks.with(|tasks| {
            tasks
                .iter()
                .filter(|task| !matches!(task.state, TaskState::Completed | TaskState::Cancelled))
                .cloned()
                .collect()
        })
    }

    /// Looks up a single task by its info hash.
    pub fn task_by_id(&self, id: &str) -> Option<TaskView> {
        self.tasks
            .with(|tasks| tasks.iter().find(|task| task.id == id).cloned())
    }

    /// Number of completed tasks silently seeding in the background.
    pub fn seeding_count(&self) -> usize {
        self.tasks.with(|tasks| {
            tasks
                .iter()
                .filter(|task| task.state == TaskState::Completed)
                .count()
        })
    }

    /// Looks up a task matching `magnet` by its info hash.
    pub fn task_for_magnet(&self, magnet: &str) -> Option<TaskView> {
        let hash = magnet_info_hash(magnet)?;
        self.tasks
            .with(|tasks| tasks.iter().find(|task| task.id == hash).cloned())
    }

    /// Looks up a previously completed download for `magnet` whose verified
    /// files existed on disk (zero filesystem I/O on the UI thread).
    pub fn completed_for_magnet(&self, magnet: &str) -> Option<VerifiedCompleted> {
        let hash = magnet_info_hash(magnet)?;
        self.verified_completed
            .with(|history| history.get(&hash).cloned())
    }

    /// Whether `magnet` is already recorded in the persistent completed download
    /// ledger (`downloads.history`), regardless of whether its local video files
    /// have been deleted afterwards.
    pub fn has_completed_magnet(&self, magnet: &str) -> bool {
        let Some(hash) = magnet_info_hash(magnet) else {
            return false;
        };
        self.completed
            .with_untracked(|history| history.contains_key(&hash))
    }

    /// Number of currently active (fetching or downloading) tasks.
    pub fn active_count(&self) -> usize {
        self.tasks
            .with(|tasks| tasks.iter().filter(|task| task.state.is_active()).count())
    }

    /// Combined download speed across all downloading tasks (bytes/s).
    pub fn total_download_rate(&self) -> u64 {
        self.tasks.with(|tasks| {
            tasks
                .iter()
                .filter(|task| task.state == TaskState::Downloading)
                .map(|task| task.download_rate)
                .sum()
        })
    }

    /// Why the engine is not running, if it failed.
    pub fn error(&self) -> Option<SharedString> {
        self.error.get()
    }

    /// Queues `magnet` for download under `title`, into `dir`.
    pub fn add(&self, title: impl Into<String>, magnet: impl Into<String>, dir: PathBuf) {
        self.add_episode(title, magnet, None, dir);
    }

    /// Queues an episode for download, preferring direct `.torrent` fetch when
    /// `torrent_url` is available and falling back to `magnet`.
    pub fn add_episode(
        &self,
        title: impl Into<String>,
        magnet: impl Into<String>,
        torrent_url: Option<String>,
        dir: PathBuf,
    ) {
        let title = title.into();
        let magnet = magnet.into();
        if let Some(hash) = magnet_info_hash(&magnet) {
            let already_listed = self
                .tasks
                .with_untracked(|tasks| tasks.iter().any(|t| t.id == hash));
            if !already_listed {
                let placeholder = TaskView {
                    id: hash.clone(),
                    title: title.clone(),
                    progress: 0.0,
                    download_rate: 0,
                    upload_rate: 0,
                    downloaded: 0,
                    total: 0,
                    peers: 0,
                    peers_seen: 0,
                    peers_connecting: 0,
                    state: TaskState::Fetching,
                    output_dir: Some(dir.clone()),
                    video_files: Vec::new(),
                    error: None,
                };
                self.optimistic.with(|map| {
                    map.insert(hash, (Instant::now(), placeholder.clone()));
                });
                self.tasks.update(|tasks| {
                    tasks.push(placeholder);
                    tasks.sort_by(|left, right| {
                        state_rank(left.state)
                            .cmp(&state_rank(right.state))
                            .then_with(|| left.title.cmp(&right.title))
                    });
                });
            }
        }
        self.start();
        if let Some(sender) = self.sender.get() {
            let _ = sender.send(Command::Add {
                title,
                magnet,
                torrent_url,
                dir,
            });
        }
    }

    /// Queues a `.torrent` file's bytes for download under `title`.
    pub fn add_torrent(&self, title: impl Into<String>, bytes: Vec<u8>, dir: PathBuf) {
        self.start();
        if let Some(sender) = self.sender.get() {
            let _ = sender.send(Command::AddTorrent {
                title: title.into(),
                bytes,
                dir,
            });
        }
    }

    /// Limits what all tasks send to other peers, in bytes per second;
    /// `None` leaves uploading unlimited. Seeding goes on either way.
    pub fn set_upload_limit(&self, bytes_per_second: Option<u32>) {
        self.upload_limit.replace(bytes_per_second);
        if let Some(sender) = self.sender.get() {
            let _ = sender.send(Command::SetUploadLimit { bytes_per_second });
        }
    }

    /// Combined upload speed across all tasks (bytes/s).
    pub fn total_upload_rate(&self) -> u64 {
        self.tasks
            .with(|tasks| tasks.iter().map(|task| task.upload_rate).sum())
    }

    /// Pauses the task `id`.
    pub fn pause(&self, id: &str) {
        if let Some(sender) = self.sender.get() {
            let _ = sender.send(Command::Pause { id: id.to_owned() });
        }
    }

    /// Resumes the task `id`.
    pub fn resume(&self, id: &str) {
        if let Some(sender) = self.sender.get() {
            let _ = sender.send(Command::Resume { id: id.to_owned() });
        }
    }

    /// Removes the task `id` from the session, keeping its files.
    pub fn forget(&self, id: &str) {
        if let Some(sender) = self.sender.get() {
            let _ = sender.send(Command::Forget { id: id.to_owned() });
        }
    }

    /// Cancels the task `id` (an info hash), deleting its files.
    pub fn cancel(&self, id: &str, toasts: Toasts) {
        self.optimistic.with(|map| {
            map.remove(id);
        });
        self.remove_history_entry(id, toasts);
        if let Some(sender) = self.sender.get() {
            let _ = sender.send(Command::Cancel { id: id.to_owned() });
        }
    }

    /// Stops any tasks writing inside `folder` and deletes `folder`.
    pub fn remove_folder(&self, folder: PathBuf, toasts: Toasts) {
        self.remove_history_under(&folder, toasts);
        if let Some(sender) = self.sender.get() {
            let _ = sender.send(Command::RemoveFolder { folder });
        } else {
            self.root_owner.run(|| {
                spawn(async move {
                    let result = blocking(move || std::fs::remove_dir_all(&folder)).await;
                    match result {
                        Ok(Ok(())) => toasts.show("已删除对应的下载文件夹"),
                        Ok(Err(error)) if error.kind() == std::io::ErrorKind::NotFound => {}
                        _ => toasts.show("订阅已取消，但下载文件夹未能删除"),
                    }
                });
            });
        }
    }

    /// Reads the engine's snapshot for the interface: tasks, notices and a
    /// startup error. Called from a timer while the engine is running.
    pub fn refresh(&self, toasts: Toasts) {
        let Some(snapshot) = self.snapshot.get() else {
            return;
        };
        let (mut tasks, notices, error) = {
            let mut snapshot = snapshot
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            (
                snapshot.tasks.clone(),
                std::mem::take(&mut snapshot.notices),
                snapshot.error.clone(),
            )
        };
        let now = Instant::now();
        self.optimistic.with(|map| {
            if map.is_empty() {
                return;
            }
            let present: HashSet<&str> = tasks.iter().map(|t| t.id.as_str()).collect();
            map.retain(|id, (created, _)| {
                !present.contains(id.as_str())
                    && now.saturating_duration_since(*created) < OPTIMISTIC_TTL
            });
            if !map.is_empty() {
                for (_, task) in map.values() {
                    tasks.push(task.clone());
                }
                tasks.sort_by(|left, right| {
                    state_rank(left.state)
                        .cmp(&state_rank(right.state))
                        .then_with(|| left.title.cmp(&right.title))
                });
            }
        });
        self.record_completed(&tasks, toasts);
        if self.tasks.get_untracked() != tasks {
            self.tasks.set(tasks);
        }
        if self.error.get_untracked().is_none()
            && let Some(error) = error
        {
            self.error.set(Some(SharedString::from(error)));
        }
        for notice in notices {
            toasts.show(notice);
        }
    }

    /// Persists any newly completed tasks into the local download ledger and
    /// caches their verified playable targets in memory.
    fn record_completed(&self, tasks: &[TaskView], toasts: Toasts) {
        let mut changed = false;
        let mut history = self.completed.get_untracked();
        let mut newly_verified = Vec::new();
        for task in tasks {
            if task.state != TaskState::Completed {
                continue;
            }
            let Some(output_dir) = task.output_dir.clone() else {
                continue;
            };
            let record = CompletedRecord {
                hash: task.id.clone(),
                title: task.title.clone(),
                output_dir,
                video_files: task.video_files.clone(),
            };
            if history.get(&task.id) != Some(&record) {
                newly_verified.push((
                    task.id.clone(),
                    VerifiedCompleted::from_engine_record(record.clone()),
                ));
                history.insert(task.id.clone(), record);
                changed = true;
            }
        }
        if changed {
            if !save_history(&history) {
                toasts.show("下载记录未能保存");
            }
            self.completed.set(history);
            self.verified_completed.update(|verified| {
                for (hash, entry) in newly_verified {
                    verified.insert(hash, entry);
                }
            });
        }
    }

    fn remove_history_entry(&self, hash: &str, toasts: Toasts) {
        let mut history = self.completed.get_untracked();
        if history.remove(hash).is_some() {
            if !save_history(&history) {
                toasts.show("下载记录未能保存");
            }
            self.completed.set(history);
        }
        self.verified_completed.update(|verified| {
            verified.remove(hash);
        });
    }

    fn remove_history_under(&self, folder: &Path, toasts: Toasts) {
        let mut history = self.completed.get_untracked();
        let before = history.len();
        history.retain(|_, record| !record.output_dir.starts_with(folder));
        if history.len() != before {
            if !save_history(&history) {
                toasts.show("下载记录未能保存");
            }
            self.completed.set(history);
        }
        self.verified_completed.update(|verified| {
            verified.retain(|_, entry| !entry.record.output_dir.starts_with(folder));
        });
    }

    /// Starts the engine thread on first use.
    fn start(&self) {
        if self.sender.get().is_some() {
            return;
        }
        let base = data_dir()
            .unwrap_or_else(std::env::temp_dir)
            .join("torrents");
        let snapshot = Arc::new(Mutex::new(Snapshot::default()));
        let (sender, receiver) = unbounded_channel();
        self.snapshot.replace(Some(snapshot.clone()));
        let upload_limit = self.upload_limit.get();
        if upload_limit.is_some() {
            let _ = sender.send(Command::SetUploadLimit {
                bytes_per_second: upload_limit,
            });
        }
        let initial_completed: HashSet<String> =
            self.completed.get_untracked().keys().cloned().collect();
        self.sender.replace(Some(sender));
        self.started.set(true);
        std::thread::spawn(move || run(base, receiver, snapshot, initial_completed));
    }
}
