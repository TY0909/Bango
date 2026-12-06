//! What the system hands the app: magnet links, `.torrent` files and later
//! launches, plus showing and quitting the main window.

use nsh_core::element::desktop::{open_window, quit, window as new_window};
use std::path::Path;

use super::AppState;

/// Shows and focuses the app's main window, from the tray or an external
/// link.
pub fn show_main_window() {
    let Some(window) = open_window(new_window().id("main")) else {
        return;
    };
    window.show();
    window.focus();
}

/// Ends the app, from the tray menu or the settings dialog.
pub fn quit_app() {
    quit();
}

/// Adds a magnet link handed to the app by the system.
pub fn import_url(state: AppState, url: &str) {
    let Some(hash) = bango_core::download::magnet_info_hash(url) else {
        state.toasts().show("无法识别这个磁力链接");
        return;
    };
    let title = bango_core::download::magnet_display_name(url)
        .unwrap_or_else(|| format!("磁力下载 {hash}"));
    state
        .downloads()
        .add(title.clone(), url.to_owned(), state.download_dir());
    state.toasts().show(format!("已加入下载「{title}」"));
    show_main_window();
}

/// Adds a `.torrent` file handed to the app by the system.
pub fn import_file(state: AppState, path: &Path) {
    if !path
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("torrent"))
    {
        return;
    }
    let title = path
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_else(|| "种子下载".to_owned());
    match std::fs::read(path) {
        Ok(bytes) => {
            state
                .downloads()
                .add_torrent(title.clone(), bytes, state.download_dir());
            state.toasts().show(format!("已加入下载「{title}」"));
            show_main_window();
        }
        Err(error) => state.toasts().show(format!("无法读取种子文件:{error}")),
    }
}

/// Adds the paths and links of a launch (a second instance's).
pub fn import_args(state: AppState, args: &[String], cwd: &str) {
    show_main_window();
    for argument in args {
        if argument.starts_with("magnet:") {
            import_url(state, argument);
            continue;
        }
        let path = Path::new(argument);
        let path = if path.is_absolute() {
            path.to_path_buf()
        } else {
            Path::new(cwd).join(path)
        };
        import_file(state, &path);
    }
}
