//! Completed-download ledger persisted in NSH `Storage` and its off-UI-thread
//! disk verification cache.

use std::{collections::HashMap, path::PathBuf};

use bango_core::download::{CompletedRecord, decode_history, encode_history};
use nsh_core::storage::Storage;

/// Storage key for the completed-downloads ledger.
const HISTORY_KEY: &str = "downloads.history";
/// Where an unreadable history document is kept instead of being overwritten.
const BROKEN_HISTORY_KEY: &str = "downloads.history.broken";

/// A completed download record whose target path on disk has already been
/// verified off the UI thread.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedCompleted {
    pub record: CompletedRecord,
    pub target: PathBuf,
    pub single_video: bool,
}

impl VerifiedCompleted {
    /// Builds a verified entry directly from freshly completed engine output
    /// (where `video_files` were already checked on the engine thread).
    pub(super) fn from_engine_record(record: CompletedRecord) -> Self {
        let single_video = record.video_files.len() == 1;
        let target = record
            .video_files
            .first()
            .cloned()
            .unwrap_or_else(|| record.output_dir.clone());
        Self {
            record,
            target,
            single_video,
        }
    }
}

/// Checks each completed record's files/output directory on disk (must run on a
/// blocking worker thread, never on the UI thread).
pub(super) fn verify_completed_records(
    history: HashMap<String, CompletedRecord>,
) -> HashMap<String, VerifiedCompleted> {
    let mut verified = HashMap::with_capacity(history.len());
    for (hash, record) in history {
        let existing_videos: Vec<PathBuf> = record
            .video_files
            .iter()
            .filter(|path| path.is_file())
            .cloned()
            .collect();
        let target = if !record.video_files.is_empty() {
            existing_videos.first().cloned()
        } else if record.output_dir.exists() {
            Some(record.output_dir.clone())
        } else {
            None
        };
        if let Some(target) = target {
            verified.insert(
                hash,
                VerifiedCompleted {
                    single_video: existing_videos.len() == 1,
                    record,
                    target,
                },
            );
        }
    }
    verified
}

/// Loads the completed-downloads ledger from NSH storage, setting aside any
/// unreadable document instead of overwriting it.
pub(super) fn load_history() -> HashMap<String, CompletedRecord> {
    let Some(json) = Storage::get_item(HISTORY_KEY) else {
        return HashMap::new();
    };
    match decode_history(&json) {
        Ok(entries) => entries
            .into_iter()
            .map(|record| (record.hash.clone(), record))
            .collect(),
        Err(_) => {
            let _ = Storage::set_item(BROKEN_HISTORY_KEY, json);
            HashMap::new()
        }
    }
}

/// Saves the completed-downloads ledger to NSH storage; returns `false` if
/// serialization or storage write fails.
pub(super) fn save_history(history: &HashMap<String, CompletedRecord>) -> bool {
    let mut entries: Vec<CompletedRecord> = history.values().cloned().collect();
    entries.sort_by(|a, b| a.hash.cmp(&b.hash));
    match encode_history(&entries) {
        Ok(json) => Storage::set_item(HISTORY_KEY, json).is_ok(),
        Err(_) => false,
    }
}
