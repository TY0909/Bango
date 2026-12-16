//! Subscriptions: kept in NSH's storage, shown on their page.
//!
//! `MemoryStorage` stands in for the device: the test reads what was kept
//! and hands the same storage to a second app, as a restart would.

use std::sync::Arc;

use nsh_core::geometry::{Size, px};
use nsh_engine::{EngineConfig, Root};

/// The desktop window the app is designed for.
const DESKTOP: Size<nsh_core::geometry::Points> = Size::new(px(1120.0), px(760.0));
use nsh_testing::{Headless, MemoryStorage, StubNetwork, StubResponse};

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
      "seasons": [{{ "year": 2026, "season": "秋" }}]
    }}
  ]
}}"#
    )
}

const DETAIL: &str = r#"{
  "id": 4111,
  "title": "葬送的芙莉莲",
  "titleOriginal": "葬送のフリーレン",
  "type": "TV",
  "coverUrl": "/images/Bangumi/202610/frieren.jpg",
  "seasons": [{ "year": 2026, "season": "秋" }],
  "subtitleGroups": [
    { "id": 615, "name": "樱都字幕组", "episodeCount": 2 },
    { "id": 616, "name": "喵萌奶茶屋", "episodeCount": 1 }
  ]
}"#;

const DETAIL_EPISODES: &str = r#"{
  "hasMore": false,
  "items": [
    {
      "title": "葬送的芙莉莲 - 28",
      "magnetUrl": "magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567",
      "size": "1.20 GB",
      "publishedAt": "2026-10-05T12:00:00.000Z",
      "bangumiId": 4111,
      "subtitleGroupId": 615,
      "subtitleGroupName": "樱都字幕组"
    },
    {
      "title": "葬送的芙莉莲 - 27",
      "magnetUrl": "magnet:?xt=urn:btih:2222222222222222222222222222222222222222",
      "size": "1.20 GB",
      "publishedAt": "2026-09-28T12:00:00.000Z",
      "bangumiId": 4111,
      "subtitleGroupId": 615,
      "subtitleGroupName": "樱都字幕组"
    }
  ]
}"#;

const GROUP_2_EPISODES: &str = r#"{
  "hasMore": false,
  "items": [
    {
      "title": "[喵萌] 葬送的芙莉莲 - 01",
      "magnetUrl": "magnet:?xt=urn:btih:1111111111111111111111111111111111111111",
      "size": "500.0 MB",
      "publishedAt": "2026-10-04T12:00:00.000Z",
      "bangumiId": 4111,
      "subtitleGroupId": 616,
      "subtitleGroupName": "喵萌奶茶屋"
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

fn routes() -> Arc<StubNetwork> {
    let base = bango_core::api::BASE_URL;
    let id = bango_core::BangumiId::new(4111);
    let page_size = bango_core::api::EPISODES_PAGE_SIZE;
    Arc::new(StubNetwork::new([
        (format!("GET {base}/api/v1/bangumi"), json(&home_json())),
        (format!("GET {base}/api/v1/bangumi/4111"), json(DETAIL)),
        (
            format!(
                "GET {}",
                bango_core::api::episodes_url(
                    id,
                    1,
                    page_size,
                    Some(bango_core::SubgroupId::new(615))
                )
            ),
            json(DETAIL_EPISODES),
        ),
        (
            format!(
                "GET {}",
                bango_core::api::episodes_url(
                    id,
                    1,
                    page_size,
                    Some(bango_core::SubgroupId::new(616))
                )
            ),
            json(GROUP_2_EPISODES),
        ),
    ]))
}

fn start(storage: Arc<MemoryStorage>, network: Arc<StubNetwork>) -> Headless {
    let mut config = EngineConfig::new(Root::of::<bango_app::App>());
    config.storage = Some(storage);
    config.viewport = DESKTOP;
    config.network = Some(network);
    Headless::start(config).expect("the app starts headless")
}

/// Opens the detail page of the only listing item.
fn open_detail(app: &mut Headless) {
    app.wait_for("葬送的芙莉莲").expect("the listing renders");
    app.press("role:button[葬送的芙莉莲]")
        .expect("a card is pressable");
    app.wait_for("樱都字幕组(2)")
        .expect("the detail page shows the first group");
}

#[test]
fn can_remove_the_subscriptions_folder_with_it() {
    let base = std::env::temp_dir().join(format!(
        "bango-cancel-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("a clock")
            .as_nanos()
    ));
    std::fs::create_dir_all(&base).expect("the download directory");
    let folder = base.join("葬送的芙莉莲 - 樱都字幕组");
    let storage = MemoryStorage::new([(
        "settings".to_owned(),
        format!(r#"{{"version":1,"download_dir":"{}"}}"#, base.display()),
    )]);
    let mut app = start(storage, routes());
    app.wait_for("葬送的芙莉莲").expect("the listing renders");
    app.press("role:button[葬送的芙莉莲]")
        .expect("a card is pressable");
    app.wait_for("樱都字幕组(2)")
        .expect("the first group is shown");
    app.press("订阅").expect("the group can be subscribed");
    app.press("回到主页").expect("home is one press away");
    app.press("我的订阅").expect("the subscriptions open");
    app.wait_for("樱都字幕组")
        .expect("the subscription card renders");

    std::fs::create_dir_all(&folder).expect("the subscription folder");
    app.press("label:葬送的芙莉莲 更多操作")
        .expect("the card menu opens");
    app.press("取消订阅").expect("the row can be left");
    app.wait_for("同时删除对应文件夹")
        .expect("the confirmation asks about the folder");
    app.press("role:checkbox[同时删除对应文件夹]")
        .expect("the folder can be chosen");
    app.press("确认取消")
        .expect("the cancellation is confirmed");
    app.wait_for("还没有订阅")
        .expect("the page says it is empty");
    app.wait_for("已删除对应的下载文件夹")
        .expect("the folder deletion toast shows");
    assert!(!folder.exists(), "the folder was removed");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn subscribing_persists_across_runs() {
    let storage = MemoryStorage::new(Vec::<(String, String)>::new());
    let mut app = start(storage.clone(), routes());
    open_detail(&mut app);

    app.press("订阅").expect("the group can be subscribed");
    app.wait_for("已订阅").expect("the button flips");
    app.press("回到主页").expect("home is one press away");
    app.wait_for("葬送的芙莉莲").expect("the listing is back");
    app.press("我的订阅").expect("the subscriptions open");

    let entries = storage.entries();
    let kept = entries.get("subscriptions").expect("the document is kept");
    assert!(kept.contains("\"group_id\":615"), "kept: {kept}");
    assert!(
        kept.contains("\"group_name\":\"樱都字幕组\""),
        "kept: {kept}"
    );
    app.wait_for("樱都字幕组").expect("the page lists the row");
    drop(app);

    // A second run, with the same device storage.
    let mut app = start(storage.clone(), routes());
    app.wait_for("葬送的芙莉莲").expect("the listing renders");
    app.press("我的订阅").expect("the subscriptions open");
    app.wait_for("樱都字幕组")
        .expect("the subscription survived the restart");
}

#[test]
fn subscribes_the_group_chosen_by_its_tab() {
    let storage = MemoryStorage::new(Vec::<(String, String)>::new());
    let mut app = start(storage.clone(), routes());
    app.wait_for("葬送的芙莉莲").expect("the listing renders");
    app.press("role:button[葬送的芙莉莲]")
        .expect("a card is pressable");
    app.wait_for("喵萌奶茶屋(1)")
        .expect("the other group is a tab");

    app.press("喵萌奶茶屋(1)")
        .expect("the other group can be chosen");
    app.press("订阅")
        .expect("the chosen group can be subscribed");
    app.wait_for("已订阅").expect("the button flips");

    let kept = storage
        .entries()
        .get("subscriptions")
        .cloned()
        .expect("the document is kept");
    assert!(kept.contains("\"group_id\":616"), "kept: {kept}");
    assert!(
        kept.contains("\"group_name\":\"喵萌奶茶屋\""),
        "kept: {kept}"
    );
}

#[test]
fn opens_the_downloaded_episodes() {
    let base = std::env::temp_dir().join(format!(
        "bango-downloaded-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("a clock")
            .as_nanos()
    ));
    std::fs::create_dir_all(&base).expect("the download directory");
    let release = base
        .join("葬送的芙莉莲 - 樱都字幕组")
        .join("葬送的芙莉莲 - 28");
    std::fs::create_dir_all(&release).expect("the release folder");
    let storage = MemoryStorage::new([(
        "settings".to_owned(),
        format!(r#"{{"version":1,"download_dir":"{}"}}"#, base.display()),
    )]);
    let mut app = start(storage, routes());
    app.wait_for("葬送的芙莉莲").expect("the listing renders");
    app.press("role:button[葬送的芙莉莲]")
        .expect("a card is pressable");
    app.wait_for("樱都字幕组(2)")
        .expect("the first group is shown");
    app.press("订阅").expect("the group can be subscribed");
    app.press("回到主页").expect("home is one press away");
    app.press("我的订阅").expect("the subscriptions open");
    app.press("role:button[葬送的芙莉莲 已下载剧集]")
        .expect("the subscription card opens its downloads");
    app.wait_for("葬送的芙莉莲 - 28")
        .expect("the downloaded release is listed");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn keeps_the_automatic_download_settings() {
    let storage = MemoryStorage::new(Vec::<(String, String)>::new());
    let mut app = start(storage.clone(), routes());
    app.wait_for("葬送的芙莉莲").expect("the listing renders");
    app.press("role:button[葬送的芙莉莲]")
        .expect("a card is pressable");
    app.wait_for("樱都字幕组(2)")
        .expect("the first group is shown");
    app.press("订阅").expect("the group can be subscribed");
    app.wait_for("已订阅").expect("the button flips");
    app.press("回到主页").expect("home is one press away");
    app.press("我的订阅").expect("the subscriptions open");
    app.wait_for("樱都字幕组").expect("the card renders");

    app.press("label:葬送的芙莉莲 更多操作")
        .expect("the card menu opens");
    app.press("自动下载设置")
        .expect("the settings dialog opens");
    app.wait_for("订阅设置").expect("the dialog opens");
    app.press("role:tab[自定义]")
        .expect("custom mode tab can be selected");
    app.wait_for("包含规则").expect("the dialog has rules");
    app.type_text("label:包含关键词", "1080p")
        .expect("the include rule takes text");
    app.type_text("label:排除关键词", "720p")
        .expect("the exclude rule takes text");
    app.press("保存").expect("the dialog saves");
    app.wait_for_gone("包含关键词", std::time::Duration::from_secs(2))
        .expect("the dialog closes");

    let kept = storage
        .entries()
        .get("subscriptions")
        .cloned()
        .expect("the document is kept");
    assert!(kept.contains("\"auto_download\":true"), "kept: {kept}");
    assert!(
        kept.contains("\"auto_download_mode\":\"custom\""),
        "kept: {kept}"
    );
    assert!(
        kept.contains("\"auto_download_include\":\"1080p\""),
        "kept: {kept}"
    );
    assert!(
        kept.contains("\"auto_download_exclude\":\"720p\""),
        "kept: {kept}"
    );

    // Reopening from the card uses the saved entry, not the one the card
    // was built from before the save.
    app.press("label:葬送的芙莉莲 更多操作")
        .expect("the card menu opens again");
    app.press("自动下载设置")
        .expect("the settings dialog opens again");
    app.wait_for("订阅设置")
        .expect("the general settings dialog");
    assert!(
        app.screen()
            .selected("role:tab[自定义]")
            .expect("the custom tab is there"),
        "the custom mode tab stays selected"
    );
    app.press("取消").expect("the dialog closes");
}

#[test]
fn global_prefs_preview_and_override_priority() {
    let base = bango_core::api::BASE_URL;
    let id = bango_core::BangumiId::new(4111);
    let page_size = bango_core::api::EPISODES_PAGE_SIZE;
    let multi_lang_episodes = r#"{
      "hasMore": false,
      "items": [
        {
          "title": "[樱都] 葬送的芙莉莲 - 28 [1080p][简日]",
          "magnetUrl": "magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567",
          "size": "1.20 GB",
          "bangumiId": 4111,
          "subtitleGroupId": 615,
          "subtitleGroupName": "樱都字幕组"
        },
        {
          "title": "[樱都] 葬送的芙莉莲 - 28 [1080p][繁日]",
          "magnetUrl": "magnet:?xt=urn:btih:fedcba9876543210fedcba9876543210fedcba98",
          "size": "1.20 GB",
          "bangumiId": 4111,
          "subtitleGroupId": 615,
          "subtitleGroupName": "樱都字幕组"
        }
      ]
    }"#;
    let network = Arc::new(StubNetwork::new([
        (format!("GET {base}/api/v1/bangumi"), json(&home_json())),
        (format!("GET {base}/api/v1/bangumi/4111"), json(DETAIL)),
        (
            format!(
                "GET {}",
                bango_core::api::episodes_url(
                    id,
                    1,
                    page_size,
                    Some(bango_core::SubgroupId::new(615))
                )
            ),
            json(multi_lang_episodes),
        ),
    ]));
    let storage = MemoryStorage::new([(
        "settings".to_owned(),
        r#"{"version":1,"auto_download":{"enabled":true,"language":"simplified","resolution":"any","format":"any"}}"#.to_owned(),
    )]);
    let mut app = start(storage.clone(), network);
    open_detail(&mut app);
    app.press("订阅").expect("subscribed");
    app.wait_for("已订阅").expect("button flips");
    app.press("回到主页").expect("home");
    app.press("我的订阅").expect("subscriptions open");
    app.wait_for("自动").expect("inherits global auto badge");

    app.press("label:葬送的芙莉莲 更多操作")
        .expect("card menu opens");
    app.press("自动下载设置").expect("dialog opens");
    app.wait_for("当前全局偏好：简体")
        .expect("global summary renders");
    app.wait_for("命中 1 / 共 2 集")
        .expect("global simplified preference picks simplified release only");

    // Switching to Disabled overrides global auto-download.
    app.press("role:tab[关闭]").expect("selects disabled tab");
    app.wait_for("此订阅仅检查新剧集提醒，不自动下载。")
        .expect("disabled explanation renders");
    app.press("保存").expect("saves disabled override");
    app.wait_for_gone("订阅设置", std::time::Duration::from_secs(2))
        .expect("dialog closes");

    let kept = storage
        .entries()
        .get("subscriptions")
        .cloned()
        .expect("subscriptions kept");
    assert!(
        kept.contains("\"auto_download_mode\":\"disabled\""),
        "kept: {kept}"
    );
}

#[test]
fn unsubscribing_removes_it() {
    let storage = MemoryStorage::new(Vec::<(String, String)>::new());
    let mut app = start(storage.clone(), routes());
    open_detail(&mut app);
    app.press("订阅").expect("subscribed");
    app.wait_for("已订阅").expect("the button flips");
    app.press("回到主页").expect("home is one press away");
    app.wait_for("葬送的芙莉莲").expect("the listing is back");
    app.press("我的订阅").expect("the subscriptions open");
    app.wait_for("樱都字幕组").expect("the row is there");

    app.press("label:葬送的芙莉莲 更多操作")
        .expect("the card menu opens");
    app.press("取消订阅").expect("the row can be left");
    app.wait_for("同时删除对应文件夹")
        .expect("the confirmation asks about the folder");
    app.press("确认取消")
        .expect("the cancellation is confirmed");
    app.wait_for("还没有订阅")
        .expect("the page says it is empty");
    assert!(
        storage
            .entries()
            .get("subscriptions")
            .is_some_and(|kept| kept.contains("\"subscriptions\":[]")),
        "the document is empty"
    );
}

#[test]
fn keeps_a_document_it_cannot_read() {
    let storage = MemoryStorage::new([("subscriptions".to_owned(), "{broken".to_owned())]);
    let mut app = start(storage.clone(), routes());
    app.wait_for("葬送的芙莉莲").expect("the listing renders");
    app.press("我的订阅").expect("the tab opens");
    app.wait_for("还没有订阅").expect("the page is empty");

    let entries = storage.entries();
    assert_eq!(
        entries.get("subscriptions.broken").map(String::as_str),
        Some("{broken"),
        "the unreadable document is kept aside, not overwritten: {entries:?}"
    );
}

#[test]
fn checks_new_episodes_from_subscriptions_header() {
    let base = bango_core::api::BASE_URL;
    let id = bango_core::BangumiId::new(4111);
    let page_size = bango_core::api::EPISODES_PAGE_SIZE;
    let new_episode = r#"{
      "hasMore": false,
      "items": [
        {
          "title": "[樱都] 葬送的芙莉莲 - 29 [1080p][简体]",
          "magnetUrl": "magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567",
          "size": "1.20 GB",
          "publishedAt": "2026-04-08T12:00:00Z",
          "bangumiId": 4111,
          "subtitleGroupId": 615,
          "subtitleGroupName": "樱都字幕组"
        }
      ]
    }"#;
    let network = Arc::new(StubNetwork::new([
        (format!("GET {base}/api/v1/bangumi"), json(&home_json())),
        (
            format!(
                "GET {}",
                bango_core::api::episodes_url(
                    id,
                    1,
                    page_size,
                    Some(bango_core::SubgroupId::new(615))
                )
            ),
            json(new_episode),
        ),
    ]));
    let storage = MemoryStorage::new([(
        "subscriptions".to_owned(),
        r#"{
          "version": 3,
          "subscriptions": [
            {
              "bangumi_id": 4111,
              "bangumi_title": "葬送的芙莉莲",
              "group_id": 615,
              "group_name": "樱都字幕组",
              "auto_download_mode": "disabled",
              "auto_since": "2026-04-01T12:00:00Z"
            }
          ]
        }"#
        .to_owned(),
    )]);
    let mut app = start(storage.clone(), network);
    app.wait_for("我的订阅").expect("home renders");
    app.press("我的订阅").expect("subscriptions open");
    app.wait_for("葬送的芙莉莲")
        .expect("seeded subscription renders");

    app.press("label:检查新剧集")
        .expect("header refresh button is pressable");
    app.wait_for("1 新").expect("new episode badge appears");
    app.wait_for("发现 1 集新剧集")
        .expect("completion toast announces new episodes");

    // Migrated v3 -> v4 document persists handled_episodes instead of auto_since.
    let migrated = storage
        .entries()
        .get("subscriptions")
        .cloned()
        .expect("subscriptions saved");
    assert!(migrated.contains("\"version\":4"), "migrated: {migrated}");
    assert!(migrated.contains("第 29 话"), "migrated: {migrated}");
    assert!(!migrated.contains("auto_since"), "migrated: {migrated}");

    app.press("label:检查新剧集")
        .expect("header refresh button can be pressed again");
    app.wait_for("已是最新，暂无新剧集")
        .expect("second check reports up to date");
}

#[test]
fn renders_downloaded_episodes_header_and_ascending_metadata() {
    let base = std::env::temp_dir().join(format!(
        "bango-downloaded-ui-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("a clock")
            .as_nanos()
    ));
    let folder = base.join("葬送的芙莉莲 - 樱都字幕组");
    std::fs::create_dir_all(&folder).expect("creates download folder");
    std::fs::write(
        folder.join("[樱都] 葬送的芙莉莲 - 10 [1080p][简日].mkv"),
        b"ep10",
    )
    .unwrap();
    std::fs::write(
        folder.join("[樱都] 葬送的芙莉莲 - 01 [1080p][简日].mkv"),
        b"ep1",
    )
    .unwrap();
    std::fs::write(
        folder.join("[樱都] 葬送的芙莉莲 - 02 [1080p][简日].mkv"),
        b"ep2",
    )
    .unwrap();

    let storage = MemoryStorage::new([
        (
            "settings".to_owned(),
            format!(r#"{{"version":1,"download_dir":"{}"}}"#, base.display()),
        ),
        (
            "subscriptions".to_owned(),
            r#"{
              "version": 3,
              "subscriptions": [
                {
                  "bangumi_id": 4111,
                  "bangumi_title": "葬送的芙莉莲",
                  "group_id": 615,
                  "group_name": "樱都字幕组",
                  "auto_download_mode": "inherit"
                }
              ]
            }"#
            .to_owned(),
        ),
    ]);

    let mut app = start(storage, routes());
    app.wait_for("我的订阅").expect("home renders");
    app.press("我的订阅").expect("subscriptions open");
    app.press("role:button[葬送的芙莉莲 已下载剧集]")
        .expect("opens downloaded episodes");

    app.wait_for("查看详情").expect("detail link renders");
    app.wait_for("樱都字幕组").expect("subtitle group renders");
    app.wait_for("第 01 话").expect("ep 01 renders");
    app.wait_for("第 02 话").expect("ep 02 renders");
    app.wait_for("第 10 话").expect("ep 10 renders");
    app.wait_for("1080p · 简日 · MKV")
        .expect("clean release tags render as subtitle");
    assert!(
        app.screen().accessibility_state("打开文件夹").is_err(),
        "open-folder action is removed from subscription downloads"
    );
    assert!(
        app.screen()
            .accessibility_state("播放最新 · 第 10 话")
            .is_err(),
        "play-latest CTA is removed from subscription downloads"
    );
    assert!(
        app.screen().accessibility_state("已下载剧集").is_err(),
        "redundant downloaded heading is removed"
    );
    assert!(
        app.screen()
            .accessibility_state("自动下载：简体 · 1080p")
            .is_err(),
        "auto-download info is omitted from downloaded episodes page"
    );

    let _ = std::fs::remove_dir_all(&base);
}
