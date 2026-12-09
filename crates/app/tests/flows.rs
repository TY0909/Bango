//! End-to-end UI flows: home calendar, detail page, AnimeGarden resources,
//! title fallback, magnet copy, and Bangumi.tv on-demand search pagination.

use std::sync::Arc;

use nsh_core::geometry::{Size, px};
use nsh_engine::{EngineConfig, Root};
use nsh_testing::{Headless, StubNetwork, StubResponse};

const DESKTOP: Size<nsh_core::geometry::Points> = Size::new(px(1120.0), px(760.0));

fn calendar_json() -> String {
    let today = bango_core::Weekday::today().number();
    format!(
        r#"[
  {{
    "weekday": {{ "id": {today}, "cn": "今日" }},
    "items": [
      {{
        "id": 400602,
        "name": "葬送のフリーレン",
        "name_cn": "葬送的芙莉莲",
        "summary": "",
        "air_date": "2023-09-29",
        "air_weekday": {today},
        "images": {{ "large": "http://lain.bgm.tv/pic/cover/l/13/c5/400602_ZI8Y9.jpg" }}
      }},
      {{
        "id": 399999,
        "name": "ルックバック",
        "name_cn": "蓦然回首 剧场版",
        "summary": "",
        "air_date": "2024-06-28",
        "air_weekday": {today},
        "images": {{ "large": "http://lain.bgm.tv/pic/cover/l/lookback.jpg" }}
      }},
      {{
        "id": 498559,
        "name": "Electro Andes",
        "name_cn": "",
        "summary": "",
        "air_date": "2024-01-01",
        "air_weekday": {today},
        "images": null
      }}
    ]
  }}
]"#
    )
}

const DETAIL_FRIEREN: &str = r#"{
  "id": 400602,
  "name": "葬送のフリーレン",
  "name_cn": "葬送的芙莉莲",
  "platform": "TV",
  "date": "2023-09-29",
  "summary": "打倒魔王之后，精灵魔法使芙莉莲踏上了理解人类的旅途。",
  "infobox": [
    { "key": "别名", "value": [{ "v": "Frieren" }] },
    { "key": "放送星期", "value": "星期五" }
  ]
}"#;

const RESOURCES_FRIEREN: &str = r#"{
  "status": "OK",
  "resources": [
    {
      "title": "葬送的芙莉莲 - 28 [1080p]",
      "magnet": "magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567",
      "size": 1288490188,
      "createdAt": "2026-11-21T18:08:27.109Z",
      "subjectId": 400602,
      "fansub": { "id": 615, "name": "樱都字幕组" }
    }
  ],
  "pagination": { "page": 1, "pageSize": 100, "complete": true }
}"#;

const SEARCH_PAGE_1: &str = r#"{
  "total": 2,
  "limit": 20,
  "offset": 0,
  "data": [
    {
      "id": 3887,
      "name": "スティール・ボール・ラン",
      "name_cn": "飙马野郎 JOJO的奇妙冒险",
      "platform": "WEB",
      "date": "2026-03-19"
    }
  ]
}"#;

const SEARCH_PAGE_2: &str = r#"{
  "total": 2,
  "limit": 20,
  "offset": 1,
  "data": [
    {
      "id": 43558,
      "name": "ジョジョの奇妙な冒険",
      "name_cn": "JOJO的奇妙冒险",
      "platform": "TV",
      "date": "2012-10-05"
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

#[test]
fn home_detail_and_magnet_copy_flow() {
    let bgm = bango_core::api::BGM_BASE_URL;
    let garden = bango_core::api::GARDEN_BASE_URL;
    let today = bango_core::Weekday::today();
    let mut app = start(Arc::new(StubNetwork::new([
        (format!("GET {bgm}/calendar"), json(&calendar_json())),
        (
            format!("GET {bgm}/v0/subjects/400602"),
            json(DETAIL_FRIEREN),
        ),
        (
            format!("GET {garden}/resources?subject=400602&page=1&pageSize=100"),
            json(RESOURCES_FRIEREN),
        ),
    ])));
    app.wait_for("葬送的芙莉莲").expect("home renders");
    assert!(
        app.screen().accessibility_state("Electro Andes").is_err(),
        "no-cover items are filtered out from home calendar"
    );
    assert!(
        app.screen().accessibility_state("全部").is_err(),
        "All tab is removed"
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
    app.wait_for("蓦然回首 剧场版").expect("home is back");
}

#[test]
fn search_bangumi_and_load_more_on_demand() {
    let bgm = bango_core::api::BGM_BASE_URL;
    let network = Arc::new(StubNetwork::new([
        (format!("GET {bgm}/calendar"), json(&calendar_json())),
        (
            format!("POST {bgm}/v0/search/subjects?limit=20&offset=0"),
            json(SEARCH_PAGE_1),
        ),
        (
            format!("POST {bgm}/v0/search/subjects?limit=20&offset=1"),
            json(SEARCH_PAGE_2),
        ),
    ]));
    let mut app = start(network.clone());
    app.wait_for("葬送的芙莉莲").expect("home renders");
    app.type_text("label:搜索番剧", "JOJO")
        .expect("types query");
    app.press_key("Enter").expect("submits search");

    app.wait_for("搜索结果（1 / 2）")
        .expect("page 1 count shows");
    app.wait_for("飙马野郎 JOJO的奇妙冒险")
        .expect("page 1 card renders");
    app.wait_for("加载更多").expect("load more button shows");

    // Verify page 2 was NOT fetched automatically.
    assert!(
        !network
            .requests()
            .iter()
            .any(|req| req.url.contains("offset=1")),
        "search must not auto-fetch subsequent pages"
    );

    app.press("加载更多").expect("clicks load more");
    app.wait_for("搜索结果（2）").expect("combined count shows");
    app.wait_for("JOJO的奇妙冒险").expect("page 2 card appends");
    app.wait_for_gone("加载更多", std::time::Duration::from_secs(2))
        .expect("load more button disappears when all results loaded");
}

#[test]
fn search_to_detail_preserves_stack_and_weekday_empty_state() {
    let bgm = bango_core::api::BGM_BASE_URL;
    let garden = bango_core::api::GARDEN_BASE_URL;
    let frieren_search = r#"{
      "total": 1,
      "limit": 20,
      "offset": 0,
      "data": [
        {
          "id": 400602,
          "name": "葬送のフリーレン",
          "name_cn": "葬送的芙莉莲",
          "platform": "TV",
          "date": "2023-09-29"
        }
      ]
    }"#;
    let today = bango_core::Weekday::today();
    let today_num = today.number();
    let empty_day = today.next();
    let frieren_only_calendar = format!(
        r#"[
      {{
        "weekday": {{ "id": {today_num}, "cn": "今日" }},
        "items": [
          {{
            "id": 400602,
            "name": "葬送のフリーレン",
            "name_cn": "葬送的芙莉莲",
            "air_date": "2023-09-29",
            "images": {{ "large": "http://lain.bgm.tv/pic/cover/l/13/c5/400602_ZI8Y9.jpg" }}
          }}
        ]
      }}
    ]"#
    );
    let mut app = start(Arc::new(StubNetwork::new([
        (format!("GET {bgm}/calendar"), json(&frieren_only_calendar)),
        (
            format!("POST {bgm}/v0/search/subjects?limit=20&offset=0"),
            json(frieren_search),
        ),
        (
            format!("GET {bgm}/v0/subjects/400602"),
            json(DETAIL_FRIEREN),
        ),
        (
            format!("GET {garden}/resources?subject=400602&page=1&pageSize=100"),
            json(RESOURCES_FRIEREN),
        ),
    ])));

    app.wait_for("葬送的芙莉莲").expect("home renders");
    app.press(empty_day.short_label())
        .expect("weekday filter tab");
    app.wait_for("这一天没有新番")
        .expect("weekday tab empty state renders");
    app.press(today.short_label()).expect("back to today tab");

    app.type_text("label:搜索番剧", "芙莉莲")
        .expect("types query");
    app.press_key("Enter").expect("submits search");
    app.wait_for("搜索结果（1）")
        .expect("search renders bangumi");
    app.press("role:button[葬送的芙莉莲]")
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
fn detail_falls_back_to_title_search_when_subject_has_no_resources() {
    let bgm = bango_core::api::BGM_BASE_URL;
    let empty_resources =
        r#"{"status":"OK","resources":[],"pagination":{"page":1,"pageSize":100,"complete":true}}"#;
    let old_jojo_detail = r#"{
      "id": 43558,
      "name": "ジョジョの奇妙な冒険",
      "name_cn": "JOJO的奇妙冒险",
      "platform": "TV",
      "date": "2012-10-05"
    }"#;
    let old_jojo_search = r#"{
      "total": 1,
      "limit": 20,
      "offset": 0,
      "data": [{ "id": 43558, "name": "ジョジョの奇妙な冒険", "name_cn": "JOJO的奇妙冒险", "platform": "TV", "date": "2012-10-05" }]
    }"#;
    let fallback_resources = r#"{
      "status": "OK",
      "resources": [
        {
          "title": "[诸神字幕组] JOJO的奇妙冒险 01-26 合集",
          "magnet": "magnet:?xt=urn:btih:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
          "size": 5368709120,
          "createdAt": "2013-05-01T12:00:00.000Z",
          "fansub": { "id": 88, "name": "诸神字幕组" }
        }
      ],
      "pagination": { "page": 1, "pageSize": 100, "complete": true }
    }"#;
    let fallback_url = bango_core::api::title_resources_url(
        &["JOJO的奇妙冒险", "ジョジョの奇妙な冒険"],
        None,
        1,
        100,
    );

    let mut app = start(Arc::new(StubNetwork::new([
        (format!("GET {bgm}/calendar"), json(&calendar_json())),
        (
            format!("POST {bgm}/v0/search/subjects?limit=20&offset=0"),
            json(old_jojo_search),
        ),
        (
            format!("GET {bgm}/v0/subjects/43558"),
            json(old_jojo_detail),
        ),
        (
            bango_core::api::subject_resources_url(bango_core::BangumiId::new(43558), None, 1, 100),
            json(empty_resources),
        ),
        (fallback_url, json(fallback_resources)),
    ])));

    app.wait_for("葬送的芙莉莲").expect("home renders");
    app.type_text("label:搜索番剧", "JOJO")
        .expect("types query");
    app.press_key("Enter").expect("submits search");
    app.wait_for("JOJO的奇妙冒险").expect("search card renders");
    app.wait_for("暂无封面")
        .expect("search still renders no-cover items with upgraded placeholder");
    app.press("role:button[JOJO的奇妙冒险]")
        .expect("opens detail");

    app.wait_for("按标题匹配资源")
        .expect("title fallback badge shows");
    app.wait_for("诸神字幕组(1)").expect("fansub group renders");
    app.wait_for("[诸神字幕组] JOJO的奇妙冒险 01-26 合集")
        .expect("fallback episode renders");
}

#[test]
fn search_reports_load_more_failure_and_retries() {
    let bgm = bango_core::api::BGM_BASE_URL;
    let mut err_response = StubResponse::default();
    err_response.status = 500;
    err_response.body = b"error".to_vec();

    let mut app = start(Arc::new(StubNetwork::new([
        (format!("GET {bgm}/calendar"), json(&calendar_json())),
        (
            format!("POST {bgm}/v0/search/subjects?limit=20&offset=0"),
            json(SEARCH_PAGE_1),
        ),
        (
            format!("POST {bgm}/v0/search/subjects?limit=20&offset=1"),
            err_response,
        ),
    ])));

    app.wait_for("葬送的芙莉莲").expect("home renders");
    app.type_text("label:搜索番剧", "JOJO")
        .expect("types query");
    app.press_key("Enter").expect("submits search");
    app.wait_for("飙马野郎 JOJO的奇妙冒险")
        .expect("page 1 renders");
    app.press("加载更多").expect("triggers page 2");
    app.wait_for("重试加载")
        .expect("load more failure offers retry while keeping page 1");
    app.wait_for("飙马野郎 JOJO的奇妙冒险")
        .expect("page 1 card stays visible");
}
