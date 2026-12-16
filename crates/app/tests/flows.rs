//! End-to-end UI flows: home calendar, detail page, Mikan episodes,
//! local catalog search with delta persistence, episode pagination, magnet copy,
//! and macOS reopen behavior.

use std::sync::Arc;

use nsh_core::geometry::{Size, px};
use nsh_engine::{EngineConfig, Root};
use nsh_testing::{Headless, MemoryStorage, StubNetwork, StubResponse};

const DESKTOP: Size<nsh_core::geometry::Points> = Size::new(px(1120.0), px(760.0));

fn home_json() -> String {
    let today = bango_core::Weekday::today().label();
    format!(
        r#"{{
  "items": [
    {{
      "id": 4111,
      "title": "葬送的芙莉莲",
      "titleOriginal": "葬送のフリーレン",
      "type": "TV",
      "dayOfWeek": "{today}",
      "coverUrl": "/images/Bangumi/202610/frieren.jpg",
      "startDate": "2026-10-02T00:00:00",
      "seasons": [{{ "year": 2026, "season": "秋" }}]
    }},
    {{
      "id": 4112,
      "title": "蓦然回首 剧场版",
      "titleOriginal": "ルックバック",
      "type": "剧场版",
      "dayOfWeek": "{today}",
      "coverUrl": "/images/Bangumi/202610/lookback.jpg",
      "startDate": "2026-10-03T00:00:00",
      "seasons": [{{ "year": 2026, "season": "秋" }}]
    }}
  ]
}}"#
    )
}

const DETAIL_FRIEREN: &str = r#"{
  "id": 4111,
  "title": "葬送的芙莉莲",
  "titleOriginal": "葬送のフリーレン",
  "type": "TV",
  "dayOfWeek": "星期五",
  "coverUrl": "/images/Bangumi/202610/frieren.jpg",
  "description": "打倒魔王之后，精灵魔法使芙莉莲踏上了理解人类的旅途。",
  "seasons": [{ "year": 2026, "season": "秋" }],
  "subtitleGroups": [
    { "id": 615, "name": "樱都字幕组", "episodeCount": 1 }
  ]
}"#;

const EPISODES_FRIEREN: &str = r#"{
  "hasMore": false,
  "items": [
    {
      "title": "葬送的芙莉莲 - 28 [1080p]",
      "magnetUrl": "magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567",
      "torrentUrl": "http://mikanani.me/Download/20261002/0123456789abcdef0123456789abcdef01234567.torrent",
      "size": "1.20 GB",
      "publishedAt": "2026-11-21T18:08:27.109Z",
      "bangumiId": 4111,
      "subtitleGroupId": 615,
      "subtitleGroupName": "樱都字幕组"
    }
  ]
}"#;

const DETAIL_JOJO_DIAMOND: &str = r#"{
  "id": 688,
  "title": "JOJO的奇妙冒险 不灭钻石",
  "type": "TV",
  "coverUrl": "/images/Bangumi/201604/6ba17d4c.jpg",
  "seasons": [{ "year": 2016, "season": "春" }],
  "subtitleGroups": [
    { "id": 615, "name": "樱都字幕组", "episodeCount": 1 }
  ]
}"#;

const EPISODES_JOJO_DIAMOND: &str = r#"{
  "hasMore": false,
  "items": [
    {
      "title": "[樱都字幕组] JOJO的奇妙冒险 不灭钻石 01-39 合集 [1080p]",
      "magnetUrl": "magnet:?xt=urn:btih:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
      "size": "5.00 GB",
      "publishedAt": "2016-12-25T12:00:00Z",
      "bangumiId": 688,
      "subtitleGroupId": 615,
      "subtitleGroupName": "樱都字幕组"
    }
  ]
}"#;

fn json(body: &str) -> StubResponse {
    let mut response = StubResponse::default();
    response.status = 200;
    response.headers = vec![("content-type".to_owned(), "application/json".to_owned())];
    response.body = body.as_bytes().to_vec();
    response
}

fn start(network: Arc<StubNetwork>) -> Headless {
    let mut config = EngineConfig::new(Root::of::<bango_app::App>());
    config.viewport = DESKTOP;
    config.network = Some(network);
    Headless::start(config).expect("the app starts headless")
}

fn start_with_storage(storage: Arc<MemoryStorage>, network: Arc<StubNetwork>) -> Headless {
    let mut config = EngineConfig::new(Root::of::<bango_app::App>());
    config.storage = Some(storage);
    config.viewport = DESKTOP;
    config.network = Some(network);
    Headless::start(config).expect("the app starts headless")
}

#[test]
fn home_detail_and_magnet_copy_flow() {
    let base = bango_core::api::BASE_URL;
    let frieren_id = bango_core::BangumiId::new(4111);
    let group_id = bango_core::SubgroupId::new(615);
    let today = bango_core::Weekday::today();
    let mut app = start(Arc::new(StubNetwork::new([
        (format!("GET {base}/api/v1/bangumi"), json(&home_json())),
        (
            format!("GET {base}/api/v1/bangumi/4111"),
            json(DETAIL_FRIEREN),
        ),
        (
            format!(
                "GET {}",
                bango_core::api::episodes_url(
                    frieren_id,
                    1,
                    bango_core::api::EPISODES_PAGE_SIZE,
                    Some(group_id)
                )
            ),
            json(EPISODES_FRIEREN),
        ),
    ])));
    app.wait_for("葬送的芙莉莲").expect("home renders");
    assert!(
        app.screen().accessibility_state("全部").is_err(),
        "All tab is removed"
    );
    assert!(
        app.screen().accessibility_state("蓦然回首 剧场版").is_err(),
        "movies stay isolated under the 剧场版 tab instead of duplicating on weekday tabs"
    );
    assert!(
        app.screen()
            .selected(&format!("role:tab[{}]", today.short_label()))
            .expect("today tab exists"),
        "today's weekday tab is selected by default"
    );
    app.press("role:button[葬送的芙莉莲]")
        .expect("card opens detail");
    app.wait_for("樱都字幕组(1)")
        .expect("subtitle group renders");
    app.wait_for("葬送的芙莉莲 - 28 [1080p]")
        .expect("episode renders");
    app.press("label:复制磁力链接").expect("copy magnet");
    app.wait_for("已复制磁力链接").expect("copy toast shows");
    app.press("label:返回").expect("returns to home");
    app.wait_for("葬送的芙莉莲").expect("home is back");
    app.press("role:tab[剧场版]")
        .expect("switches to Movie tab");
    app.wait_for("蓦然回首 剧场版")
        .expect("movie renders under 剧场版 tab");
}

#[test]
fn local_search_finds_seed_and_persists_current_season_offline() {
    let base = bango_core::api::BASE_URL;
    let today = bango_core::Weekday::today().label();
    let live_home = format!(
        r#"{{
  "items": [
    {{
      "id": 999001,
      "title": "星海回响测试新番",
      "titleOriginal": "Hoshiumi Echo Test",
      "type": "TV",
      "dayOfWeek": "{today}",
      "coverUrl": "/images/Bangumi/202610/hoshiumi.jpg",
      "seasons": [{{ "year": 2026, "season": "秋" }}]
    }}
  ]
}}"#
    );
    let storage = MemoryStorage::new(Vec::<(String, String)>::new());
    let network = Arc::new(StubNetwork::new([(
        format!("GET {base}/api/v1/bangumi"),
        json(&live_home),
    )]));
    let mut app = start_with_storage(storage.clone(), network.clone());
    app.wait_for("星海回响测试新番").expect("home renders");

    // Search bundled historical seed locally (no network requests beyond home).
    app.type_text("label:搜索番剧", "JOJO")
        .expect("types query");
    app.press_key("Enter").expect("submits search");
    app.wait_for("JOJO的奇妙冒险 不灭钻石")
        .expect("historical seed entry renders");
    app.wait_for("飙马野郎 JOJO的奇妙冒险 第一赛段")
        .expect("current seed entry renders");
    assert_eq!(
        network.requests().len(),
        1,
        "local search must not issue search HTTP requests"
    );
    app.press("label:返回").expect("returns to home");

    // Search newly fetched current-season item by original title.
    app.type_text("label:搜索番剧", "Hoshiumi")
        .expect("types original title query");
    app.press_key("Enter").expect("submits search");
    app.wait_for("星海回响测试新番")
        .expect("current-season item matched by original title");

    let delta = storage
        .entries()
        .get("catalog.delta")
        .cloned()
        .expect("catalog.delta is persisted");
    assert!(delta.contains("999001"), "delta: {delta}");
    drop(app);

    // Restart completely offline: persisted home cache renders immediately
    // without network errors, and persisted current-season item remains searchable.
    let mut offline_app = start_with_storage(
        storage,
        Arc::new(StubNetwork::new(Vec::<(String, StubResponse)>::new())),
    );
    offline_app
        .wait_for("星海回响测试新番")
        .expect("cached home renders offline immediately");
    assert!(
        offline_app
            .screen()
            .accessibility_state("载入失败")
            .is_err(),
        "cached home must not show error offline"
    );
    offline_app
        .type_text("label:搜索番剧", "星海回响")
        .expect("types offline search query");
    offline_app
        .press_key("Enter")
        .expect("submits offline search");
    offline_app
        .wait_for("星海回响测试新番")
        .expect("persisted delta survives restart and works offline");
}

#[test]
fn home_cache_ttl_and_origin_persistence_handle_fresh_stale_and_broken_docs() {
    let base = bango_core::api::BASE_URL;
    let today = bango_core::Weekday::today();
    let season = bango_core::Season::current();
    let make_cache = |fetched_at_unix: i64, title: &str| {
        bango_core::home_cache::encode(&bango_core::HomeCache {
            fetched_at_unix,
            season,
            items: vec![bango_core::Bangumi {
                id: bango_core::BangumiId::new(4111),
                title: title.to_owned(),
                original_title: None,
                kind: bango_core::BangumiKind::Tv,
                cover_url: Some("/images/Bangumi/202610/frieren.jpg".to_owned()),
                broadcast_day: Some(today),
                start_date: None,
                updated_at: None,
                description: None,
                seasons: vec![season],
                groups: Vec::new(),
            }],
        })
        .expect("encodes cache")
    };

    // 1. Fresh home cache makes 0 HTTP requests on startup.
    let now_unix = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs() as i64);
    let fresh_storage =
        MemoryStorage::new([("home.cache".to_owned(), make_cache(now_unix, "缓存芙莉莲"))]);
    let fresh_network = Arc::new(StubNetwork::new(Vec::<(String, StubResponse)>::new()));
    let mut fresh_app = start_with_storage(fresh_storage, fresh_network.clone());
    fresh_app
        .wait_for("缓存芙莉莲")
        .expect("fresh cache renders immediately");
    assert_eq!(
        fresh_network.requests().len(),
        0,
        "fresh home.cache must not issue GET /api/v1/bangumi on startup"
    );
    drop(fresh_app);

    // 2. Stale cache (>= 6h) renders cached item first, then silently refreshes in background.
    let stale_time = now_unix - bango_core::home_cache::HOME_CACHE_TTL_SECS - 3600;
    let stale_storage = MemoryStorage::new([(
        "home.cache".to_owned(),
        make_cache(stale_time, "旧缓存番剧"),
    )]);
    let stale_network = Arc::new(StubNetwork::new([(
        format!("GET {base}/api/v1/bangumi"),
        json(&home_json()),
    )]));
    let mut stale_app = start_with_storage(stale_storage.clone(), stale_network.clone());
    stale_app
        .wait_for("葬送的芙莉莲")
        .expect("stale cache triggers background refresh and updates listing");
    assert_eq!(
        stale_network.requests().len(),
        1,
        "stale home.cache triggers one background refresh"
    );
    drop(stale_app);

    // 3. Stale cache offline continues showing cached items without falling back to error_card.
    let stale_offline_storage = MemoryStorage::new([(
        "home.cache".to_owned(),
        make_cache(stale_time, "离线兜底旧缓存"),
    )]);
    let mut stale_offline_app = start_with_storage(
        stale_offline_storage,
        Arc::new(StubNetwork::new(Vec::<(String, StubResponse)>::new())),
    );
    stale_offline_app
        .wait_for("离线兜底旧缓存")
        .expect("offline stale cache remains visible");
    assert!(
        stale_offline_app
            .screen()
            .accessibility_state("载入失败")
            .is_err(),
        "cached listing must suppress error_card when background refresh fails"
    );
    drop(stale_offline_app);

    // 4. Unreadable home.cache and catalog.origin documents are quarantined to *.broken.
    let broken_storage = MemoryStorage::new([
        ("home.cache".to_owned(), "{broken-home".to_owned()),
        ("catalog.origin".to_owned(), "{broken-origin".to_owned()),
    ]);
    let mut broken_app = start_with_storage(
        broken_storage.clone(),
        Arc::new(StubNetwork::new([(
            format!("GET {base}/api/v1/bangumi"),
            json(&home_json()),
        )])),
    );
    broken_app
        .wait_for("葬送的芙莉莲")
        .expect("recovers with network fetch when home.cache is broken");
    let entries = broken_storage.entries();
    assert_eq!(
        entries.get("home.cache.broken").map(String::as_str),
        Some("{broken-home"),
        "broken home.cache is quarantined: {entries:?}"
    );
    assert_eq!(
        entries.get("catalog.origin.broken").map(String::as_str),
        Some("{broken-origin"),
        "broken catalog.origin is quarantined: {entries:?}"
    );
}

#[test]
fn search_to_detail_preserves_stack_and_weekday_empty_state() {
    let base = bango_core::api::BASE_URL;
    let jojo_id = bango_core::BangumiId::new(688);
    let group_id = bango_core::SubgroupId::new(615);
    let today = bango_core::Weekday::today();
    let empty_day = today.next();
    let frieren_only_home = format!(
        r#"{{
  "items": [
    {{
      "id": 4111,
      "title": "葬送的芙莉莲",
      "titleOriginal": "葬送のフリーレン",
      "type": "TV",
      "dayOfWeek": "{}",
      "coverUrl": "/images/Bangumi/202610/frieren.jpg",
      "seasons": [{{ "year": 2026, "season": "秋" }}]
    }}
  ]
}}"#,
        today.label()
    );
    let mut app = start(Arc::new(StubNetwork::new([
        (
            format!("GET {base}/api/v1/bangumi"),
            json(&frieren_only_home),
        ),
        (
            format!("GET {base}/api/v1/bangumi/688"),
            json(DETAIL_JOJO_DIAMOND),
        ),
        (
            format!(
                "GET {}",
                bango_core::api::episodes_url(
                    jojo_id,
                    1,
                    bango_core::api::EPISODES_PAGE_SIZE,
                    Some(group_id)
                )
            ),
            json(EPISODES_JOJO_DIAMOND),
        ),
    ])));

    app.wait_for("葬送的芙莉莲").expect("home renders");
    app.press(empty_day.short_label())
        .expect("weekday filter tab");
    app.wait_for("这一天没有新番")
        .expect("weekday tab empty state renders");
    app.press("剧场版").expect("movie filter tab");
    app.wait_for("当前没有剧场版")
        .expect("movie tab empty state renders");
    app.press(today.short_label()).expect("back to today tab");

    app.type_text("label:搜索番剧", "JOJO 不灭")
        .expect("types multi-token query");
    app.press_key("Enter").expect("submits search");
    app.wait_for("搜索结果（1）")
        .expect("search renders exact multi-token match");
    app.press("role:button[JOJO的奇妙冒险 不灭钻石]")
        .expect("opens detail from search");
    app.wait_for("樱都字幕组(1)").expect("detail renders");
    app.press("label:返回").expect("pops detail back to search");
    app.wait_for("搜索结果（1）")
        .expect("search results remain on stack under detail");
    app.press("label:返回").expect("pops search back to home");
    app.wait_for("我的订阅").expect("home top bar is back");

    let mut offline = start(Arc::new(StubNetwork::new(
        Vec::<(String, StubResponse)>::new(),
    )));
    offline.wait_for("载入失败").expect("shows error state");
}

#[test]
fn detail_episode_pagination_reports_failure_and_retries() {
    let base = bango_core::api::BASE_URL;
    let frieren_id = bango_core::BangumiId::new(4111);
    let group_id = bango_core::SubgroupId::new(615);
    let page_1 = r#"{
  "hasMore": true,
  "items": [
    {
      "title": "葬送的芙莉莲 - 28 [1080p]",
      "magnetUrl": "magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567",
      "size": "1.20 GB",
      "publishedAt": "2026-11-21T18:08:27.109Z",
      "bangumiId": 4111,
      "subtitleGroupId": 615,
      "subtitleGroupName": "樱都字幕组"
    }
  ]
}"#;
    let mut err_response = StubResponse::default();
    err_response.status = 500;
    err_response.body = b"error".to_vec();

    let mut app = start(Arc::new(StubNetwork::new([
        (format!("GET {base}/api/v1/bangumi"), json(&home_json())),
        (
            format!("GET {base}/api/v1/bangumi/4111"),
            json(DETAIL_FRIEREN),
        ),
        (
            format!(
                "GET {}",
                bango_core::api::episodes_url(
                    frieren_id,
                    1,
                    bango_core::api::EPISODES_PAGE_SIZE,
                    Some(group_id)
                )
            ),
            json(page_1),
        ),
        (
            format!(
                "GET {}",
                bango_core::api::episodes_url(
                    frieren_id,
                    2,
                    bango_core::api::EPISODES_PAGE_SIZE,
                    Some(group_id)
                )
            ),
            err_response,
        ),
    ])));

    app.wait_for("葬送的芙莉莲").expect("home renders");
    app.press("role:button[葬送的芙莉莲]")
        .expect("opens detail");
    app.wait_for("葬送的芙莉莲 - 28 [1080p]")
        .expect("page 1 episode renders");
    app.press("加载更多资源").expect("triggers page 2");
    app.wait_for("重试加载")
        .expect("load more failure offers retry while keeping page 1");
    app.wait_for("葬送的芙莉莲 - 28 [1080p]")
        .expect("page 1 episode stays visible");
}

#[test]
fn closing_main_window_hides_and_reopen_shows_it() {
    let base = bango_core::api::BASE_URL;
    let mut config = EngineConfig::new(Root::of::<bango_app::App>());
    config.viewport = DESKTOP;
    config.environment.os = nsh_core::platform::Os::MacOs;
    config.network = Some(Arc::new(StubNetwork::new([(
        format!("GET {base}/api/v1/bangumi"),
        json(&home_json()),
    )])));
    let mut app = Headless::start(config).expect("the app starts headless");
    app.wait_for("葬送的芙莉莲").expect("home renders");

    let initial = app
        .window_state("main")
        .expect("window state")
        .expect("main window exists");
    assert!(initial.visible, "main window starts visible");

    app.press_window_close("main").expect("closes main window");
    assert!(!app.quit(), "explicit quit mode keeps app alive");
    let hidden = app
        .window_state("main")
        .expect("window state")
        .expect("main window remains mounted while hidden");
    assert!(!hidden.visible, "closing main window hides it");

    app.reopen().expect("reopens app");
    let reopened = app
        .window_state("main")
        .expect("window state")
        .expect("main window exists after reopen");
    assert!(reopened.visible, "reopen shows main window again");
    assert!(reopened.focused, "reopen focuses main window");
}
