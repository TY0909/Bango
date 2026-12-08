//! The app's settings and how they are kept.
//!
//! One versioned JSON document under one storage key, like the
//! subscriptions: a read is one lookup, a write one value, and a newer
//! format is refused instead of half-read.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// The version of the document [`encode`] writes.
pub const VERSION: u32 = 1;

/// The appearance the app asks the platform for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AppearanceMode {
    /// Follow the system.
    #[default]
    System,
    /// Always light.
    Light,
    /// Always dark.
    Dark,
}

impl AppearanceMode {
    /// The label the interface shows.
    pub const fn label(self) -> &'static str {
        match self {
            Self::System => "跟随系统",
            Self::Light => "浅色",
            Self::Dark => "深色",
        }
    }

    /// The stable id a tab uses.
    pub const fn key(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }

    /// The mode a tab id names.
    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "system" => Some(Self::System),
            "light" => Some(Self::Light),
            "dark" => Some(Self::Dark),
            _ => None,
        }
    }
}

/// Standard upload speed limit presets: `(kbps, stable key, display label)`.
pub const UPLOAD_LIMIT_PRESETS: &[(Option<u32>, &str, &str)] = &[
    (None, "unlimited", "不限速"),
    (Some(256), "256", "256 KB/s"),
    (Some(512), "512", "512 KB/s"),
    (Some(1024), "1024", "1 MB/s"),
    (Some(2048), "2048", "2 MB/s"),
    (Some(5120), "5120", "5 MB/s"),
];

/// Converts an upload limit in KiB/s to its select key.
pub fn upload_limit_key(kbps: Option<u32>) -> String {
    match kbps {
        None | Some(0) => "unlimited".to_owned(),
        Some(value) => value.to_string(),
    }
}

/// Parses a select key back into an upload limit in KiB/s (`None` = unlimited).
pub fn upload_limit_from_key(key: &str) -> Option<u32> {
    if key == "unlimited" {
        return None;
    }
    key.parse::<u32>().ok().filter(|&v| v > 0)
}

/// Converts a KiB/s limit into bytes per second for the torrent engine.
pub fn upload_limit_bps(kbps: Option<u32>) -> Option<u32> {
    kbps.filter(|&v| v > 0).map(|v| v.saturating_mul(1024))
}

/// What the user chose.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Settings {
    /// The appearance, system by default.
    #[serde(default)]
    pub appearance: AppearanceMode,
    /// Where new downloads go; `None` for `<data dir>/downloads`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub download_dir: Option<PathBuf>,
    /// Global upload speed cap in KiB/s; `None` leaves uploading unlimited.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub upload_limit_kbps: Option<u32>,
}

/// The document written under the app's settings key.
#[derive(Debug, Serialize, Deserialize)]
struct Document {
    #[serde(default)]
    version: u32,
    #[serde(flatten)]
    settings: Settings,
}

/// Writes the settings as the document the app keeps.
pub fn encode(settings: &Settings) -> Result<String, serde_json::Error> {
    serde_json::to_string(&Document {
        version: VERSION,
        settings: settings.clone(),
    })
}

/// Reads what [`encode`] wrote; a document from a newer version is refused
/// rather than half-read.
pub fn decode(json: &str) -> Result<Settings, serde_json::Error> {
    let document: Document = serde_json::from_str(json)?;
    if document.version > VERSION {
        return Err(serde::de::Error::custom(format!(
            "settings from version {} (this app reads up to {VERSION})",
            document.version
        )));
    }
    Ok(document.settings)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_appearance_and_upload_limit_keys() {
        assert_eq!(AppearanceMode::from_key("dark"), Some(AppearanceMode::Dark));
        assert_eq!(AppearanceMode::from_key("other"), None);

        assert_eq!(upload_limit_key(None), "unlimited");
        assert_eq!(upload_limit_key(Some(0)), "unlimited");
        assert_eq!(upload_limit_key(Some(1024)), "1024");
        assert_eq!(upload_limit_from_key("unlimited"), None);
        assert_eq!(upload_limit_from_key("0"), None);
        assert_eq!(upload_limit_from_key("512"), Some(512));
        assert_eq!(upload_limit_bps(Some(512)), Some(512 * 1024));
        assert_eq!(upload_limit_bps(None), None);
    }

    #[test]
    fn roundtrips_and_rejects_future_versions() {
        let settings = Settings {
            appearance: AppearanceMode::Dark,
            download_dir: Some(PathBuf::from("/tmp/videos")),
            upload_limit_kbps: Some(2048),
        };
        let json = encode(&settings).expect("encodes");
        assert_eq!(decode(&json).expect("decodes"), settings);
        assert!(decode(r#"{"version":42,"appearance":"light"}"#).is_err());
    }
}
