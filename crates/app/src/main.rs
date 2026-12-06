//! Runs the app directly on the machine's desktop backend (`cargo run`).
//!
//! `nsh run` and `nsh package` build their own runner from `nsh.json`, with
//! the same root component; this binary is the shortest path while
//! developing.

#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

#[cfg(target_os = "linux")]
use nsh_platform_linux as platform;
#[cfg(target_os = "macos")]
use nsh_platform_macos as platform;
#[cfg(target_os = "windows")]
use nsh_platform_windows as platform;

/// The design tokens of `theme.json`, the file `nsh.json` names, so
/// `cargo run` renders the app the way `nsh run` and a package do.
const THEME: &str = include_str!("../../../theme.json");

fn main() -> impl std::process::Termination {
    let tokens = nsh_base::theme_overrides(THEME).unwrap_or_default();
    // The app's UI set: its components and the assets `asset!` names.
    platform::set_ui_sets(vec![nsh_base::registry(), bango_app::registry()]);
    platform::run_app(
        platform::AppSource::Rust(
            platform::Root::of::<bango_app::App>()
                .tokens(tokens)
                .app_id("app.bango.desktop"),
        ),
        platform::AppOptions {
            title: "Bango".to_owned(),
            #[cfg(any(target_os = "linux", target_os = "windows"))]
            app_id: "app.bango.desktop".to_owned(),
            size: (1120, 760),
            ..Default::default()
        },
    )
}
