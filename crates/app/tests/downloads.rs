//! The download engine, end to end.
//!
//! Ignored by default: it starts a real librqbit session and asks the
//! trackers for metadata. Run it explicitly with
//! `cargo test -p app --test downloads -- --ignored`.

use std::sync::Arc;

use nsh_core::geometry::{Size, px};
use nsh_engine::{EngineConfig, Root};

/// The desktop window the app is designed for.
const DESKTOP: Size<nsh_core::geometry::Points> = Size::new(px(1120.0), px(760.0));
use nsh_testing::{Headless, StubNetwork, StubResponse};

fn home_json() -> String {
    let today = bango_core::Weekday::today().label();
    format!(
        r#"{{
  "items": [{{
    "id": 4111,
    "title": "葬送的芙莉莲",
    "type": "TV",
    "dayOfWeek": "{today}",
    "coverUrl": "/images/Bangumi/202610/frieren.jpg",
    "seasons": [{{ "year": 2026, "season": "秋" }}]
  }}]
}}"#
    )
}

const DETAIL: &str = r#"{
  "id": 4111,
  "title": "葬送的芙莉莲",
  "type": "TV",
  "subtitleGroups": [{ "id": 615, "name": "樱都字幕组", "episodeCount": 1 }]
}"#;

const EPISODES: &str = r#"{
  "hasMore": false,
  "items": [{
    "title": "葬送的芙莉莲 - 28 [1080p]",
    "magnetUrl": "magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567",
    "size": "1.20 GB",
    "bangumiId": 4111,
    "subtitleGroupId": 615,
    "subtitleGroupName": "樱都字幕组"
  }]
}"#;

fn json(body: &str) -> StubResponse {
    let mut response = StubResponse::default();
    response.status = 200;
    response.headers = vec![("content-type".to_owned(), "application/json".to_owned())];
    response.body = body.as_bytes().to_vec();
    response
}

#[test]
#[ignore = "starts a real librqbit session and asks the trackers for metadata"]
fn a_download_appears_in_the_center_and_cancels() {
    let base = bango_core::api::BASE_URL;
    let id = bango_core::BangumiId::new(4111);
    let group_id = bango_core::SubgroupId::new(615);
    let network = Arc::new(StubNetwork::new([
        (format!("GET {base}/api/v1/bangumi"), json(&home_json())),
        (format!("GET {base}/api/v1/bangumi/4111"), json(DETAIL)),
        (
            format!(
                "GET {}",
                bango_core::api::episodes_url(
                    id,
                    1,
                    bango_core::api::EPISODES_PAGE_SIZE,
                    Some(group_id)
                )
            ),
            json(EPISODES),
        ),
    ]));
    let mut config = EngineConfig::new(Root::of::<bango_app::App>());
    config.network = Some(network.clone());
    config.viewport = DESKTOP;
    let mut app = Headless::start(config).expect("the app starts headless");

    app.wait_for("葬送的芙莉莲").expect("the listing renders");
    app.press("role:button[葬送的芙莉莲]")
        .expect("a card is pressable");
    app.wait_for("樱都字幕组(1)").expect("the groups render");
    app.wait_for("葬送的芙莉莲 - 28 [1080p]")
        .expect("the episodes render");

    app.press("label:下载")
        .expect("the episode can be downloaded");
    app.press("label:下载中心").expect("the sheet opens");
    app.wait_for("获取信息")
        .expect("the task is listed while its metadata is fetched");

    app.press("label:取消下载")
        .expect("the task can be cancelled");
    app.wait_for_gone("获取信息", std::time::Duration::from_secs(10))
        .expect("the cancelled task leaves the list");
}
