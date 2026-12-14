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

/// Upgrades HTTP `.torrent` links to HTTPS to avoid redirects and plaintext
/// interception.
pub fn https_torrent_url(url: &str) -> String {
    if let Some(rest) = url.strip_prefix("http://") {
        return format!("https://{rest}");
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

/// Formats an ISO-8601 timestamp (`2026-11-21T18:08:27.109`) as `MM-DD`,
/// falling back to the trimmed input if it does not start with `YYYY-MM-DD`.
pub fn short_date(timestamp: &str) -> String {
    let trimmed = timestamp.trim();
    let bytes = trimmed.as_bytes();
    if bytes.len() >= 10
        && bytes[..4].iter().all(u8::is_ascii_digit)
        && bytes[4] == b'-'
        && bytes[5..7].iter().all(u8::is_ascii_digit)
        && bytes[7] == b'-'
        && bytes[8..10].iter().all(u8::is_ascii_digit)
    {
        trimmed[5..10].to_owned()
    } else {
        trimmed.to_owned()
    }
}

/// Formats an ISO-8601 update timestamp as `更新 MM-DD`.
pub fn updated_label(timestamp: &str) -> String {
    format!("更新 {}", short_date(timestamp))
}

/// Computes the download folder name (`<bangumi> - <group>`) using
/// filesystem-safe folder components.
pub fn subscription_folder_name(bangumi_title: &str, group_name: &str) -> String {
    format!(
        "{} - {}",
        safe_folder_name(bangumi_title),
        safe_folder_name(group_name)
    )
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

/// Effective displayed downloaded bytes for a live torrent: includes
/// in-flight received bytes before the first full piece passes SHA-1
/// verification while capping below `total_bytes` until `finished` is true.
pub fn effective_downloaded_bytes(
    progress_bytes: u64,
    fetched_in_session: u64,
    total_bytes: u64,
    finished: bool,
) -> u64 {
    if finished {
        return total_bytes.max(progress_bytes);
    }
    let raw = progress_bytes.max(fetched_in_session);
    if total_bytes > 0 {
        raw.min(total_bytes.saturating_sub(1))
    } else {
        raw
    }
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

/// Decodes a 32-character RFC 4648 Base32 string into its 40-character
/// lower-case hexadecimal info-hash representation.
fn decode_base32_btih(raw: &str) -> Option<String> {
    let bytes = raw.as_bytes();
    if bytes.len() != 32 {
        return None;
    }
    let mut vals = [0u8; 32];
    for (dst, &ch) in vals.iter_mut().zip(bytes) {
        *dst = match ch {
            b'A'..=b'Z' => ch - b'A',
            b'a'..=b'z' => ch - b'a',
            b'2'..=b'7' => ch - b'2' + 26,
            _ => return None,
        };
    }
    let mut hex = String::with_capacity(40);
    for chunk in vals.as_chunks::<8>().0 {
        let out = [
            (chunk[0] << 3) | (chunk[1] >> 2),
            (chunk[1] << 6) | (chunk[2] << 1) | (chunk[3] >> 4),
            (chunk[3] << 4) | (chunk[4] >> 1),
            (chunk[4] << 7) | (chunk[5] << 2) | (chunk[6] >> 3),
            (chunk[6] << 5) | chunk[7],
        ];
        for byte in out {
            use std::fmt::Write as _;
            let _ = write!(&mut hex, "{byte:02x}");
        }
    }
    Some(hex)
}

/// Normalizes a magnet link's `xt=urn:btih:` parameter from 32-character Base32
/// to canonical 40-character lower-case hexadecimal so every downstream tracker,
/// task key, and deduplicator sees one uniform format.
pub fn normalize_magnet_btih(magnet: &str) -> String {
    let Some(query) = magnet.strip_prefix("magnet:?") else {
        return magnet.to_owned();
    };
    let mut changed = false;
    let mut params = Vec::new();
    for parameter in query.split('&') {
        if let Some((name, value)) = parameter.split_once('=')
            && name.eq_ignore_ascii_case("xt")
            && let Some(prefix) = value.get(..9)
            && prefix.eq_ignore_ascii_case("urn:btih:")
            && let Some(hex) = decode_base32_btih(&value[9..])
        {
            changed = true;
            params.push(format!("{name}={prefix}{hex}"));
            continue;
        }
        params.push(parameter.to_owned());
    }
    if changed {
        format!("magnet:?{}", params.join("&"))
    } else {
        magnet.to_owned()
    }
}

/// The info hash of a magnet link (`xt=urn:btih:<hex|base32>`), normalized to
/// lower-case 40-char hexadecimal.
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
        if let Some(hex) = decode_base32_btih(hash) {
            return Some(hex);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_hex_and_base32_magnet_info_hash() {
        let upper = "magnet:?dn=Test&xt=urn:btih:0123456789ABCDEF0123456789ABCDEF01234567";
        assert_eq!(
            magnet_info_hash(upper).as_deref(),
            Some("0123456789abcdef0123456789abcdef01234567")
        );
        assert_eq!(
            magnet_info_hash("magnet:?xt=urn:btih:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA").as_deref(),
            Some("0000000000000000000000000000000000000000")
        );
        // Standard RFC 4648 32-char Base32 BTIH decodes to the canonical 40-char lowercase hex hash.
        assert_eq!(
            magnet_info_hash("magnet:?xt=urn:btih:6PEKWTKYEMWUY5M2YDCV23YSSWHJTSTI").as_deref(),
            Some("f3c8ab4d58232d4c759ac0c55d6f12958e99ca68")
        );
        assert_eq!(
            normalize_magnet_btih(
                "magnet:?xt=urn:btih:6PEKWTKYEMWUY5M2YDCV23YSSWHJTSTI&tr=https://example.com"
            ),
            "magnet:?xt=urn:btih:f3c8ab4d58232d4c759ac0c55d6f12958e99ca68&tr=https://example.com"
        );
        // Invalid base32 chars ('0', '1', '8', '9') and wrong lengths return None.
        assert_eq!(
            magnet_info_hash("magnet:?xt=urn:btih:0189AAAAAAAAAAAAAAAAAAAAAAAAAAAA"),
            None
        );
        assert_eq!(magnet_info_hash("magnet:?xt=urn:btih:ABC"), None);
        assert_eq!(magnet_info_hash("https://example.com/a.torrent"), None);
    }

    #[test]
    fn extracts_display_name_and_formats_metrics() {
        assert_eq!(
            magnet_display_name("magnet:?xt=urn:btih:abc&dn=My+Anime+01").as_deref(),
            Some("My Anime 01")
        );
        assert_eq!(format_percent(0.999), "99%");
        assert_eq!(format_percent(1.0), "100%");
        assert_eq!(format_size(512), "512 B");
        assert_eq!(format_size(2048), "2 KB");
        assert_eq!(format_size(3 * 1024 * 1024 / 2), "1.5 MB");
        assert_eq!(format_rate(1536 * 1024), "1.5 MB/s");
        assert_eq!(format_eta(0, 100), None);
        assert_eq!(format_eta(100, 0), None);
        assert_eq!(format_eta(45, 1).as_deref(), Some("剩 45 秒"));
        assert_eq!(format_eta(125, 1).as_deref(), Some("剩 2 分 05 秒"));
        assert_eq!(format_eta(3665, 1).as_deref(), Some("剩 1 小时 01 分"));
        assert_eq!(
            effective_downloaded_bytes(0, 1_500_000, 400_000_000, false),
            1_500_000
        );
        assert_eq!(
            effective_downloaded_bytes(200_000_000, 5_000_000, 400_000_000, false),
            200_000_000
        );
        assert_eq!(
            effective_downloaded_bytes(0, 400_000_000, 400_000_000, false),
            399_999_999
        );
        assert_eq!(
            effective_downloaded_bytes(399_000_000, 1_000_000, 400_000_000, true),
            400_000_000
        );
    }

    #[test]
    fn sanitizes_paths_and_sorts_naturally() {
        assert_eq!(safe_folder_name("a/b:c*d?e\"f<g>h|i..."), "abcdefghi");
        assert_eq!(safe_folder_name("///..."), "download");
        assert_eq!(safe_folder_name(&"x".repeat(100)).chars().count(), 80);
        assert_eq!(
            subscription_folder_name("葬送的芙莉莲", "樱都/字幕组"),
            "葬送的芙莉莲 - 樱都字幕组"
        );
        assert!(is_video_file(Path::new("ep01.MKV")));
        assert!(!is_video_file(Path::new("poster.jpg")));

        let root = Path::new("/tmp/dl");
        assert_eq!(
            safe_task_file_path(root, Path::new("sub/ep01.mkv")),
            Some(PathBuf::from("/tmp/dl/sub/ep01.mkv"))
        );
        assert_eq!(safe_task_file_path(root, Path::new("../etc/passwd")), None);
        assert_eq!(safe_task_file_path(root, Path::new("/etc/passwd")), None);

        assert_eq!(natural_name_cmp("Ep2.mkv", "Ep10.mkv"), Ordering::Less);
        assert_eq!(natural_name_cmp("ep02", "EP2"), Ordering::Equal);
    }

    #[test]
    fn roundtrips_history_and_task_meta_and_formats_dates() {
        let records = vec![CompletedRecord {
            hash: "0123".to_owned(),
            title: "Test".to_owned(),
            output_dir: PathBuf::from("/tmp/out"),
            video_files: vec![PathBuf::from("/tmp/out/01.mkv")],
        }];
        let json = encode_history(&records).expect("encodes history");
        assert_eq!(decode_history(&json).expect("decodes history"), records);
        assert!(decode_history(r#"{"version":99,"entries":[]}"#).is_err());

        let meta = TaskMeta::new("Ep 01", PathBuf::from("/tmp/ep"));
        let bytes = encode_task_meta(&meta).expect("encodes meta");
        assert_eq!(decode_task_meta(&bytes), Some(meta));

        assert_eq!(
            https_torrent_url("http://example.com/Download/1.torrent"),
            "https://example.com/Download/1.torrent"
        );
        assert_eq!(short_date("2026-11-21T18:08:27.109"), "11-21");
        assert_eq!(updated_label("2026-11-21T18:08:27.109"), "更新 11-21");
        assert_eq!(short_date("更新至第 28 话"), "更新至第 28 话");
    }
}
