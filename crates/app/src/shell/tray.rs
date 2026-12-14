//! The system tray icon, menu and reactive download status tooltip.

use std::sync::OnceLock;

use nsh_core::element::desktop::{MenuItem, set_tray, tray};
use nsh_core::prelude::*;

use super::AppState;

const TRAY_ICON_PNG: &[u8] = include_bytes!("../../assets/tray-icon.png");

/// Sets up the system tray icon and keeps its tooltip in sync with active
/// download tasks without rebuilding on every progress tick.
pub fn setup_tray(state: AppState) {
    let active_downloads = computed(move || state.downloads().active_count());
    effect(move || {
        let active = active_downloads.get();
        let chrome = state.chrome();
        set_tray(
            tray()
                .icon(tray_icon_uri())
                .tooltip(tray_tooltip(active))
                .menu([
                    MenuItem::new("显示 Bango").on_select(super::show_main_window),
                    MenuItem::new("下载中心").on_select(move || {
                        super::show_main_window();
                        chrome.set_sheet_open(true);
                    }),
                    MenuItem::separator(),
                    MenuItem::new("退出 Bango").on_select(super::quit_app),
                ])
                .on_click(|_| super::show_main_window()),
        );
    });
}

/// Returns the `data:image/png;base64,...` URI for the embedded tray icon,
/// encoded once per process.
fn tray_icon_uri() -> &'static str {
    static URI: OnceLock<String> = OnceLock::new();
    URI.get_or_init(|| format!("data:image/png;base64,{}", encode_base64(TRAY_ICON_PNG)))
}

/// Formats the tray hover tooltip for the current number of active downloads.
fn tray_tooltip(active_downloads: usize) -> String {
    if active_downloads == 0 {
        "Bango".to_owned()
    } else {
        format!("Bango · 正在下载 {active_downloads} 个任务")
    }
}

/// Standard RFC 4648 base64 encoder without extra crate dependencies.
fn encode_base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = u32::from(*chunk.get(1).unwrap_or(&0));
        let b2 = u32::from(*chunk.get(2).unwrap_or(&0));
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3f) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((triple >> 6) & 0x3f) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(triple & 0x3f) as usize] as char
        } else {
            '='
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{TRAY_ICON_PNG, encode_base64, tray_icon_uri, tray_tooltip};

    #[test]
    fn tray_tooltip_reflects_active_downloads() {
        assert_eq!(tray_tooltip(0), "Bango");
        assert_eq!(tray_tooltip(2), "Bango · 正在下载 2 个任务");
    }

    #[test]
    fn encodes_base64_and_tray_png_uri() {
        assert_eq!(encode_base64(b""), "");
        assert_eq!(encode_base64(b"f"), "Zg==");
        assert_eq!(encode_base64(b"fo"), "Zm8=");
        assert_eq!(encode_base64(b"foo"), "Zm9v");
        assert_eq!(encode_base64(b"foobar"), "Zm9vYmFy");
        assert!(TRAY_ICON_PNG.starts_with(b"\x89PNG\r\n\x1a\n"));
        assert!(tray_icon_uri().starts_with("data:image/png;base64,"));
    }
}
