//! Settings: appearance and the download directory, kept in NSH's storage.

use std::sync::Arc;

use nsh_core::geometry::{Size, px};
use nsh_engine::{EngineConfig, Root};

/// The desktop window the app is designed for.
const DESKTOP: Size<nsh_core::geometry::Points> = Size::new(px(1120.0), px(760.0));
use nsh_testing::{Headless, MemoryStorage, StubNetwork, StubResponse};

fn start(storage: Arc<MemoryStorage>) -> Headless {
    let mut config = EngineConfig::new(Root::of::<bango_app::App>());
    config.storage = Some(storage);
    config.viewport = DESKTOP;
    config.network = Some(Arc::new(StubNetwork::new(
        Vec::<(String, StubResponse)>::new(),
    )));
    Headless::start(config).expect("the app starts headless")
}

/// Opens the settings page from the top tabs.
fn open_settings(app: &mut Headless) {
    app.wait_for("我的订阅").expect("the app renders");
    app.press("设置").expect("the settings tab opens");
    app.wait_for("外观").expect("the page renders");
}

#[test]
fn changing_the_appearance_is_kept() {
    let storage = MemoryStorage::new(Vec::<(String, String)>::new());
    let mut app = start(storage.clone());
    open_settings(&mut app);

    app.press("深色").expect("dark mode is selectable");
    let kept = storage
        .entries()
        .get("settings")
        .cloned()
        .expect("the settings are kept");
    assert!(kept.contains("\"appearance\":\"dark\""), "kept: {kept}");
    drop(app);

    // A second run reads it back and shows it as chosen.
    let mut app = start(storage);
    open_settings(&mut app);
    assert!(
        app.screen()
            .selected("role:tab[深色]")
            .expect("the dark tab is there"),
        "the kept appearance is the chosen one"
    );
}

#[test]
fn a_kept_download_directory_is_shown() {
    let storage = MemoryStorage::new([(
        "settings".to_owned(),
        r#"{"version":1,"appearance":"system","download_dir":"/tmp/bango-downloads"}"#.to_owned(),
    )]);
    let mut app = start(storage);
    open_settings(&mut app);
    app.wait_for("/tmp/bango-downloads")
        .expect("the chosen directory is shown");
}

#[test]
fn keeps_a_settings_document_it_cannot_read() {
    let storage = MemoryStorage::new([("settings".to_owned(), "{broken".to_owned())]);
    let mut app = start(storage.clone());
    open_settings(&mut app);

    assert_eq!(
        storage.entries().get("settings.broken").map(String::as_str),
        Some("{broken"),
        "the unreadable document is kept aside"
    );
}
