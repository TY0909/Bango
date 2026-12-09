//! The librqbit session thread: runs on its own Tokio runtime and publishes
//! snapshots through a shared mutex without touching UI signals.

use std::{
    collections::{HashMap, HashSet},
    num::NonZeroU32,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};

use bango_core::download::{
    TaskMeta, TaskState, TaskView, effective_downloaded_bytes, https_torrent_url, is_video_file,
    magnet_info_hash, natural_name_cmp, safe_task_file_path,
};
use librqbit::{
    AddTorrent, AddTorrentOptions, AddTorrentResponse, ConnectionOptions, DhtSessionConfig,
    ListenerMode, ListenerOptions, Magnet, PeerConnectionOptions, Session, SessionOptions,
    SessionPersistenceConfig, TorrentStatsState, dht::DhtPersistenceConfig,
};
use tokio::sync::Notify;
use url::Url;

use super::{
    Snapshot,
    meta::{read_all_meta, remove_meta, write_meta},
};

/// Timeout for fetching a direct `.torrent` file over HTTP/HTTPS before falling
/// back to magnet metadata resolution.
const TORRENT_URL_TIMEOUT: Duration = Duration::from_secs(12);
/// How long magnet metadata resolution may wait before giving up.
const METADATA_TIMEOUT: Duration = Duration::from_secs(90);
/// Default max concurrent connected peers per torrent (high enough to saturate
/// 100+ Mbps links even when individual seeders upload slowly).
const PEER_LIMIT_PER_TORRENT: usize = 256;
/// Re-announce interval to keep discovering fresh peers on slow/stalled swarms.
const TRACKER_REANNOUNCE_INTERVAL: Duration = Duration::from_secs(120);

/// Reliable mainline DHT bootstrap routers.
const DHT_BOOTSTRAP_NODES: &[&str] = &[
    "router.bittorrent.com:6881",
    "router.utorrent.com:6881",
    "dht.transmissionbt.com:6881",
    "dht.aelitis.com:6881",
    "dht.libtorrent.org:25401",
];

/// Verified high-yield public + ACG trackers merged into every torrent session.
const TRACKERS: &[&str] = &[
    "udp://tracker.opentrackr.org:1337/announce",
    "http://tracker.opentrackr.org:1337/announce",
    "udp://open.stealth.si:80/announce",
    "udp://tracker.torrent.eu.org:451/announce",
    "udp://open.demonii.com:1337/announce",
    "udp://open.tracker.cl:1337/announce",
    "udp://tracker.qu.ax:6969/announce",
    "udp://tracker-udp.gbitt.info:80/announce",
    "udp://tracker.nyaa.vc:6969/announce",
    "http://nyaa.tracker.wf:7777/announce",
    "http://t.nyaatracker.com/announce",
    "udp://tracker2.dler.org:80/announce",
    "http://tracker.dler.org:6969/announce",
    "http://tracker.dler.com:6969/announce",
    "http://tracker.renfei.net:8080/announce",
    "https://tracker.zhuqiy.com:443/announce",
    "udp://explodie.org:6969/announce",
    "udp://tracker.bittor.pw:1337/announce",
    "udp://tracker.corpscorp.online:80/announce",
    "udp://tracker.startwork.cv:6969/announce",
    "udp://tracker.tryhackx.org:6969/announce",
    "udp://tracker.ducks.party:1984/announce",
    "udp://tracker.gmi.gd:6969/announce",
    "udp://tracker.t-rb.org:6969/announce",
    "udp://tr.bangumi.moe:6969/announce",
    "https://1337.abcvg.info:443/announce",
    "https://tracker.yume-hatsuyuki.moe:443/announce",
    "https://tracker.kuroy.me:443/announce",
];

/// A command to the engine thread.
#[derive(Debug)]
pub(super) enum Command {
    Add {
        title: String,
        magnet: String,
        torrent_url: Option<String>,
        dir: PathBuf,
    },
    AddTorrent {
        title: String,
        bytes: Vec<u8>,
        dir: PathBuf,
    },
    Pause {
        id: String,
    },
    Resume {
        id: String,
    },
    Forget {
        id: String,
    },
    Cancel {
        id: String,
    },
    RemoveFolder {
        folder: PathBuf,
    },
    SetUploadLimit {
        bytes_per_second: Option<u32>,
    },
}

/// The engine thread: its own runtime, its own session, no UI types.
pub(super) fn run(
    base: PathBuf,
    mut commands: tokio::sync::mpsc::UnboundedReceiver<Command>,
    snapshot: Arc<Mutex<Snapshot>>,
    mut completed_seen: HashSet<String>,
) {
    let runtime = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .thread_name("bango-torrent")
        .build()
    {
        Ok(runtime) => runtime,
        Err(error) => {
            fail(&snapshot, format!("下载引擎无法启动:{error}"));
            return;
        }
    };
    runtime.block_on(async move {
        let _ = librqbit::try_increase_nofile_limit();
        let meta_dir = base.join("meta");
        let _ = std::fs::create_dir_all(&meta_dir);
        let session = match create_session(&base).await {
            Ok(session) => session,
            Err(error) => {
                fail(&snapshot, error);
                return;
            }
        };
        let pending: Arc<Mutex<HashMap<String, TaskView>>> = Arc::new(Mutex::new(HashMap::new()));
        let cancelled: Arc<Mutex<HashSet<String>>> = Arc::new(Mutex::new(HashSet::new()));
        let wake_publish = Arc::new(Notify::new());
        let already_finished: Vec<String> = session.with_torrents(|torrents| {
            torrents
                .filter(|(_, handle)| handle.stats().finished)
                .map(|(_, handle)| handle.info_hash().as_string().to_lowercase())
                .collect()
        });
        completed_seen.extend(already_finished);
        let mut cache = PublishCache::default();
        publish(
            &session,
            &meta_dir,
            &pending,
            &mut completed_seen,
            &mut cache,
            &snapshot,
        );

        let mut ticker = tokio::time::interval(Duration::from_millis(500));
        loop {
            tokio::select! {
                command = commands.recv() => match command {
                    Some(Command::Add {
                        title,
                        magnet,
                        torrent_url,
                        dir,
                    }) => {
                        let session = session.clone();
                        let meta_dir = meta_dir.clone();
                        let snapshot = snapshot.clone();
                        let pending = pending.clone();
                        let cancelled = cancelled.clone();
                        let wake = wake_publish.clone();
                        tokio::spawn(async move {
                            add(
                                &session,
                                &meta_dir,
                                &dir,
                                &title,
                                &magnet,
                                torrent_url.as_deref(),
                                &pending,
                                &cancelled,
                                &snapshot,
                                &wake,
                            )
                            .await;
                        });
                    }
                    Some(Command::Pause { id }) => {
                        pause_task(&session, &id, true, &snapshot).await;
                        wake_publish.notify_one();
                    }
                    Some(Command::Resume { id }) => {
                        pause_task(&session, &id, false, &snapshot).await;
                        wake_publish.notify_one();
                    }
                    Some(Command::Forget { id }) => {
                        forget_task(&session, &meta_dir, &id, &snapshot).await;
                        wake_publish.notify_one();
                    }
                    Some(Command::AddTorrent { title, bytes, dir }) => {
                        let session = session.clone();
                        let meta_dir = meta_dir.clone();
                        let snapshot = snapshot.clone();
                        let wake = wake_publish.clone();
                        tokio::spawn(async move {
                            add_torrent_file(&session, &meta_dir, &dir, &title, bytes, &snapshot)
                                .await;
                            wake.notify_one();
                        });
                    }
                    Some(Command::Cancel { id }) => {
                        pending
                            .lock()
                            .unwrap_or_else(|p| p.into_inner())
                            .remove(&id);
                        cancelled
                            .lock()
                            .unwrap_or_else(|p| p.into_inner())
                            .insert(id.clone());
                        cancel(&session, &meta_dir, &id, &snapshot).await;
                        wake_publish.notify_one();
                    }
                    Some(Command::SetUploadLimit { bytes_per_second }) => {
                        session
                            .ratelimits
                            .set_upload_bps(bytes_per_second.and_then(NonZeroU32::new));
                    }
                    Some(Command::RemoveFolder { folder }) => {
                        remove_folder_tasks(&session, &meta_dir, &folder, &pending, &cancelled, &snapshot).await;
                        wake_publish.notify_one();
                    }
                    None => break,
                },
                _ = wake_publish.notified() => {
                    publish(&session, &meta_dir, &pending, &mut completed_seen, &mut cache, &snapshot);
                }
                _ = ticker.tick() => {
                    publish(&session, &meta_dir, &pending, &mut completed_seen, &mut cache, &snapshot);
                }
            }
        }
    });
}

/// Opens a tuned session with dual-stack TCP+uTP listening, UPnP forwarding,
/// persisted DHT routing table, aggressive peer limits, and high-yield trackers.
async fn create_session(base: &Path) -> Result<Arc<Session>, String> {
    let session_dir = base.join("session");
    let _ = std::fs::create_dir_all(&session_dir);
    let build_options = |ipv4_only: bool| SessionOptions {
        persistence: Some(SessionPersistenceConfig::Json {
            folder: Some(session_dir.clone()),
        }),
        fastresume: true,
        dht: Some(DhtSessionConfig {
            bootstrap_addrs: Some(
                DHT_BOOTSTRAP_NODES
                    .iter()
                    .map(|addr| (*addr).to_owned())
                    .collect(),
            ),
            persistence: Some(DhtPersistenceConfig {
                config_filename: Some(base.join("dht.json")),
                dump_interval: Some(Duration::from_secs(30)),
            }),
            ..Default::default()
        }),
        listen: Some(ListenerOptions {
            mode: ListenerMode::TcpAndUtp,
            enable_upnp_port_forwarding: true,
            ipv4_only,
            max_pending_incoming_handshake_checks: 512,
            ..Default::default()
        }),
        connect: Some(ConnectionOptions {
            enable_tcp: true,
            proxy_url: None,
            peer_opts: Some(PeerConnectionOptions {
                connect_timeout: Some(Duration::from_secs(8)),
                read_write_timeout: Some(Duration::from_secs(15)),
                keep_alive_interval: Some(Duration::from_secs(60)),
                max_request_window: Some(256),
            }),
        }),
        peer_limit: Some(PEER_LIMIT_PER_TORRENT),
        concurrent_init_limit: Some(8),
        runtime_worker_threads: Some(8),
        trackers: default_tracker_urls(),
        ipv4_only,
        ..Default::default()
    };

    match Session::new_with_opts(base.to_path_buf(), build_options(false)).await {
        Ok(session) => Ok(session),
        Err(_) => Session::new_with_opts(base.to_path_buf(), build_options(true))
            .await
            .map_err(|error| format!("下载引擎启动失败:{error:#}")),
    }
}

/// Parses [`TRACKERS`] into the session-wide tracker set merged into every torrent.
fn default_tracker_urls() -> HashSet<Url> {
    TRACKERS
        .iter()
        .filter_map(|raw| Url::parse(raw).ok())
        .collect()
}

/// Standard high-throughput options applied when adding any torrent.
fn add_options(output: &Path) -> AddTorrentOptions {
    AddTorrentOptions {
        output_folder: Some(output.to_string_lossy().into_owned()),
        overwrite: true,
        peer_limit: Some(PEER_LIMIT_PER_TORRENT),
        force_tracker_interval: Some(TRACKER_REANNOUNCE_INTERVAL),
        ..Default::default()
    }
}

/// Adds one `.torrent` file, reporting through the snapshot.
async fn add_torrent_file(
    session: &Arc<Session>,
    meta_dir: &Path,
    dir: &Path,
    title: &str,
    bytes: Vec<u8>,
    snapshot: &Arc<Mutex<Snapshot>>,
) {
    let output = dir.to_path_buf();
    if let Err(error) = std::fs::create_dir_all(&output) {
        notice(snapshot, format!("无法创建下载目录:{error}"));
        return;
    }
    match session
        .add_torrent(
            AddTorrent::TorrentFileBytes(bytes.into()),
            Some(add_options(&output)),
        )
        .await
    {
        Ok(AddTorrentResponse::Added(_, handle)) => {
            let hash = handle.info_hash().as_string().to_lowercase();
            write_meta(meta_dir, &hash, &TaskMeta::new(title, output));
            notice(snapshot, format!("开始下载「{title}」"));
        }
        Ok(AddTorrentResponse::AlreadyManaged(_, handle)) => {
            let _ = session.unpause(&handle).await;
            notice(snapshot, format!("「{title}」已在下载列表中"));
        }
        Ok(AddTorrentResponse::ListOnly(_)) => {}
        Err(error) => {
            notice(snapshot, format!("添加种子失败:{error:#}"));
        }
    }
}

/// Adds one episode, trying the direct `.torrent` URL first for instant
/// metadata and falling back to the magnet link if needed.
#[allow(clippy::too_many_arguments)]
async fn add(
    session: &Arc<Session>,
    meta_dir: &Path,
    dir: &Path,
    title: &str,
    magnet: &str,
    torrent_url: Option<&str>,
    pending: &Arc<Mutex<HashMap<String, TaskView>>>,
    cancelled: &Arc<Mutex<HashSet<String>>>,
    snapshot: &Arc<Mutex<Snapshot>>,
    wake_publish: &Arc<Notify>,
) {
    let hash = magnet_info_hash(magnet);
    let output = dir.to_path_buf();
    if let Err(error) = std::fs::create_dir_all(&output) {
        notice(snapshot, format!("无法创建下载目录:{error}"));
        return;
    }
    if let Some(hash) = &hash {
        cancelled
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(hash);
        pending.lock().unwrap_or_else(|p| p.into_inner()).insert(
            hash.clone(),
            TaskView {
                id: hash.clone(),
                title: title.to_owned(),
                progress: 0.0,
                download_rate: 0,
                upload_rate: 0,
                downloaded: 0,
                total: 0,
                peers: 0,
                peers_seen: 0,
                peers_connecting: 0,
                state: TaskState::Fetching,
                output_dir: Some(output.clone()),
                video_files: Vec::new(),
                error: None,
            },
        );
        wake_publish.notify_one();
    }

    // Fast path: download the `.torrent` directly over HTTPS to skip magnet
    // metadata handshaking completely (takes ~0.5s vs 10–60s).
    let mut result = None;
    if let Some(url) = torrent_url {
        let preferred = https_torrent_url(url);
        if let Ok(Ok(response)) = tokio::time::timeout(
            TORRENT_URL_TIMEOUT,
            session.add_torrent(
                AddTorrent::Url(preferred.into()),
                Some(add_options(&output)),
            ),
        )
        .await
        {
            result = Some(Ok(Ok(response)));
        }
    }

    let result = match result {
        Some(res) => res,
        None => {
            let magnet = with_trackers(magnet);
            tokio::time::timeout(
                METADATA_TIMEOUT,
                session.add_torrent(AddTorrent::Url(magnet.into()), Some(add_options(&output))),
            )
            .await
        }
    };
    match result {
        Ok(Ok(AddTorrentResponse::Added(_, handle))) => {
            let actual_hash = handle.info_hash().as_string().to_lowercase();
            let was_cancelled = cancelled
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .remove(&actual_hash);
            if was_cancelled {
                let _ = session.delete(handle.id().into(), true).await;
                remove_meta(meta_dir, &actual_hash);
                notice(snapshot, format!("已取消「{title}」"));
            } else {
                write_meta(meta_dir, &actual_hash, &TaskMeta::new(title, output));
                notice(snapshot, format!("开始下载「{title}」"));
            }
        }
        Ok(Ok(AddTorrentResponse::AlreadyManaged(_, handle))) => {
            let _ = session.unpause(&handle).await;
            notice(snapshot, format!("「{title}」已在下载列表中"));
        }
        Ok(Ok(AddTorrentResponse::ListOnly(_))) => {}
        Ok(Err(error)) => {
            notice(snapshot, format!("添加下载失败:{error:#}"));
        }
        Err(_) => {
            notice(snapshot, format!("「{title}」超时:暂时没有可用的来源"));
        }
    }
    if let Some(hash) = &hash {
        pending
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(hash);
        wake_publish.notify_one();
    }
}

/// Pauses or resumes one task by its info hash.
async fn pause_task(
    session: &Arc<Session>,
    id: &str,
    pause: bool,
    snapshot: &Arc<Mutex<Snapshot>>,
) {
    let handle = session.with_torrents(|torrents| {
        for (_, handle) in torrents {
            if handle.info_hash().as_string().to_lowercase() == id {
                return Some(handle.clone());
            }
        }
        None
    });
    let Some(handle) = handle else {
        return;
    };
    let result = if pause {
        session.pause(&handle).await
    } else {
        session.unpause(&handle).await
    };
    match result {
        Ok(()) => notice(
            snapshot,
            if pause {
                "已暂停下载"
            } else {
                "已继续下载"
            }
            .to_owned(),
        ),
        Err(_) => notice(
            snapshot,
            if pause {
                "暂停下载失败"
            } else {
                "继续下载失败"
            }
            .to_owned(),
        ),
    }
}

/// Removes one task from the session, keeping its files.
async fn forget_task(
    session: &Arc<Session>,
    meta_dir: &Path,
    id: &str,
    snapshot: &Arc<Mutex<Snapshot>>,
) {
    let ids: Vec<_> = session.with_torrents(|torrents| {
        torrents
            .filter_map(|(tid, handle)| {
                (handle.info_hash().as_string().to_lowercase() == id).then_some(tid)
            })
            .collect()
    });
    for tid in ids {
        if session.delete(tid.into(), false).await.is_ok() {
            remove_meta(meta_dir, id);
            notice(snapshot, "已清除下载记录".to_owned());
        } else {
            notice(snapshot, "清除下载记录失败".to_owned());
        }
    }
}

/// Cancels one task by its info hash, deleting what it downloaded.
async fn cancel(
    session: &Arc<Session>,
    meta_dir: &Path,
    id: &str,
    snapshot: &Arc<Mutex<Snapshot>>,
) {
    let targets: Vec<_> = session.with_torrents(|torrents| {
        torrents
            .filter_map(|(tid, handle)| {
                (handle.info_hash().as_string().to_lowercase() == id).then_some(tid)
            })
            .collect()
    });
    for tid in targets {
        if session.delete(tid.into(), true).await.is_ok() {
            remove_meta(meta_dir, id);
            notice(snapshot, "已取消下载".to_owned());
        } else {
            notice(snapshot, "取消下载失败".to_owned());
        }
    }
}

/// Stops any tasks targeting `folder` and deletes `folder` from disk.
async fn remove_folder_tasks(
    session: &Arc<Session>,
    meta_dir: &Path,
    folder: &Path,
    pending: &Arc<Mutex<HashMap<String, TaskView>>>,
    cancelled: &Arc<Mutex<HashSet<String>>>,
    snapshot: &Arc<Mutex<Snapshot>>,
) {
    let pending_matches: Vec<String> = pending
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .iter()
        .filter(|(_, task)| {
            task.output_dir
                .as_deref()
                .is_some_and(|dir| dir.starts_with(folder))
        })
        .map(|(id, _)| id.clone())
        .collect();
    for id in pending_matches {
        pending
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(&id);
        cancelled
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .insert(id);
    }

    let metas = read_all_meta(meta_dir);
    let session_targets: Vec<_> = session.with_torrents(|torrents| {
        torrents
            .filter_map(|(tid, handle)| {
                let hash = handle.info_hash().as_string().to_lowercase();
                let in_folder = metas
                    .get(&hash)
                    .is_some_and(|meta| meta.output_dir.starts_with(folder));
                in_folder.then_some((tid, hash))
            })
            .collect()
    });
    for (tid, hash) in session_targets {
        let _ = session.delete(tid.into(), true).await;
        remove_meta(meta_dir, &hash);
    }

    match std::fs::remove_dir_all(folder) {
        Ok(()) => notice(snapshot, "已删除对应的下载文件夹".to_owned()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(_) => notice(snapshot, "订阅已取消，但下载文件夹未能删除".to_owned()),
    }
}

/// Copies the session and pending adds into the snapshot the app polls.
fn publish(
    session: &Arc<Session>,
    meta_dir: &Path,
    pending: &Arc<Mutex<HashMap<String, TaskView>>>,
    completed_seen: &mut HashSet<String>,
    cache: &mut PublishCache,
    snapshot: &Arc<Mutex<Snapshot>>,
) {
    cache.refresh_metas(meta_dir);
    let metas = &cache.metas;
    let videos = std::cell::RefCell::new(std::mem::take(&mut cache.videos));
    let mut by_id: HashMap<String, TaskView> =
        pending.lock().unwrap_or_else(|p| p.into_inner()).clone();

    let from_session: Vec<(TaskView, u64)> = session.with_torrents(|torrents| {
        let mut out = Vec::new();
        for (_id, handle) in torrents {
            let hash = handle.info_hash().as_string().to_lowercase();
            let stats = handle.stats();
            let meta = metas.get(&hash);
            let state = match stats.state {
                TorrentStatsState::Initializing { .. } => TaskState::Fetching,
                TorrentStatsState::Live if stats.finished => TaskState::Completed,
                TorrentStatsState::Live => TaskState::Downloading,
                TorrentStatsState::Paused => TaskState::Paused,
                TorrentStatsState::Error => TaskState::Failed,
            };
            let fetched_in_session = stats
                .live
                .as_ref()
                .map(|live| live.snapshot.fetched_bytes)
                .unwrap_or(0);
            let download_rate = stats
                .live
                .as_ref()
                .map(|live| live.download_speed.as_bytes())
                .unwrap_or(0);
            let upload_rate = stats
                .live
                .as_ref()
                .map(|live| live.upload_speed.as_bytes())
                .unwrap_or(0);
            let (peers, peers_seen, peers_connecting) = stats
                .live
                .as_ref()
                .map(|live| {
                    (
                        live.snapshot.peer_stats.live as usize,
                        live.snapshot.peer_stats.seen as usize,
                        live.snapshot.peer_stats.connecting as usize,
                    )
                })
                .unwrap_or((0, 0, 0));
            let output_dir = meta.map(|m| m.output_dir.clone());
            // A finished torrent's files do not move: resolve them once.
            let mut video_files = if state == TaskState::Completed {
                videos
                    .borrow_mut()
                    .entry(hash.clone())
                    .or_insert_with(|| {
                        output_dir
                            .as_deref()
                            .map(|root| resolve_video_files(handle, root))
                            .unwrap_or_default()
                    })
                    .clone()
            } else {
                videos.borrow_mut().remove(&hash);
                Vec::new()
            };
            video_files.sort_by(|left, right| {
                let lname = left
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or_default();
                let rname = right
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or_default();
                natural_name_cmp(lname, rname).then_with(|| left.cmp(right))
            });
            let title = meta
                .map(|m| m.title.clone())
                .filter(|t| !t.trim().is_empty())
                .unwrap_or_else(|| handle.name().unwrap_or_default());

            let downloaded = effective_downloaded_bytes(
                stats.progress_bytes,
                fetched_in_session,
                stats.total_bytes,
                stats.finished,
            );
            out.push((
                TaskView {
                    id: hash,
                    title,
                    progress: if stats.total_bytes > 0 {
                        downloaded as f64 / stats.total_bytes as f64
                    } else if state == TaskState::Completed {
                        1.0
                    } else {
                        0.0
                    },
                    download_rate,
                    upload_rate,
                    downloaded,
                    total: stats.total_bytes,
                    peers,
                    peers_seen,
                    peers_connecting,
                    state,
                    output_dir,
                    video_files,
                    error: stats.error.clone(),
                },
                fetched_in_session,
            ));
        }
        out
    });
    cache.videos = videos.into_inner();

    for (task, fetched_in_session) in from_session {
        if task.state == TaskState::Completed && completed_seen.insert(task.id.clone()) {
            // Only notify when bytes were actually downloaded during this run,
            // never for previously completed torrents verified on startup.
            if fetched_in_session > 0 {
                notice(snapshot, format!("下载完成「{}」", task.title));
            }
        }
        by_id.insert(task.id.clone(), task);
    }

    let mut tasks: Vec<TaskView> = by_id.into_values().collect();
    // Active downloads first, then paused, then completed/failed, each sorted by title.
    tasks.sort_by(|left, right| {
        state_rank(left.state)
            .cmp(&state_rank(right.state))
            .then_with(|| left.title.cmp(&right.title))
    });
    let mut snapshot = snapshot.lock().unwrap_or_else(|p| p.into_inner());
    if snapshot.tasks != tasks {
        snapshot.tasks = tasks;
    }
}

/// What [`publish`] keeps between ticks so a tick costs no disk reads
/// while nothing changed.
#[derive(Default)]
struct PublishCache {
    /// The meta folder's modification time when `metas` was read.
    meta_modified: Option<std::time::SystemTime>,
    metas: HashMap<String, TaskMeta>,
    /// Video files of completed tasks, by info hash.
    videos: HashMap<String, Vec<PathBuf>>,
}

impl PublishCache {
    /// Rereads the metadata only when a file was added, replaced or removed
    /// (each of which changes the folder's modification time).
    fn refresh_metas(&mut self, meta_dir: &Path) {
        let modified = std::fs::metadata(meta_dir)
            .and_then(|meta| meta.modified())
            .ok();
        if modified.is_none() || modified != self.meta_modified {
            self.metas = read_all_meta(meta_dir);
            self.meta_modified = modified;
        }
    }
}

pub(super) fn state_rank(state: TaskState) -> u8 {
    match state {
        TaskState::Downloading => 0,
        TaskState::Fetching => 1,
        TaskState::Paused => 2,
        TaskState::Failed => 3,
        TaskState::Completed => 4,
        TaskState::Cancelled => 5,
    }
}

/// Resolves existing video files belonging to `handle` inside `root`.
fn resolve_video_files(handle: &librqbit::ManagedTorrent, root: &Path) -> Vec<PathBuf> {
    handle
        .with_metadata(|meta| {
            meta.info
                .iter_file_details()
                .filter_map(|fd| {
                    let rel = fd.filename.to_pathbuf();
                    let full = safe_task_file_path(root, &rel)?;
                    (is_video_file(&full) && full.is_file()).then_some(full)
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default()
}

/// Adds [`TRACKERS`] the magnet did not name.
fn with_trackers(magnet: &str) -> String {
    let Ok(mut parsed) = Magnet::parse(magnet) else {
        return magnet.to_owned();
    };
    for tracker in TRACKERS {
        if !parsed.trackers.iter().any(|known| known == tracker) {
            parsed.trackers.push((*tracker).to_owned());
        }
    }
    parsed.to_string()
}

/// Records what happened, for the next poll to show.
fn notice(snapshot: &Arc<Mutex<Snapshot>>, message: String) {
    snapshot
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .notices
        .push(message);
}

/// Records why the engine is not running.
fn fail(snapshot: &Arc<Mutex<Snapshot>>, message: String) {
    let mut snapshot = snapshot.lock().unwrap_or_else(|p| p.into_inner());
    snapshot.notices.push(message.clone());
    snapshot.error = Some(message);
}
