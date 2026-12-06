//! Application self-update state and actions on [`AppState`].

use nsh_core::prelude::*;

use super::AppState;
use crate::data::updater::{self, AvailableUpdate};

/// Current state of the in-app update flow.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum UpdateStatus {
    /// No check has been run yet.
    #[default]
    Idle,
    /// Checking GitHub Releases (`latest.json`) for a newer version.
    Checking,
    /// Installed version is already the latest available.
    UpToDate,
    /// A newer release is available for this platform.
    Available(AvailableUpdate),
    /// Downloading and verifying the release archive.
    Downloading(String),
    /// Replacing the installed bundle before restarting.
    Installing(String),
    /// Checking, downloading or installing failed.
    Error(String),
}

impl UpdateStatus {
    /// Whether an update operation is currently running.
    pub fn is_busy(&self) -> bool {
        matches!(
            self,
            Self::Checking | Self::Downloading(_) | Self::Installing(_)
        )
    }
}

impl AppState {
    /// Registers root-owned effects that run update check and install tasks so
    /// re-rendering buttons or closing the settings dialog never cancels an
    /// in-flight check or download.
    pub(super) fn start_updater_effects(self) {
        effect(move || {
            let seq = self.update_check_seq.get();
            if seq == 0 {
                return;
            }
            let state = self;
            spawn(async move {
                match updater::check_for_update().await {
                    Ok(Some(available)) => {
                        let version = available.version.clone();
                        state.update_status.set(UpdateStatus::Available(available));
                        state.toasts().show(format!("发现新版本 v{version}"));
                    }
                    Ok(None) => {
                        state.update_status.set(UpdateStatus::UpToDate);
                        state.toasts().show("当前已是最新版本");
                    }
                    Err(error) => {
                        state.update_status.set(UpdateStatus::Error(error.clone()));
                        state.toasts().show(format!("检查更新失败：{error}"));
                    }
                }
            });
        });

        effect(move || {
            let seq = self.update_install_seq.get();
            if seq == 0 {
                return;
            }
            let Some(available) = self.pending_update.get_untracked() else {
                return;
            };
            let state = self;
            let version = available.version.clone();
            let data_dir = state.data_dir();
            spawn(async move {
                let archive = match updater::download_archive(&available, data_dir).await {
                    Ok(path) => path,
                    Err(error) => {
                        state.update_status.set(UpdateStatus::Error(error.clone()));
                        state.toasts().show(format!("下载更新失败：{error}"));
                        return;
                    }
                };
                state.update_status.set(UpdateStatus::Installing(version));
                match updater::install_archive(archive).await {
                    Ok(()) => {
                        nsh_core::element::desktop::restart();
                    }
                    Err(error) => {
                        state.update_status.set(UpdateStatus::Error(error.clone()));
                        state.toasts().show(format!("安装更新失败：{error}"));
                    }
                }
            });
        });
    }

    /// The current application update status.
    pub fn update_status(&self) -> UpdateStatus {
        self.update_status.get()
    }

    /// Checks GitHub Releases (`latest.json`) for a newer version of Bango.
    pub fn check_for_app_update(&self) {
        if self.update_status.get_untracked().is_busy() {
            return;
        }
        batch(|| {
            self.update_status.set(UpdateStatus::Checking);
            self.update_check_seq.update(|seq| *seq += 1);
        });
    }

    /// Downloads, verifies and installs the available update, then restarts Bango.
    pub fn install_app_update(&self) {
        let UpdateStatus::Available(available) = self.update_status.get_untracked() else {
            return;
        };
        if !available.can_install {
            self.open_update_download();
            return;
        }
        let version = available.version.clone();
        batch(|| {
            self.pending_update.set(Some(available));
            self.update_status.set(UpdateStatus::Downloading(version));
            self.update_install_seq.update(|seq| *seq += 1);
        });
    }

    /// Opens the release download page in the system browser when in-place
    /// installation is not available (for example, development builds or
    /// read-only system installs).
    pub fn open_update_download(&self) {
        let url = match self.update_status.get_untracked() {
            UpdateStatus::Available(available) if !available.url.is_empty() => {
                // On GitHub Releases, send manual downloaders to the releases page
                // so they can pick the platform installer (.dmg / -setup.exe / install.sh).
                if available.url.starts_with(&format!(
                    "https://github.com/{}/releases/",
                    updater::GITHUB_REPO
                )) {
                    updater::RELEASES_URL.to_owned()
                } else {
                    available.url
                }
            }
            _ => updater::RELEASES_URL.to_owned(),
        };
        let toasts = self.toasts();
        spawn(async move {
            if !open_url(url).await {
                toasts.show("无法打开浏览器下载页");
            }
        });
    }
}
