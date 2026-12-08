//! The settings the user chose and how they are kept.

use std::time::Duration;

use bango_core::{AppearanceMode, AutoDownloadPrefs, Settings, settings as settings_store};
use nsh_core::prelude::set_timeout;
use nsh_core::storage::Storage;

use super::AppState;

/// The storage key the settings document lives under.
const SETTINGS_KEY: &str = "settings";
/// Where a settings document this app cannot read is kept.
const BROKEN_SETTINGS_KEY: &str = "settings.broken";

impl AppState {
    /// The app's settings.
    pub fn settings(&self) -> Settings {
        self.settings.get()
    }

    /// The appearance the user chose.
    pub fn appearance(&self) -> AppearanceMode {
        self.settings.get().appearance
    }

    /// Asks the platform for `mode` from now on and keeps the choice.
    pub fn set_appearance(&self, mode: AppearanceMode) {
        self.settings.update(|settings| settings.appearance = mode);
        nsh_core::prelude::set_color_scheme(match mode {
            AppearanceMode::System => nsh_core::platform::Appearance::System,
            AppearanceMode::Light => nsh_core::platform::Appearance::Light,
            AppearanceMode::Dark => nsh_core::platform::Appearance::Dark,
        });
        self.save_settings();
    }

    /// The app's data directory, when the platform has one.
    pub fn data_dir(&self) -> Option<std::path::PathBuf> {
        nsh_core::prelude::data_dir()
    }

    /// Where new downloads go when nothing else is chosen: `~/Videos`.
    pub fn default_download_dir(&self) -> std::path::PathBuf {
        std::env::var_os("HOME")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .map(std::path::PathBuf::from)
            .map(|home| home.join("Videos"))
            .or_else(|| self.data_dir().map(|dir| dir.join("Videos")))
            .unwrap_or_else(|| std::env::temp_dir().join("Bango-Videos"))
    }

    /// Where new downloads go.
    pub fn download_dir(&self) -> std::path::PathBuf {
        self.settings
            .get()
            .download_dir
            .unwrap_or_else(|| self.default_download_dir())
    }

    /// Chooses a download directory; `None` goes back to the default.
    pub fn set_download_dir(&self, dir: Option<std::path::PathBuf>) {
        self.settings.update(|settings| settings.download_dir = dir);
        self.save_settings();
    }

    /// Global upload speed limit in KiB/s (`None` = unlimited).
    pub fn upload_limit_kbps(&self) -> Option<u32> {
        self.settings.get().upload_limit_kbps
    }

    /// Global upload speed limit in bytes/s for the torrent engine.
    pub fn upload_limit_bps(&self) -> Option<u32> {
        settings_store::upload_limit_bps(self.settings.get().upload_limit_kbps)
    }

    /// Updates the upload speed limit and applies it to the torrent engine immediately.
    pub fn set_upload_limit_kbps(&self, kbps: Option<u32>) {
        self.settings
            .update(|settings| settings.upload_limit_kbps = kbps);
        self.downloads
            .set_upload_limit(settings_store::upload_limit_bps(kbps));
        self.save_settings();
    }

    /// Global automatic download preferences applied to inheriting subscriptions.
    pub fn auto_download_prefs(&self) -> AutoDownloadPrefs {
        self.settings.get().auto_download
    }

    /// Updates global automatic download preferences and saves them immediately.
    /// Turning global auto-download on triggers a subscription check shortly after.
    pub fn set_auto_download_prefs(&self, prefs: AutoDownloadPrefs) {
        let was_enabled = self.settings.get_untracked().auto_download.enabled;
        let enabled_now = prefs.enabled;
        self.settings
            .update(|settings| settings.auto_download = prefs);
        self.save_settings();
        if !was_enabled && enabled_now {
            let state = *self;
            self.root_owner.run(|| {
                set_timeout(Duration::from_millis(300), move || {
                    state.check_subscriptions();
                });
            });
        }
    }

    /// Keeps the settings, saying so when the device refuses them.
    fn save_settings(&self) {
        let saved = settings_store::encode(&self.settings.get())
            .map_err(|error| error.to_string())
            .and_then(|json| Storage::set_item(SETTINGS_KEY, json).map_err(|e| e.to_string()));
        if saved.is_err() {
            self.toasts().show("设置未能保存");
        }
    }
}

/// Reads the settings the storage holds, keeping a document this app
/// cannot read aside rather than losing it.
pub(super) fn load_settings() -> Settings {
    let Some(json) = Storage::get_item(SETTINGS_KEY) else {
        return Settings::default();
    };
    match settings_store::decode(&json) {
        Ok(settings) => settings,
        Err(_) => {
            let _ = Storage::set_item(BROKEN_SETTINGS_KEY, json);
            Settings::default()
        }
    }
}
