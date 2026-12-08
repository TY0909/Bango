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

/// Global subtitle language preference for automatic downloads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LanguagePref {
    /// Prefer Simplified Chinese (including dual SC/TC and SC+JP), excluding explicit TC-only.
    #[default]
    Simplified,
    /// Prefer Simplified+Japanese dual subtitles, falling back to Simplified / SC+TC.
    SimplifiedJapanese,
    /// Prefer Traditional Chinese (including dual SC/TC and TC+JP), excluding explicit SC-only.
    Traditional,
    /// Do not filter by subtitle language.
    Any,
}

impl LanguagePref {
    /// Every option in display order.
    pub const ALL: [Self; 4] = [
        Self::Simplified,
        Self::SimplifiedJapanese,
        Self::Traditional,
        Self::Any,
    ];

    /// Stable key for segmented/select controls.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Simplified => "simplified",
            Self::SimplifiedJapanese => "simplified_japanese",
            Self::Traditional => "traditional",
            Self::Any => "any",
        }
    }

    /// Display label in the UI.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Simplified => "简体",
            Self::SimplifiedJapanese => "简日",
            Self::Traditional => "繁体",
            Self::Any => "不筛选",
        }
    }

    /// Parses a key back into a [`LanguagePref`].
    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "simplified" => Some(Self::Simplified),
            "simplified_japanese" => Some(Self::SimplifiedJapanese),
            "traditional" => Some(Self::Traditional),
            "any" => Some(Self::Any),
            _ => None,
        }
    }
}

/// Global video resolution preference for automatic downloads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResolutionPref {
    /// 1080p.
    #[default]
    P1080,
    /// 2160p / 4K.
    P2160,
    /// 720p.
    P720,
    /// Do not filter by resolution.
    Any,
}

impl ResolutionPref {
    /// Every option in display order.
    pub const ALL: [Self; 4] = [Self::P1080, Self::P2160, Self::P720, Self::Any];

    /// Stable key for segmented/select controls.
    pub const fn key(self) -> &'static str {
        match self {
            Self::P1080 => "1080p",
            Self::P2160 => "2160p",
            Self::P720 => "720p",
            Self::Any => "any",
        }
    }

    /// Display label in the UI.
    pub const fn label(self) -> &'static str {
        match self {
            Self::P1080 => "1080p",
            Self::P2160 => "2160p",
            Self::P720 => "720p",
            Self::Any => "不筛选",
        }
    }

    /// Parses a key back into a [`ResolutionPref`].
    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "1080p" => Some(Self::P1080),
            "2160p" => Some(Self::P2160),
            "720p" => Some(Self::P720),
            "any" => Some(Self::Any),
            _ => None,
        }
    }
}

/// Global container format preference for automatic downloads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FormatPref {
    /// Do not filter by container format.
    #[default]
    Any,
    /// MP4 container.
    Mp4,
    /// MKV container.
    Mkv,
}

impl FormatPref {
    /// Every option in display order.
    pub const ALL: [Self; 3] = [Self::Any, Self::Mp4, Self::Mkv];

    /// Stable key for select controls.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Any => "any",
            Self::Mp4 => "mp4",
            Self::Mkv => "mkv",
        }
    }

    /// Display label in the UI.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Any => "不筛选",
            Self::Mp4 => "MP4",
            Self::Mkv => "MKV",
        }
    }

    /// Parses a select key back into a [`FormatPref`].
    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "any" => Some(Self::Any),
            "mp4" => Some(Self::Mp4),
            "mkv" => Some(Self::Mkv),
            _ => None,
        }
    }
}

const fn default_auto_enabled() -> bool {
    true
}

/// Global automatic-download toggle and quality/subtitle preferences applied
/// to every subscription set to [`AutoDownloadMode::Inherit`](crate::AutoDownloadMode::Inherit).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutoDownloadPrefs {
    /// Whether subscriptions inheriting global preferences download new episodes automatically.
    #[serde(default = "default_auto_enabled")]
    pub enabled: bool,
    /// Preferred subtitle language (`Simplified` by default).
    #[serde(default)]
    pub language: LanguagePref,
    /// Preferred video resolution (`1080p` by default).
    #[serde(default)]
    pub resolution: ResolutionPref,
    /// Preferred container format (`Any` by default).
    #[serde(default)]
    pub format: FormatPref,
}

impl Default for AutoDownloadPrefs {
    fn default() -> Self {
        Self {
            enabled: default_auto_enabled(),
            language: LanguagePref::default(),
            resolution: ResolutionPref::default(),
            format: FormatPref::default(),
        }
    }
}

impl AutoDownloadPrefs {
    /// Compact summary of the active preference filters (e.g. `"简体 · 1080p"` or `"不筛选"`).
    pub fn summary(&self) -> String {
        let mut parts = Vec::new();
        if self.language != LanguagePref::Any {
            parts.push(self.language.label());
        }
        if self.resolution != ResolutionPref::Any {
            parts.push(self.resolution.label());
        }
        if self.format != FormatPref::Any {
            parts.push(self.format.label());
        }
        if parts.is_empty() {
            "不筛选".to_owned()
        } else {
            parts.join(" · ")
        }
    }

    /// Plain-language description of what this global preference does.
    pub fn explanation(&self) -> String {
        if self.language == LanguagePref::Any
            && self.resolution == ResolutionPref::Any
            && self.format == FormatPref::Any
        {
            "不筛选语言与画质，每集自动下载最新发布的一份。".to_owned()
        } else {
            format!(
                "优先下载 {}，自动跳过不匹配的版本，每集只下 1 份。",
                self.summary()
            )
        }
    }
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
    /// Global automatic download preferences shared by inheriting subscriptions.
    #[serde(default)]
    pub auto_download: AutoDownloadPrefs,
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
            auto_download: AutoDownloadPrefs {
                enabled: true,
                language: LanguagePref::Simplified,
                resolution: ResolutionPref::P1080,
                format: FormatPref::Mp4,
            },
        };
        let json = encode(&settings).expect("encodes");
        assert_eq!(decode(&json).expect("decodes"), settings);
        assert_eq!(settings.auto_download.summary(), "简体 · 1080p · MP4");
        let defaults = AutoDownloadPrefs::default();
        assert!(defaults.enabled);
        assert_eq!(defaults.language, LanguagePref::Simplified);
        assert_eq!(defaults.resolution, ResolutionPref::P1080);
        assert_eq!(defaults.summary(), "简体 · 1080p");
        assert!(defaults.explanation().contains("简体 · 1080p"));
        let unfiltered = AutoDownloadPrefs {
            enabled: true,
            language: LanguagePref::Any,
            resolution: ResolutionPref::Any,
            format: FormatPref::Any,
        };
        assert_eq!(unfiltered.summary(), "不筛选");
        assert!(unfiltered.explanation().contains("不筛选语言与画质"));

        // Legacy settings JSON without `auto_download` decodes cleanly to defaults.
        let legacy = decode(r#"{"version":1,"appearance":"light"}"#).expect("decodes legacy");
        assert_eq!(legacy.auto_download, AutoDownloadPrefs::default());

        assert!(decode(r#"{"version":42,"appearance":"light"}"#).is_err());
    }
}
