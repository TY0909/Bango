//! Downloads as the interface shows them: a task's state, pure file helpers
//! and the numbers around them.
//!
//! Nothing here talks to the engine: the app polls a snapshot and formats
//! it with these functions, which are pure and testable without a network.

use std::{
    cmp::Ordering,
    fmt,
    path::{Component, Path, PathBuf},
};

use serde::{Deserialize, Serialize};

/// Persisted display metadata for one download task (`<base>/meta/<hash>.json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskMeta {
    /// Document format version (currently `1`).
    #[serde(default = "default_meta_version")]
    pub version: u32,
    /// The display title shown in the downloads list.
    pub title: String,
    /// The folder where this torrent's files were placed.
    pub output_dir: PathBuf,
}

const fn default_meta_version() -> u32 {
    1
}

impl TaskMeta {
    /// Creates a version-1 metadata record.
    pub fn new(title: impl Into<String>, output_dir: PathBuf) -> Self {
        Self {
            version: 1,
            title: title.into(),
            output_dir,
        }
    }
}

/// Encodes [`TaskMeta`] to UTF-8 JSON bytes.
pub fn encode_task_meta(meta: &TaskMeta) -> Option<Vec<u8>> {
    serde_json::to_vec(meta).ok()
}

/// Decodes [`TaskMeta`] from UTF-8 JSON bytes.
pub fn decode_task_meta(bytes: &[u8]) -> Option<TaskMeta> {
    serde_json::from_slice(bytes).ok()
}

/// Upgrades HTTP `.torrent` links on the catalog host to HTTPS to avoid
/// redirects and plaintext interception.
pub fn https_torrent_url(url: &str) -> String {
    if let Some(host) = crate::api::BASE_URL.strip_prefix("https://") {
        let insecure_prefix = format!("http://{host}/");
        if let Some(rest) = url.strip_prefix(&insecure_prefix) {
            return format!("{}/{rest}", crate::api::BASE_URL);
        }
    }
    url.to_owned()
}

/// Document version for [`CompletedHistory`].
pub const HISTORY_VERSION: u32 = 1;

/// One completed download remembered after its session record is cleared.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompletedRecord {
    /// Lower-case hex info hash.
    pub hash: String,
    /// Release title.
    pub title: String,
    /// Directory the torrent was saved into.
    pub output_dir: PathBuf,
    /// Video files produced by this torrent, in natural order.
    #[serde(default)]
    pub video_files: Vec<PathBuf>,
}

impl CompletedRecord {
    /// Returns the first existing video file on disk, or `output_dir` when
    /// this torrent had no recorded video files and the directory still exists.
    pub fn existing_target(&self) -> Option<PathBuf> {
        if !self.video_files.is_empty() {
            self.video_files.iter().find(|path| path.is_file()).cloned()
        } else if self.output_dir.exists() {
            Some(self.output_dir.clone())
        } else {
            None
        }
    }

    /// Number of recorded video files that still exist on disk.
    pub fn existing_video_count(&self) -> usize {
        self.video_files
            .iter()
            .filter(|path| path.is_file())
            .count()
    }
}

/// Versioned list of completed downloads persisted in NSH `Storage`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompletedHistory {
    /// Document format version.
    #[serde(default = "default_meta_version")]
    pub version: u32,
    /// Completed records, keyed uniquely by `hash`.
    #[serde(default)]
    pub entries: Vec<CompletedRecord>,
}

/// Encodes [`CompletedHistory`] to a JSON string.
pub fn encode_history(entries: &[CompletedRecord]) -> Result<String, serde_json::Error> {
    serde_json::to_string(&CompletedHistory {
        version: HISTORY_VERSION,
        entries: entries.to_vec(),
    })
}

/// Decodes [`CompletedHistory`] from a JSON string, refusing newer versions.
pub fn decode_history(json: &str) -> Result<Vec<CompletedRecord>, serde_json::Error> {
    let doc: CompletedHistory = serde_json::from_str(json)?;
    if doc.version > HISTORY_VERSION {
        return Err(serde::de::Error::custom(format!(
            "download history from version {} (this app reads up to {HISTORY_VERSION})",
            doc.version
        )));
    }
    Ok(doc.entries)
}

/// The `dn` (display name) of a magnet link, when it has one.
pub fn magnet_display_name(url: &str) -> Option<String> {
    let query = url.strip_prefix("magnet:?")?;
    query.split('&').find_map(|parameter| {
        let value = parameter.strip_prefix("dn=")?;
        (!value.is_empty()).then(|| value.replace('+', " "))
    })
}

/// Where a task is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskState {
    /// Metadata is being fetched; no progress is known yet.
    Fetching,
    /// Downloading or seeding.
    Downloading,
    /// Paused by the user.
    Paused,
    /// Every file is there.
    Completed,
    /// The engine failed on it.
    Failed,
    /// The user cancelled it; it is leaving.
    Cancelled,
}

impl TaskState {
    /// The label the interface shows.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Fetching => "获取信息",
            Self::Downloading => "下载中",
            Self::Paused => "已暂停",
            Self::Completed => "已完成",
            Self::Failed => "失败",
            Self::Cancelled => "已取消",
        }
    }

    /// Whether the task is currently fetching metadata or transferring data.
    pub const fn is_active(self) -> bool {
        matches!(self, Self::Fetching | Self::Downloading)
    }
}

/// One task of the engine's snapshot.
#[derive(Debug, Clone, PartialEq)]
pub struct TaskView {
    /// The info hash, lower-case hex: the task's stable id.
    pub id: String,
    /// The release's title.
    pub title: String,
    /// From 0 to 1.
    pub progress: f64,
    /// Bytes per second.
    pub download_rate: u64,
    /// Bytes already downloaded.
    pub downloaded: u64,
    /// The torrent's size in bytes, once known.
    pub total: u64,
    /// Bytes per second sent to other peers (seeding included).
    pub upload_rate: u64,
    /// Number of currently connected live peers.
    pub peers: usize,
    /// Total peers discovered from trackers, DHT, PEX, and LSD.
    pub peers_seen: usize,
    /// Peers currently in TCP/uTP handshake.
    pub peers_connecting: usize,
    /// Where it is.
    pub state: TaskState,
    /// Directory where the torrent's files are written, when known.
    pub output_dir: Option<PathBuf>,
    /// Existing video files inside `output_dir`, sorted naturally, once completed.
    pub video_files: Vec<PathBuf>,
    /// Failure reason when `state == TaskState::Failed`.
    pub error: Option<String>,
}

/// `0.375` as `37%`.
pub fn format_percent(progress: f64) -> String {
    // Floored, as progress bars are: 99.9% still needs its last byte.
    format!("{:.0}%", (progress.clamp(0.0, 1.0) * 100.0).floor())
}

/// `1536` as `1.5 MB/s`.
pub fn format_rate(bytes_per_second: u64) -> String {
    format!("{}/s", format_size(bytes_per_second))
}

/// Estimates remaining download time from `remaining_bytes` and `bytes_per_second`.
pub fn format_eta(remaining_bytes: u64, bytes_per_second: u64) -> Option<String> {
    if remaining_bytes == 0 || bytes_per_second == 0 {
        return None;
    }
    let secs = remaining_bytes.div_ceil(bytes_per_second);
    if secs < 60 {
        Some(format!("剩 {secs} 秒"))
    } else if secs < 3600 {
        let mins = secs / 60;
        let rem = secs % 60;
        Some(format!("剩 {mins} 分 {rem:02} 秒"))
    } else if secs < 86_400 {
        let hours = secs / 3600;
        let mins = (secs % 3600) / 60;
        Some(format!("剩 {hours} 小时 {mins:02} 分"))
    } else {
        None
    }
}

/// Bytes as the interface prints them (`1.5 MB`).
pub fn format_size(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let size = bytes as f64;
    if size >= GB {
        format!("{:.1} GB", size / GB)
    } else if size >= MB {
        format!("{:.1} MB", size / MB)
    } else if size >= KB {
        format!("{:.0} KB", size / KB)
    } else {
        format!("{bytes} B")
    }
}

/// The info hash of a magnet link (`xt=urn:btih:<hex>`), lower-case.
///
/// `None` for a link without one, or with a base32 hash: the app only
/// keys tasks by the hexadecimal info-hash form.
pub fn magnet_info_hash(magnet: &str) -> Option<String> {
    let query = magnet.strip_prefix("magnet:?")?;
    for parameter in query.split('&') {
        let Some((name, value)) = parameter.split_once('=') else {
            continue;
        };
        if !name.eq_ignore_ascii_case("xt") {
            continue;
        }
        let Some(prefix) = value.get(..9) else {
            continue;
        };
        if !prefix.eq_ignore_ascii_case("urn:btih:") {
            continue;
        }
        let hash = &value[9..];
        if hash.len() == 40 && hash.chars().all(|c| c.is_ascii_hexdigit()) {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

/// A file-system-safe folder name for `title`: no separators or characters
/// the platforms refuse, at most 80 characters, never empty.
pub fn safe_folder_name(title: &str) -> String {
    let mut name = String::with_capacity(title.len());
    for character in title.chars() {
        let safe = !matches!(
            character,
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '\0'
        );
        if safe && !character.is_control() {
            name.push(character);
        }
    }
    let name = name.trim().trim_end_matches('.').trim();
    let name: String = name.chars().take(80).collect();
    if name.is_empty() {
        "download".to_owned()
    } else {
        name
    }
}

/// Whether `path` has a common anime video file extension.
pub fn is_video_file(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "mkv" | "mp4" | "avi" | "mov" | "webm" | "ts" | "m2ts" | "flv" | "wmv" | "m4v"
    )
}

/// Joins a torrent-relative path onto `root`, rejecting absolute paths or `..` escapes.
pub fn safe_task_file_path(root: &Path, relative: &Path) -> Option<PathBuf> {
    let mut out = root.to_path_buf();
    for component in relative.components() {
        match component {
            Component::Normal(part) => out.push(part),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    (out != root).then_some(out)
}

/// Natural, case-insensitive name comparison so `Ep2` sorts before `Ep10`.
pub fn natural_name_cmp(left: &str, right: &str) -> Ordering {
    let mut left = left.chars().peekable();
    let mut right = right.chars().peekable();
    loop {
        match (left.peek().copied(), right.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(a), Some(b)) if a.is_ascii_digit() && b.is_ascii_digit() => {
                let mut left_run = String::new();
                while let Some(c) = left.peek().copied().filter(|c| c.is_ascii_digit()) {
                    left_run.push(c);
                    left.next();
                }
                let mut right_run = String::new();
                while let Some(c) = right.peek().copied().filter(|c| c.is_ascii_digit()) {
                    right_run.push(c);
                    right.next();
                }
                let lnum = left_run.trim_start_matches('0');
                let rnum = right_run.trim_start_matches('0');
                let ord = lnum.len().cmp(&rnum.len()).then_with(|| lnum.cmp(rnum));
                if ord != Ordering::Equal {
                    return ord;
                }
            }
            (Some(a), Some(b)) => {
                let lc = a.to_lowercase().next().unwrap_or(a);
                let rc = b.to_lowercase().next().unwrap_or(b);
                if lc != rc {
                    return lc.cmp(&rc);
                }
                left.next();
                right.next();
            }
        }
    }
}

impl fmt::Display for TaskState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}
