//! End-to-end UI flows: home listing, detail page, magnet copy, and search.

use std::sync::Arc;

use nsh_core::geometry::{Size, px};
use nsh_engine::{EngineConfig, Root};
use nsh_testing::{Headless, StubNetwork, StubResponse};

const DESKTOP: Size<nsh_core::geometry::Points> = Size::new(px(1120.0), px(760.0));

const HOME: &str = r#"{
  "items": [
    {
      "id": 4111,
      "title": "葬送的芙莉莲",
      "type": "TV",
      "dayOfWeek": "星期五",
      "coverUrl": "/images/Bangumi/frieren.jpg",
      "updatedAt": "2026-11-21T18:08:27.109",
      "seasons": [{ "year": 2026, "season": "秋" }]
    },
    { "id": 3999, "title": "蓦然回首 剧场版", "type": "剧场版", "seasons": [] }
  ]
}"#;

const DETAIL: &str = r#"{
  "id": 4111,
  "title": "葬送的芙莉莲",
  "type": "TV",
  "description": "打倒魔王之后,精灵魔法使芙莉莲踏上了理解人类的旅途。",
  "subtitleGroups": [
    { "id": 615, "name": "樱都字幕组", "episodeCount": 21 }
  ],
  "seasons": [{ "year": 2026, "season": "秋" }]
}"#;

const EPISODES: &str = r#"{
  "items": [
    {
      "title": "葬送的芙莉莲 - 28 [1080p]",
      "magnetUrl": "magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567",
      "size": "1.2GB",
      "publishedAt": "2026-11-21T18:08:27.109"
    }
  ]
}"#;

const SEARCH: &str = r#"{
  "items": [
    {
      "title": "[北宇治字幕组] 药屋少女的呢喃 - 58 [WebRip][1080p]",
      "magnetUrl": "magnet:?xt=urn:btih:feedfacefeedfacefeedfacefeedfacefeedface",
      "size": "1.4GB",
      "publishedAt": "2026-12-01T12:00:00"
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

fn start(network: StubNetwork) -> Headless {
    let mut config = EngineConfig::new(Root::of::<bango_app::App>());
    config.viewport = DESKTOP;
    config.network = Some(Arc::new(network));
    Headless::start(config).expect("the app starts headless")
}

#[test]
fn home_detail_and_magnet_copy_flow() {
    let base = bango_core::api::BASE_URL;
    let mut app = start(StubNetwork::new([
        (format!("GET {base}/api/v1/bangumi"), json(HOME)),
        (format!("GET {base}/api/v1/bangumi/4111"), json(DETAIL)),
        (
            format!(
                "GET {base}/api/v1/bangumi/4111/episodes?page=1&pageSize=100&subtitleGroupId=615"
            ),
            json(EPISODES),
        ),
    ]));
    app.wait_for("葬送的芙莉莲").expect("home renders");
    app.press("role:button[葬送的芙莉莲]")
        .expect("card opens detail");
    app.wait_for("樱都字幕组(21)")
        .expect("subtitle group renders");
    app.wait_for("葬送的芙莉莲 - 28 [1080p]")
        .expect("episode renders");
    app.press("label:复制磁力链接").expect("copy magnet");
    app.wait_for("已复制磁力链接").expect("copy toast shows");
    app.press("label:返回").expect("returns to home");
    app.wait_for("蓦然回首 剧场版").expect("home is back");
}

#[test]
fn search_and_empty_error_flows() {
    let base = bango_core::api::BASE_URL;
    let mut app = start(StubNetwork::new([
        (format!("GET {base}/api/v1/bangumi"), json(HOME)),
        (
            format!("GET {base}/api/v1/search?q=%E8%8D%AF%E5%B1%8B&page=1&pageSize=100"),
            json(SEARCH),
        ),
    ]));
    app.wait_for("葬送的芙莉莲").expect("home renders");
    app.type_text("label:搜索番剧或字幕组", "药屋")
        .expect("types query");
    app.press_key("Enter").expect("submits search");
    app.wait_for("[北宇治字幕组] 药屋少女的呢喃 - 58 [WebRip][1080p]")
        .expect("search result renders");
    app.press("label:返回").expect("leaves search");
    app.wait_for("葬送的芙莉莲").expect("back on home");

    let mut offline = start(StubNetwork::new(Vec::<(String, StubResponse)>::new()));
    offline.wait_for("载入失败").expect("shows error state");
}

#[test]
fn search_merges_multiple_pages_and_paginates_locally() {
    // Page 1 returns a full 100-item page mentioning bangumi 4050, which
    // triggers background loading of page 2 (mentioning older bangumi 2972
    // plus one duplicate magnet hash that must be deduplicated).
    let page1_items: Vec<String> = (1..=100)
        .map(|i| {
            format!(
                r#"{{"title":"[字幕组] 鬼灭之刃 无限城篇 - {i:03}","magnetUrl":"magnet:?xt=urn:btih:{i:040x}","size":"1.2GB","publishedAt":"2026-08-05T12:00:00","bangumiId":4050,"bangumiTitle":"剧场版 鬼灭之刃 无限城篇"}}"#
            )
        })
        .collect();
    let page1 = format!(r#"{{"items":[{}]}}"#, page1_items.join(","));
    let page2 = r#"{
      "items": [
        {
          "title": "[字幕组] 鬼灭之刃 无限城篇 - 100 (重复项)",
          "magnetUrl": "magnet:?xt=urn:btih:0000000000000000000000000000000000000064",
          "size": "1.2GB",
          "publishedAt": "2026-08-05T12:00:00",
          "bangumiId": 4050,
          "bangumiTitle": "剧场版 鬼灭之刃 无限城篇"
        },
        {
          "title": "[字幕组] 鬼灭之刃 刀匠村篇 - 01",
          "magnetUrl": "magnet:?xt=urn:btih:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
          "size": "800MB",
          "publishedAt": "2023-06-01T12:00:00",
          "bangumiId": 2972,
          "bangumiTitle": "鬼灭之刃 刀匠村篇"
        }
      ]
    }"#;
    let empty_page = r#"{"items":[]}"#;
    let detail_4050 = r#"{"id":4050,"title":"剧场版 鬼灭之刃 无限城篇","type":"剧场版","subtitleGroups":[],"seasons":[]}"#;
    let detail_2972 =
        r#"{"id":2972,"title":"鬼灭之刃 刀匠村篇","type":"TV","subtitleGroups":[],"seasons":[]}"#;

    let base = bango_core::api::BASE_URL;
    let mut app = start(StubNetwork::new([
        (format!("GET {base}/api/v1/bangumi"), json(HOME)),
        (
            format!("GET {base}/api/v1/search?q=%E9%AC%BC%E7%81%AD&page=1&pageSize=100"),
            json(&page1),
        ),
        (
            format!("GET {base}/api/v1/search?q=%E9%AC%BC%E7%81%AD&page=2&pageSize=100"),
            json(page2),
        ),
        (
            format!("GET {base}/api/v1/search?q=%E9%AC%BC%E7%81%AD&page=3&pageSize=100"),
            json(empty_page),
        ),
        (
            format!("GET {base}/api/v1/search?q=%E9%AC%BC%E7%81%AD&page=4&pageSize=100"),
            json(empty_page),
        ),
        (
            format!("GET {base}/api/v1/search?q=%E9%AC%BC%E7%81%AD&page=5&pageSize=100"),
            json(empty_page),
        ),
        (
            format!("GET {base}/api/v1/search?q=%E9%AC%BC%E7%81%AD&page=6&pageSize=100"),
            json(empty_page),
        ),
        (format!("GET {base}/api/v1/bangumi/4050"), json(detail_4050)),
        (format!("GET {base}/api/v1/bangumi/2972"), json(detail_2972)),
    ]));

    app.wait_for("葬送的芙莉莲").expect("home renders");
    app.type_text("label:搜索番剧或字幕组", "鬼灭")
        .expect("types query");
    app.press_key("Enter").expect("submits search");

    // Both the page-1 bangumi and page-2 older bangumi surface together.
    app.wait_for("相关番剧（2）")
        .expect("both bangumi discovered");
    app.wait_for("剧场版 鬼灭之刃 无限城篇")
        .expect("page-1 bangumi card renders");
    app.wait_for("鬼灭之刃 刀匠村篇")
        .expect("page-2 bangumi card renders");
    // 100 + 2 - 1 duplicate = 101 unique releases across 3 local pages (50/50/1).
    app.wait_for("共 101 条").expect("deduplicated total shows");
    app.wait_for("第 1 / 3 页 · 共 101 条")
        .expect("local pager renders");

    // Advance twice locally to reach the page-2 item on local page 3.
    app.press("role:button[下一页]").expect("local page 2");
    app.wait_for("第 2 / 3 页 · 共 101 条")
        .expect("local page 2 renders");
    app.press("role:button[下一页]").expect("local page 3");
    app.wait_for("[字幕组] 鬼灭之刃 刀匠村篇 - 01")
        .expect("page-2 release renders on local page 3");
}

#[test]
fn search_to_detail_preserves_stack_and_home_movie_empty_state() {
    let base = bango_core::api::BASE_URL;
    let search_with_bangumi = r#"{
      "items": [
        {
          "title": "[樱都字幕组] 葬送的芙莉莲 - 28 [1080p]",
          "magnetUrl": "magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567",
          "size": "1.2GB",
          "publishedAt": "2026-11-21T18:08:27",
          "bangumiId": 4111,
          "bangumiTitle": "葬送的芙莉莲"
        }
      ]
    }"#;
    let tv_only_home = r#"{
      "items": [
        { "id": 4111, "title": "葬送的芙莉莲", "type": "TV", "dayOfWeek": "星期五" }
      ]
    }"#;
    let mut app = start(StubNetwork::new([
        (format!("GET {base}/api/v1/bangumi"), json(tv_only_home)),
        (
            format!("GET {base}/api/v1/search?q=%E8%8A%99%E8%8E%89%E8%8E%B2&page=1&pageSize=100"),
            json(search_with_bangumi),
        ),
        (format!("GET {base}/api/v1/bangumi/4111"), json(DETAIL)),
        (
            format!(
                "GET {base}/api/v1/bangumi/4111/episodes?page=1&pageSize=100&subtitleGroupId=615"
            ),
            json(EPISODES),
        ),
    ]));

    app.wait_for("葬送的芙莉莲").expect("home renders");
    app.press("剧场版").expect("movie filter tab");
    app.wait_for("当前没有剧场版")
        .expect("movie tab empty state renders");
    app.press("全部").expect("back to all tab");

    app.type_text("label:搜索番剧或字幕组", "芙莉莲")
        .expect("types query");
    app.press_key("Enter").expect("submits search");
    app.wait_for("相关番剧（1）")
        .expect("search discovers bangumi");
    app.press("role:button[葬送的芙莉莲]")
        .expect("opens detail from search");
    app.wait_for("樱都字幕组(21)").expect("detail renders");
    app.press("label:返回").expect("pops detail back to search");
    app.wait_for("相关番剧（1）")
        .expect("search results remain on stack under detail");
    app.press("label:返回").expect("pops search back to home");
    app.wait_for("我的订阅").expect("home top bar is back");
}

#[test]
fn search_reports_partial_page_failure() {
    let page1_items: Vec<String> = (1..=100)
        .map(|i| {
            format!(
                r#"{{"title":"[字幕组] 测试番剧 - {i:03}","magnetUrl":"magnet:?xt=urn:btih:{i:040x}","size":"1.0GB","publishedAt":"2026-08-05T12:00:00"}}"#
            )
        })
        .collect();
    let page1 = format!(r#"{{"items":[{}]}}"#, page1_items.join(","));
    let mut err_response = StubResponse::default();
    err_response.status = 500;
    err_response.body = b"error".to_vec();

    let base = bango_core::api::BASE_URL;
    let mut app = start(StubNetwork::new([
        (format!("GET {base}/api/v1/bangumi"), json(HOME)),
        (
            format!("GET {base}/api/v1/search?q=%E6%B5%8B%E8%AF%95&page=1&pageSize=100"),
            json(&page1),
        ),
        (
            format!("GET {base}/api/v1/search?q=%E6%B5%8B%E8%AF%95&page=2&pageSize=100"),
            err_response,
        ),
    ]));

    app.wait_for("葬送的芙莉莲").expect("home renders");
    app.type_text("label:搜索番剧或字幕组", "测试")
        .expect("types query");
    app.press_key("Enter").expect("submits search");
    app.wait_for("共 100 条（部分结果加载失败）")
        .expect("partial failure notice is shown");
    app.wait_for("重试").expect("retry button is shown");
}
