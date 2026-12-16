//! What is already on disk: the playable files under a subscription's
//! download folder.

use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};

use bango_core::{
    download::{is_video_file, natural_name_cmp},
    release::{compare_episode_names, parse_release},
};

/// Parsed episode labels (e.g. `"第 09 话"`) for video files already on disk
/// under `folder`.
pub fn local_episode_labels(folder: &Path) -> HashSet<String> {
    local_episode_state(folder).0
}

/// Scans `folder` once and returns `(episode_labels, has_unnumbered_video)` so
/// callers can skip both numbered episodes and unnumbered movies/OVAs already on disk.
pub fn local_episode_state(folder: &Path) -> (HashSet<String>, bool) {
    let mut labels = HashSet::new();
    let mut has_unnumbered_video = false;
    for entry in downloaded_entries(folder) {
        if !entry.is_video {
            continue;
        }
        match parse_release(&entry.name).episode {
            Some(ep) => {
                labels.insert(ep);
            }
            None => {
                has_unnumbered_video = true;
            }
        }
    }
    (labels, has_unnumbered_video)
}

/// One row of a subscription's downloaded list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DownloadedEntry {
    /// What the row shows: the video's file name, or the release folder's
    /// name while it holds no video yet.
    pub name: String,
    /// What pressing the row opens: the video, or the folder.
    pub path: PathBuf,
    /// The folder the video sits in.
    pub folder: PathBuf,
    /// Whether `path` is a playable video.
    pub is_video: bool,
}

/// The videos under `folder` (directly or in its release folders), each
/// release folder without a video standing for itself, sorted in ascending
/// episode order.
pub fn downloaded_entries(folder: &Path) -> Vec<DownloadedEntry> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut dirs = Vec::new();
    let mut videos = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            dirs.push(path);
        } else if kind.is_file() && is_video_file(&path) {
            videos.push(path);
        }
    }
    sort_by_name(&mut dirs);
    sort_by_name(&mut videos);

    let mut result = videos
        .into_iter()
        .map(|video| video_entry(video, folder.to_path_buf()))
        .collect::<Vec<_>>();
    for dir in dirs {
        let mut inside = Vec::new();
        collect_videos(&dir, &mut inside);
        if inside.is_empty() {
            let name = file_name(&dir);
            result.push(DownloadedEntry {
                name,
                path: dir.clone(),
                folder: dir,
                is_video: false,
            });
            continue;
        }
        sort_by_name(&mut inside);
        result.extend(
            inside
                .into_iter()
                .map(|video| video_entry(video, dir.clone())),
        );
    }
    result.sort_by(|a, b| compare_episode_names(&a.name, &b.name));
    result
}

fn video_entry(path: PathBuf, folder: PathBuf) -> DownloadedEntry {
    let name = file_name(&path);
    DownloadedEntry {
        name,
        path,
        folder,
        is_video: true,
    }
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn sort_by_name(paths: &mut [PathBuf]) {
    paths.sort_by(|a, b| natural_name_cmp(&file_name(a), &file_name(b)));
}

/// Every video below `dir`.
fn collect_videos(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_file() && is_video_file(&path) {
            out.push(path);
        } else if kind.is_dir() {
            collect_videos(&path, out);
        }
    }
}
