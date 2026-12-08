//! Per-torrent display metadata persisted alongside the rqbit session.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

use bango_core::download::{TaskMeta, decode_task_meta, encode_task_meta};

pub(super) fn meta_path(meta_dir: &Path, hash: &str) -> PathBuf {
    meta_dir.join(format!("{hash}.json"))
}

pub(super) fn write_meta(meta_dir: &Path, hash: &str, meta: &TaskMeta) {
    let Some(bytes) = encode_task_meta(meta) else {
        return;
    };
    let path = meta_path(meta_dir, hash);
    let tmp = path.with_extension("json.tmp");
    if std::fs::write(&tmp, bytes).is_ok() {
        let _ = std::fs::rename(&tmp, &path);
    } else {
        let _ = std::fs::remove_file(&tmp);
    }
}

pub(super) fn remove_meta(meta_dir: &Path, hash: &str) {
    let _ = std::fs::remove_file(meta_path(meta_dir, hash));
}

pub(super) fn read_all_meta(meta_dir: &Path) -> HashMap<String, TaskMeta> {
    let Ok(entries) = std::fs::read_dir(meta_dir) else {
        return HashMap::new();
    };
    let mut map = HashMap::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        if let Ok(bytes) = std::fs::read(&path)
            && let Some(meta) = decode_task_meta(&bytes)
        {
            map.insert(stem.to_ascii_lowercase(), meta);
        }
    }
    map
}
