//! Settings: appearance and the download directory, kept in NSH's storage.

use std::sync::Arc;

use nsh_core::geometry::{Size, px};
use nsh_engine::{EngineConfig, Root};

/// The desktop window the app is designed for.
const DESKTOP: Size<nsh_core::geometry::Points> = Size::new(px(1120.0), px(760.0));
use nsh_testing::{Headless, MemoryStorage, StubNetwork, StubResponse};

fn start(storage: Arc<MemoryStorage>) -> Headless {
    start_with_network(storage, Vec::new())
}

fn start_with_network(
    storage: Arc<MemoryStorage>,
    routes: Vec<(String, StubResponse)>,
) -> Headless {
    let mut config = EngineConfig::new(Root::of::<bango_app::App>());
    config.storage = Some(storage);
    config.viewport = DESKTOP;
    config.network = Some(Arc::new(StubNetwork::new(routes)));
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

fn stub_response(status: u16, body: impl Into<String>) -> StubResponse {
    let mut response = StubResponse::default();
    response.status = status;
    response.headers = vec![("content-type".to_owned(), "application/json".to_owned())];
    response.body = body.into().into_bytes();
    response
}

#[test]
fn checking_for_updates_reports_up_to_date() {
    let storage = MemoryStorage::new(Vec::<(String, String)>::new());
    let platform = nsh_updater::platform();
    let ver = env!("CARGO_PKG_VERSION");
    let manifest = format!(
        r#"{{"id":"app.bango.desktop","version":"{ver}","platforms":{{"{platform}":{{"url":"https://github.com/TY0909/Bango/releases/download/v{ver}/Bango-{ver}-{platform}.tar.gz","sha256":"{}"}}}}}}"#,
        "0".repeat(64)
    );
    let mut app = start_with_network(
        storage,
        vec![(
            "https://github.com/TY0909/Bango/releases/latest/download/latest.json".to_owned(),
            stub_response(200, manifest),
        )],
    );
    open_settings(&mut app);
    app.press("检查更新").expect("check updates button exists");
    app.wait_for("当前已是最新版本")
        .expect("up-to-date status is shown");
}

#[test]
fn checking_for_updates_shows_newer_version() {
    let storage = MemoryStorage::new(Vec::<(String, String)>::new());
    let platform = nsh_updater::platform();
    let manifest = format!(
        r#"{{"id":"app.bango.desktop","version":"9.9.9","notes":"Bug fixes","platforms":{{"{platform}":{{"url":"https://github.com/TY0909/Bango/releases/download/v9.9.9/Bango-9.9.9-{platform}.tar.gz","sha256":"{}"}}}}}}"#,
        "a".repeat(64)
    );
    let mut app = start_with_network(
        storage,
        vec![(
            "https://github.com/TY0909/Bango/releases/latest/download/latest.json".to_owned(),
            stub_response(200, manifest),
        )],
    );
    open_settings(&mut app);
    app.press("检查更新").expect("check updates button exists");
    app.wait_for("发现新版本 v9.9.9，请前往发布页下载更新。")
        .expect("available version is shown");
    app.wait_for("前往下载")
        .expect("manual download button is shown in headless mode");
}

#[test]
fn checking_for_updates_shows_error_on_http_failure() {
    let storage = MemoryStorage::new(Vec::<(String, String)>::new());
    let mut app = start_with_network(
        storage,
        vec![(
            "https://github.com/TY0909/Bango/releases/latest/download/latest.json".to_owned(),
            stub_response(503, "unavailable"),
        )],
    );
    open_settings(&mut app);
    app.press("检查更新").expect("check updates button exists");
    app.wait_for("更新失败：服务器返回 HTTP 503")
        .expect("error status is shown");
}

#[test]
fn global_auto_download_prefs_are_kept() {
    let storage = MemoryStorage::new(Vec::<(String, String)>::new());
    let mut app = start(storage.clone());
    open_settings(&mut app);

    assert!(
        app.screen().accessibility_state("立即检查").is_err(),
        "manual episode check button moved out of settings"
    );
    assert_eq!(
        app.screen()
            .accessibility_state("role:switch[自动下载新剧集]")
            .expect("switch is there")
            .checked,
        Some(nsh_core::Checked::True),
        "global auto download switch is enabled by default"
    );
    app.wait_for("字幕语言")
        .expect("language segmented row is visible by default");
    assert!(
        app.screen()
            .selected("role:tab[简体]")
            .expect("default language tab is there"),
        "default language is simplified"
    );
    assert!(
        app.screen()
            .selected("role:tab[1080p]")
            .expect("default resolution tab is there"),
        "default resolution is 1080p"
    );
    app.press("role:tab[繁体]")
        .expect("traditional language tab can be selected");
    app.press("role:switch[自动下载新剧集]")
        .expect("global auto download switch can be toggled off");

    let kept = storage
        .entries()
        .get("settings")
        .cloned()
        .expect("settings kept");
    assert!(kept.contains("\"enabled\":false"), "kept: {kept}");
    assert!(
        kept.contains("\"language\":\"traditional\""),
        "kept: {kept}"
    );
    assert!(kept.contains("\"resolution\":\"p1080\""), "kept: {kept}");
    drop(app);

    let mut app = start(storage);
    open_settings(&mut app);
    assert_eq!(
        app.screen()
            .accessibility_state("role:switch[自动下载新剧集]")
            .expect("switch is there")
            .checked,
        Some(nsh_core::Checked::False),
        "global auto download switch remains disabled across restart"
    );
    app.press("role:switch[自动下载新剧集]")
        .expect("global auto download switch can be re-enabled");
    app.wait_for("字幕语言")
        .expect("language segmented row reappears");
    assert!(
        app.screen()
            .selected("role:tab[繁体]")
            .expect("traditional tab stays selected"),
        "kept language preference remains selected"
    );
}
