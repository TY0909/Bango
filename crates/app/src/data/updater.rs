//! Application self-update powered by `nsh-updater`.
//!
//! Reads the packaged `nsh-updater.json` written by `nsh package` when running
//! from an installed bundle, falling back to the built-in GitHub Releases
//! configuration during development or headless tests.

use std::fs;
use std::path::{Path, PathBuf};

use nsh_core::platform::HttpRequest;
use nsh_core::prelude::*;
use nsh_updater::install::Installation;
use nsh_updater::{CONFIG_ASSET, Config, Download};

/// The application bundle identifier matching `nsh.json`.
pub const APP_ID: &str = "app.bango.desktop";
/// The GitHub repository hosting releases and `latest.json`.
pub const GITHUB_REPO: &str = "TY0909/Bango";
/// Fallback releases page when opening manually in the browser.
pub const RELEASES_URL: &str = "https://github.com/TY0909/Bango/releases/latest";

/// A newer release available for this platform.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AvailableUpdate {
    /// Semantic version offered by the manifest (without leading `v`).
    pub version: String,
    /// Release notes from the manifest, if present.
    pub notes: Option<String>,
    /// Absolute download URL for this platform's archive (or release page).
    pub url: String,
    /// Expected SHA-256 hex digest of the archive, if present.
    pub sha256: Option<String>,
    /// Expected size in bytes of the archive, if present.
    pub size: Option<u64>,
    /// Whether this running installation can replace itself in place.
    pub can_install: bool,
}

/// The loaded updater config and the running installation, if packaged.
struct LoadedUpdater {
    config: Config,
    installation: Option<Installation>,
}

/// Removes leftover files from a previous in-place update (such as old
/// Windows executables that were still running during swap).
pub fn cleanup_leftovers() {
    if let Some(installation) = load_updater().installation {
        installation.remove_leftovers();
    }
}

/// Checks GitHub Releases (`latest.json`) for a newer version of this app.
pub async fn check_for_update() -> Result<Option<AvailableUpdate>, String> {
    let loaded = load_updater();
    if let Some(installation) = &loaded.installation {
        installation.remove_leftovers();
    }

    let manifest_bytes = fetch_bytes(&loaded.config.manifest_url(), true).await?;
    let signature_bytes = match loaded.config.signature_url() {
        Some(url) => Some(fetch_bytes(&url, true).await?),
        None => None,
    };

    let available = loaded
        .config
        .check(
            &manifest_bytes,
            signature_bytes.as_deref(),
            &nsh_updater::platform(),
        )
        .map_err(|error| format!("解析更新清单失败：{error}"))?;

    Ok(available.map(|item| {
        let can_install = loaded
            .installation
            .as_ref()
            .is_some_and(Installation::can_install)
            && item.sha256.is_some();
        AvailableUpdate {
            version: item.version,
            notes: item.notes,
            url: item.url,
            sha256: item.sha256,
            size: item.size,
            can_install,
        }
    }))
}

/// Downloads and verifies the update archive into a temporary file, ready to
/// be installed in place.
pub async fn download_archive(
    update: &AvailableUpdate,
    staging_dir: Option<PathBuf>,
) -> Result<PathBuf, String> {
    let expected_sha256 = update
        .sha256
        .clone()
        .ok_or_else(|| "更新清单缺少 SHA-256 校验值".to_owned())?;
    let bytes = fetch_bytes(&update.url, false).await?;
    let version = update.version.clone();
    let expected_size = update.size;

    run_off_thread(move || {
        let mut verifier = Download::new(&expected_sha256, expected_size);
        verifier
            .update(&bytes)
            .map_err(|error| format!("校验更新包大小失败：{error}"))?;
        verifier
            .finish()
            .map_err(|error| format!("校验更新包哈希失败：{error}"))?;

        let base_dir = staging_dir
            .map(|dir| dir.join("updates"))
            .unwrap_or_else(std::env::temp_dir);
        fs::create_dir_all(&base_dir).map_err(|error| format!("创建临时更新目录失败：{error}"))?;
        let archive_path = base_dir.join(format!("bango-update-{version}.bin"));
        fs::write(&archive_path, &bytes).map_err(|error| format!("写入更新包失败：{error}"))?;
        Ok(archive_path)
    })
    .await
    .map_err(|error| format!("下载处理中断：{error}"))?
}

/// Replaces the current packaged app with the verified archive at `archive_path`.
pub async fn install_archive(archive_path: PathBuf) -> Result<(), String> {
    run_off_thread(move || {
        let result = (|| {
            let loaded = load_updater();
            let installation = loaded
                .installation
                .ok_or_else(|| "当前运行环境不支持原地更新，请前往发布页手动下载".to_owned())?;
            installation
                .install(&archive_path)
                .map_err(|error| format!("安装更新失败：{error}"))?;
            Ok(())
        })();
        let _ = fs::remove_file(&archive_path);
        result
    })
    .await
    .map_err(|error| format!("安装任务中断：{error}"))?
}

/// Runs blocking crypto or file I/O on a dedicated OS thread so it works both
/// in desktop apps and in single-threaded headless tests.
async fn run_off_thread<R, F>(work: F) -> Result<R, String>
where
    R: Send + 'static,
    F: FnOnce() -> R + Send + 'static,
{
    let (tx, rx) = tokio::sync::oneshot::channel();
    std::thread::Builder::new()
        .name("bango-updater".to_owned())
        .spawn(move || {
            let _ = tx.send(work());
        })
        .map_err(|error| error.to_string())?;
    rx.await.map_err(|_| "后台线程意外退出".to_owned())
}

/// Fetches raw response bytes through NSH's platform HTTP stack.
async fn fetch_bytes(url: &str, no_cache: bool) -> Result<Vec<u8>, String> {
    let mut request = HttpRequest::from(url);
    if no_cache {
        request
            .headers
            .push(("Cache-Control".to_owned(), "no-cache".to_owned()));
    }
    let response = fetch(request)
        .await
        .map_err(|error| format!("网络请求失败：{error}"))?;
    if !response.ok() {
        return Err(format!("服务器返回 HTTP {}", response.status()));
    }
    Ok(response.body)
}

/// Loads `nsh-updater.json` from the packaged bundle if present, otherwise
/// returns the default GitHub Releases configuration.
fn load_updater() -> LoadedUpdater {
    if let Some((config, bytes)) = read_packaged_config() {
        let installation = Installation::current(&config.id, &bytes);
        return LoadedUpdater {
            config,
            installation,
        };
    }
    LoadedUpdater {
        config: default_config(),
        installation: None,
    }
}

/// Reads the `nsh-updater.json` asset placed next to the packaged executable.
fn read_packaged_config() -> Option<(Config, Vec<u8>)> {
    let exe = std::env::current_exe().ok()?;
    let config_path = packaged_config_path(&exe)?;
    let bytes = fs::read(config_path).ok()?;
    let config = Config::parse(&bytes).ok()?;
    Some((config, bytes))
}

/// Resolves the path of `nsh-updater.json` relative to a packaged executable,
/// matching `nsh-updater::install`'s layout.
fn packaged_config_path(executable: &Path) -> Option<PathBuf> {
    let parent = executable.parent()?;
    if cfg!(target_os = "macos") {
        let root = parent.parent()?.parent()?;
        root.extension().filter(|ext| *ext == "app")?;
        Some(
            root.join("Contents")
                .join("Resources")
                .join("nsh")
                .join("assets")
                .join(CONFIG_ASSET),
        )
    } else {
        Some(parent.join("nsh").join("assets").join(CONFIG_ASSET))
    }
}

/// Built-in GitHub Releases configuration used in development or tests.
fn default_config() -> Config {
    let mut config = Config::default();
    config.id = APP_ID.to_owned();
    config.version = env!("CARGO_PKG_VERSION").to_owned();
    config.name = Some("Bango".to_owned());
    config.github = Some(GITHUB_REPO.to_owned());
    config
}
