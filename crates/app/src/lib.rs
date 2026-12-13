//! Bango's Rust UI: the root component the runners mount.
//!
//! The app is one crate of screens, the design system (`ui`) and the shell,
//! over the framework-independent `bango-core` crate. `nsh.json` names
//! [`App`] as the root; `#![native_module]` is what an embedded entry would
//! import, kept so the root can be embedded later without restructuring.

use nsh_core::desktop::{QuitMode, WindowAttributes};
use nsh_core::element::desktop::{current_window, on_reopen, set_quit_mode, window as app_window};
use nsh_core::prelude::*;

mod components;
mod data;
mod screens;
mod shell;
pub mod ui;

pub use shell::AppState;

/// The app's UI set: what an entry may import from `bango/native`.
#[native_module("bango/native")]
fn native(registry: &mut Registry) {
    registry.register::<App>();
}

/// The root component: the first window's content on the desktops.
#[component]
pub fn App() -> impl IntoElement {
    let state = AppState::new();
    // The design system gallery is a development page: no tab, and this
    // shortcut only in a development build.
    #[cfg(debug_assertions)]
    on_key("mod+shift+d", move |_| state.toggle_gallery());
    on_key("mod+k", move |_| state.focus_search());
    on_key("mod+,", move |_| {
        state.set_settings_open(!state.settings_open())
    });
    provide_context(state);
    set_quit_mode(QuitMode::Explicit);
    on_reopen(shell::show_main_window);

    // The system hands the app files, links and later launches; they go to
    // the download engine wherever the app is.
    spawn(async move {
        loop {
            let files = next_open_files().await;
            for file in files {
                shell::import_file(state, &file);
            }
        }
    });
    spawn(async move {
        loop {
            let url = next_url_scheme_open().await;
            shell::import_url(state, &url);
        }
    });
    spawn(async move {
        loop {
            let launch = next_second_instance().await;
            shell::import_args(state, &launch.args, &launch.cwd);
        }
    });

    let tray_ready = signal(false);
    let content = move || {
        if !tray_ready.get_untracked() {
            tray_ready.set(true);
            let window = current_window();
            let close_window = window.clone();
            window.on_close_press(move |_| close_window.hide());
            shell::setup_tray(state);
        }
        shell::shell(state)
    };
    let mut attributes = WindowAttributes::default();
    attributes.close_on_press = Some(false);
    app_window()
        .id("main")
        .attributes(attributes)
        .content(content)
}
