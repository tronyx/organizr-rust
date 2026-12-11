//! The items of the homepage that show the state of a service: AdGuard Home, Netdata,
//! Monitorr, Speedtest Tracker, Netronome, OctoPrint and UniFi, against stand-ins for
//! them.

#![allow(
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    reason = "helper functions of a test file may panic; the lint settings only exempt test functions"
)]

use axum::Router;
use axum::http::StatusCode;
use organizr_db::Database;
use organizr_testkit::engines::on_each_engine;
use organizr_testkit::homepage_services::{
    self, ADGUARD_LOGIN, OCTOPRINT_INNER_KEY, OCTOPRINT_KEY, UNIFI_LOGIN, UNIFI_TOKEN,
};
use organizr_testkit::http::{Answer, As, call};
use organizr_testkit::{installed_app_with, seed};
use serde_json::{Value, json};

const NOT_APPROVED: &str = "User not approved to view this homepage item";

/// An address that nothing listens at.
const NOWHERE: &str = "http://127.0.0.1:9";

type Settings = Vec<(&'static str, Value)>;

async fn get(app: &Router, path: &str) -> Answer {
    call(app, As::Admin, "GET", path, None).await
}

/// Whether the list of the homepage has an item of a kind for the caller.
async fn lists(app: &Router, who: As<'_>, kind: &str) -> bool {
    let items = call(app, who, "GET", "/homepage/items", None).await;
    items
        .data()
        .as_array()
        .expect("the items are a list")
        .iter()
        .any(|item| item["kind"] == json!(kind))
}

/// What holds for every item. `settings` starts with the switch of the item, and has
/// each setting that must hold a value after it.
async fn is_refused_as_every_item(
    database: &Database,
    path: &str,
    kind: &str,
    settings: &Settings,
) {
    let app = installed_app_with(database, settings);
    assert!(lists(&app, As::Admin, kind).await, "{kind} is listed");

    // The level of each of these items is the one of a Co-Admin, when the settings
    // name none.
    let user = seed::logged_in(database, &app, "Robin", 4).await;
    for who in [As::Guest, As::User(&user)] {
        let answer = call(&app, who, "GET", path, None).await;
        assert_eq!(answer.status, StatusCode::UNAUTHORIZED, "{path}");
        assert_eq!(answer.message(), json!(NOT_APPROVED));
        assert!(!lists(&app, who, kind).await, "{kind} is not listed");
    }

    let switch = settings[0].0;
    let off = installed_app_with(database, &settings[1..]);
    let answer = get(&off, path).await;
    assert_eq!(answer.status, StatusCode::CONFLICT, "{path}");
    assert_eq!(
        answer.message(),
        json!(format!("{switch} module is not enabled"))
    );
    assert!(!lists(&off, As::Admin, kind).await);

    for missing in 1..settings.len() {
        let mut without = settings.clone();
        let (key, _) = without.remove(missing);
        let app = installed_app_with(database, &without);
        let answer = get(&app, path).await;
        assert_eq!(answer.status, StatusCode::UNPROCESSABLE_ENTITY, "{key}");
        assert_eq!(answer.message(), json!(format!("{key} was not supplied")));
        assert!(!lists(&app, As::Admin, kind).await);
    }
}

#[tokio::test]
async fn adguard_gives_the_statistics_of_each_install_by_its_host() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let first = homepage_services::adguard().await;
        let second = homepage_services::adguard_with_login().await;
        // Both stand-ins are on this machine. The second one is named by its host name,
        // so that the two have different hosts.
        let second_url = second.url().replace("127.0.0.1", "localhost");
        let settings: Settings = vec![
            ("homepageAdGuardEnabled", json!(true)),
            (
                "adguardURL",
                json!(format!("{}/,{second_url}", first.url())),
            ),
            ("adguardDomainListToggle", json!(true)),
        ];
        let app = installed_app_with(database, &settings);

        let answer = get(&app, "/homepage/adguard/stats").await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
        let data = answer.data();
        // The install with a login refuses, and is left out.
        assert_eq!(
            data["data"]
                .as_object()
                .map(|map| map.keys().map(String::as_str).collect()),
            Some(vec!["127.0.0.1"])
        );
        assert_eq!(data["data"]["127.0.0.1"]["num_dns_queries"], json!(12000));
        assert_eq!(
            data["filters"]["127.0.0.1"]["filters"][0]["rules_count"],
            json!(100_000)
        );
        assert_eq!(
            data["options"],
            json!({
                "combine": false,
                "title": true,
                "queries": true,
                "blocked_count": true,
                "blocked_percent": true,
                "processing_time": true,
                "domain_count": true,
            })
        );
        let paths: Vec<String> = first.seen().into_iter().map(|seen| seen.path).collect();
        assert_eq!(paths, ["/control/stats", "/control/filtering/status"]);
        // Without a user name, the requests carry no login.
        assert_eq!(first.seen()[0].header("authorization"), None);

        // The test names the install that refused.
        let answer = call(&app, As::Admin, "POST", "/test/adguard", None).await;
        assert_eq!(answer.status, StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(answer.message(), json!("localhost: Unknown Failure"));
        let alone: Settings = vec![("adguardURL", json!(first.url()))];
        let app = installed_app_with(database, &alone);
        let answer = call(&app, As::Admin, "POST", "/test/adguard", None).await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);

        // With the login of the settings, the install with a login answers too, and so
        // does the test (D-102).
        let (username, password, header) = ADGUARD_LOGIN;
        let with_login = |password: &str| -> Settings {
            let mut settings = settings.clone();
            settings.push(("adGuardUsername", json!(username)));
            settings.push(("adGuardPassword", json!(password)));
            settings
        };
        let logged_in = installed_app_with(database, &with_login(password));
        let answer = get(&logged_in, "/homepage/adguard/stats").await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
        assert_eq!(
            answer.data()["data"]["localhost"]["num_dns_queries"],
            json!(12000)
        );
        assert_eq!(
            second
                .seen()
                .last()
                .and_then(|seen| seen.header("authorization")),
            Some(header)
        );
        let answer = call(&logged_in, As::Admin, "POST", "/test/adguard", None).await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
        let wrong = installed_app_with(database, &with_login("a wrong password"));
        let answer = call(&wrong, As::Admin, "POST", "/test/adguard", None).await;
        assert_eq!(answer.message(), json!("localhost: Unknown Failure"));
        assert!(!answer.body.contains("a wrong password"), "{}", answer.body);

        let user = seed::logged_in(database, &app, "Robin", 4).await;
        let answer = call(&app, As::User(&user), "POST", "/test/adguard", None).await;
        assert_eq!(answer.status, StatusCode::UNAUTHORIZED);
        let app = installed_app_with(database, &[]);
        let answer = call(&app, As::Admin, "POST", "/test/adguard", None).await;
        assert_eq!(answer.status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(answer.message(), json!("AdGuard URL is not defined"));
    })
    .await;
}

#[tokio::test]
async fn adguard_is_refused_as_every_item_and_fails_without_its_address() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let settings: Settings = vec![
            ("homepageAdGuardEnabled", json!(true)),
            ("adguardURL", json!(NOWHERE)),
        ];
        is_refused_as_every_item(database, "/homepage/adguard/stats", "adguard", &settings).await;

        let app = installed_app_with(database, &settings);
        let answer = get(&app, "/homepage/adguard/stats").await;
        assert_eq!(answer.status, StatusCode::INTERNAL_SERVER_ERROR);
        assert!(!answer.body.contains("127.0.0.1"), "{}", answer.body);
    })
    .await;
}

/// The settings of a chart of the Netdata item.
fn chart(number: usize, source: &str) -> Settings {
    let key = |name: &str| -> &'static str { format!("netdata{number}{name}").leak() };
    vec![
        (key("Enabled"), json!(true)),
        (key("Data"), json!(source)),
        (key("Title"), json!(format!("Chart {number}"))),
        (key("Chart"), json!("gauge")),
    ]
}

/// Puts a setting in the list, in place of the one that is there.
fn put(settings: &mut Settings, key: &'static str, value: Value) {
    settings.retain(|(name, _)| *name != key);
    settings.push((key, value));
}

/// The settings of the Netdata item with the charts of the sources, in the order of
/// their numbers from 1.
fn netdata_item(url: &str, sources: &[&str]) -> Settings {
    let mut settings: Settings = vec![
        ("homepageNetdataEnabled", json!(true)),
        ("netdataURL", json!(url)),
    ];
    for (index, source) in sources.iter().enumerate() {
        settings.extend(chart(index + 1, source));
    }
    settings
}

/// Whether a number of an answer is the expected one, up to rounding.
fn is_close(value: &Value, expected: f64) -> bool {
    value
        .as_f64()
        .is_some_and(|value| (value - expected).abs() < 0.001)
}

/// The charts of the Netdata item for settings.
async fn netdata_charts(database: &Database, settings: &Settings) -> Vec<Value> {
    let app = installed_app_with(database, settings);
    let answer = get(&app, "/homepage/netdata/data").await;
    assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
    answer.data()["data"]
        .as_array()
        .expect("the charts are a list")
        .clone()
}

const NO_V3: &str = "Netdata answered without the v3 API: update Netdata to use this item.";

#[tokio::test]
async fn netdata_answers_each_preset_from_v3() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let service = homepage_services::netdata().await;
        let settings = netdata_item(
            &service.url(),
            &[
                "cpu",
                "ram-used",
                "disk-read",
                "net-in",
                "net-out",
                "disk-used",
                "disk-avail",
            ],
        );
        let app = installed_app_with(database, &settings);
        let answer = get(&app, "/homepage/netdata/data").await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
        let data = answer.data();
        // The page does not use the address of Netdata, so viewers do not get it (D-196).
        assert_eq!(data["url"], json!(""));
        assert!(!answer.body.contains(&service.url()), "{}", answer.body);
        let charts = data["data"].as_array().expect("the charts are a list");
        assert_eq!(charts.len(), 7);
        assert_eq!(charts[0]["title"], json!("Chart 1"));
        assert_eq!(charts[0]["display"], json!("gauge"));
        assert!(is_close(&charts[0]["value"], 12.5), "{}", charts[0]);
        assert_eq!(charts[0]["units"], json!("%"));
        assert!(is_close(&charts[0]["percent"], 12.5), "{}", charts[0]);
        assert_eq!(charts[0]["color"], json!("#2ecc71"));
        assert_eq!(charts[0].get("error"), None);
        // 1500 KiB/s of 6000 KiB/s.
        assert!(is_close(&charts[2]["value"], 1.4648), "{}", charts[2]);
        assert_eq!(charts[2]["units"], json!("MiB/s"));
        assert!(is_close(&charts[2]["max"], 5.859), "{}", charts[2]);
        assert!(is_close(&charts[2]["percent"], 25.0), "{}", charts[2]);
        // `system.net` answers only zeros here, as in a Netdata in Docker, so the totals
        // of the IP traffic answer.
        assert!(is_close(&charts[3]["value"], 108.5), "{}", charts[3]);
        assert_eq!(charts[3]["units"], json!("kilobits/s"));
        assert!(is_close(&charts[3]["percent"], 12.0556), "{}", charts[3]);
        assert!(is_close(&charts[4]["value"], 100.0), "{}", charts[4]);
        assert!(is_close(&charts[5]["percent"], 38.5), "{}", charts[5]);
        // Free space is the good value when it is high.
        assert!(is_close(&charts[6]["value"], 61.5), "{}", charts[6]);
        assert_eq!(charts[6]["color"], json!("#2ecc71"));
        assert_eq!(charts[0]["size"], json!(""));
        assert_eq!(charts[0]["lg"], json!(true));
        let asked: Vec<String> = service
            .seen()
            .into_iter()
            .map(|request| request.path)
            .filter(|path| path.contains("dimensions=received"))
            .collect();
        assert_eq!(asked.len(), 2, "{asked:?}");
        assert!(asked[0].contains("contexts=system.net&"), "{asked:?}");
        assert!(asked[1].contains("contexts=system.ip&"), "{asked:?}");
        // No chart picks a context, so the contexts are not asked for.
        assert!(
            service
                .seen()
                .iter()
                .all(|request| !request.path.starts_with("/api/v3/contexts")),
            "{:?}",
            service.seen()
        );
    })
    .await;
}

#[tokio::test]
async fn netdata_charts_carry_their_numbers() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let service = homepage_services::netdata().await;
        let mut settings = netdata_item(&service.url(), &[]);
        settings.extend(chart(2, "cpu"));
        settings.extend(chart(5, "ram-used"));
        let charts = netdata_charts(database, &settings).await;
        assert_eq!(charts.len(), 2);
        assert_eq!(charts[0]["number"], json!(2));
        assert_eq!(charts[1]["number"], json!(5));
    })
    .await;
}

#[tokio::test]
async fn netdata_answers_ram_and_swap() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let service = homepage_services::netdata().await;
        let settings = netdata_item(&service.url(), &["ram-used", "swap-used"]);
        let charts = netdata_charts(database, &settings).await;
        assert!(is_close(&charts[0]["value"], 42.5), "{}", charts[0]);
        assert_eq!(charts[0]["units"], json!("%"));
        assert!(is_close(&charts[1]["value"], 1.5), "{}", charts[1]);
    })
    .await;
}

#[tokio::test]
async fn netdata_shows_why_a_chart_has_no_number() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let service = homepage_services::netdata().await;
        let mut settings = netdata_item(
            &service.url(),
            &["cpu-temp-c", "context", "disk-used", "context", "cpu", ""],
        );
        put(&mut settings, "netdata3Instance", json!("/nope"));
        put(&mut settings, "netdata4Context", json!("system.nope"));
        let charts = netdata_charts(database, &settings).await;
        let error = |index: usize| charts[index]["error"].clone();
        // A source of PHP that has no code here does not hide the others.
        assert_eq!(error(0), json!("Unknown data source"));
        assert_eq!(charts[0]["value"], Value::Null);
        assert_eq!(charts[0]["percent"], Value::Null);
        assert_eq!(error(1), json!("Choose a context in the settings"));
        assert_eq!(error(2), json!("Netdata has no /nope for disk.space"));
        assert_eq!(error(3), json!("Netdata has no data for system.nope"));
        assert_eq!(charts[3]["value"], Value::Null);
        assert_eq!(charts[4].get("error"), None);
        assert!(is_close(&charts[4]["value"], 12.5), "{}", charts[4]);
        // An empty source is a slot that was never set up.
        assert_eq!(error(5), json!("Choose a data source in the settings"));
    })
    .await;
}

#[tokio::test]
async fn netdata_without_v3_is_asked_again_at_the_next_refresh() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let service = homepage_services::netdata_v1_only().await;
        let settings = netdata_item(&service.url(), &["cpu"]);
        let app = installed_app_with(database, &settings);
        for _ in 0..2 {
            let answer = get(&app, "/homepage/netdata/data").await;
            assert_eq!(answer.data()["error"], json!(NO_V3), "{}", answer.body);
        }
        // Only a yes is kept: an install that updates Netdata shows its charts at the
        // next refresh, and the no of an old install never stands for another server
        // that later answers at the same address.
        let checks = service
            .seen()
            .iter()
            .filter(|request| request.path == "/api/v3/info")
            .count();
        assert_eq!(checks, 2, "{:?}", service.seen());
    })
    .await;
}

#[tokio::test]
async fn netdata_without_v3_answers_one_error() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let service = homepage_services::netdata_v1_only().await;
        let settings = netdata_item(&service.url(), &["cpu", "ram-used"]);
        let app = installed_app_with(database, &settings);
        let answer = get(&app, "/homepage/netdata/data").await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
        let data = answer.data();
        assert_eq!(data["data"], json!([]));
        assert_eq!(data["error"], json!(NO_V3));
        assert_eq!(data["url"], json!(""));
    })
    .await;
}

#[tokio::test]
async fn netdata_lists_its_contexts_for_admins_only() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let service = homepage_services::netdata().await;
        // The list works while the item is off, as the Plex Libraries list does.
        let settings: Settings = vec![("netdataURL", json!(service.url()))];
        let app = installed_app_with(database, &settings);
        let answer = get(&app, "/homepage/netdata/contexts").await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
        let choices = answer.data();
        let choices = choices.as_array().expect("the choices are a list");
        assert!(
            choices.contains(&json!({
                "label": "system.load — System Load Average (load)",
                "value": "system.load",
            })),
            "{choices:?}"
        );
        let values: Vec<&str> = choices
            .iter()
            .map(|choice| choice["value"].as_str().expect("a value"))
            .collect();
        let mut sorted = values.clone();
        sorted.sort_unstable();
        assert_eq!(values, sorted);

        let user = seed::logged_in(database, &app, "Robin", 4).await;
        for who in [As::Guest, As::User(&user)] {
            let refused = call(&app, who, "GET", "/homepage/netdata/contexts", None).await;
            assert_eq!(refused.status, StatusCode::UNAUTHORIZED);
        }

        let old = homepage_services::netdata_v1_only().await;
        for url in [old.url(), NOWHERE.to_owned(), String::new()] {
            let settings: Settings = vec![("netdataURL", json!(url))];
            let app = installed_app_with(database, &settings);
            let answer = get(&app, "/homepage/netdata/contexts").await;
            assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
            assert_eq!(answer.data(), json!([]));
        }
    })
    .await;
}

#[tokio::test]
async fn netdata_sends_the_token_only_to_its_own_address() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let service = homepage_services::netdata_with_token("s3cret").await;
        let other = homepage_services::netdata().await;
        let mut settings = netdata_item(&service.url(), &["cpu", "custom", "custom"]);
        put(&mut settings, "netdataToken", json!("s3cret"));
        let chart_url = "api/v1/data?chart=system.ram&format=array";
        put(
            &mut settings,
            "netdataCustom",
            json!(format!(
                r#"{{"2": {{"url": "{chart_url}", "value": "result,0"}}, "3": {{"url": "{chart_url}", "value": "result,0", "netdata": "{}"}}}}"#,
                other.url()
            )),
        );
        let charts = netdata_charts(database, &settings).await;
        assert!(is_close(&charts[0]["value"], 12.5), "{}", charts[0]);
        // An entry without a host of its own is asked at the install, with its token.
        assert!(is_close(&charts[1]["value"], 42.5), "{}", charts[1]);
        // An entry with a host of its own is asked there, without the token.
        assert!(is_close(&charts[2]["value"], 42.5), "{}", charts[2]);
        let seen = other.seen();
        assert_ne!(seen.len(), 0);
        assert!(
            seen.iter()
                .all(|request| request.header("authorization").is_none()),
            "{seen:?}"
        );
        assert!(
            service
                .seen()
                .iter()
                .all(|request| request.header("authorization") == Some("Bearer s3cret"))
        );

        // A token that the install does not accept. The install is another one, as the
        // answer of the check for v3 is kept for a while.
        let strict = homepage_services::netdata_with_token("s3cret").await;
        put(&mut settings, "netdataURL", json!(strict.url()));
        put(&mut settings, "netdataToken", json!("wrong"));
        let charts = netdata_charts(database, &settings).await;
        assert_eq!(charts.len(), 3);
        for chart in &charts {
            assert_eq!(chart["error"], json!("Netdata refused the token"));
            assert_eq!(chart["value"], Value::Null);
        }
        assert!(!Value::Array(charts).to_string().contains("wrong"));

        // No token at all: Netdata asks for one.
        let asking = homepage_services::netdata_with_token("s3cret").await;
        put(&mut settings, "netdataURL", json!(asking.url()));
        put(&mut settings, "netdataToken", json!(""));
        let charts = netdata_charts(database, &settings).await;
        assert_eq!(charts.len(), 3);
        for chart in &charts {
            assert_eq!(chart["error"], json!("Netdata asks for a token"));
        }
    })
    .await;
}

#[tokio::test]
async fn netdata_colors_and_displays_follow_the_settings() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let service = homepage_services::netdata().await;
        let mut settings = netdata_item(
            &service.url(),
            &["cpu", "cpu", "cpu", "cpu", "disk-read", "cpu"],
        );
        // What PHP saved: no chart and no color.
        put(&mut settings, "netdata1Chart", json!(""));
        put(&mut settings, "netdata1Colour", json!(""));
        put(&mut settings, "netdata2Colour", json!("46e302"));
        put(&mut settings, "netdata2Chart", json!("gauge"));
        put(&mut settings, "netdata3Chart", json!("number"));
        put(&mut settings, "netdata4Chart", json!("easypiechart"));
        put(&mut settings, "netdata4Warning", json!("10"));
        put(&mut settings, "netdata5Max", json!("2000"));
        put(&mut settings, "netdata6Colour", json!("46e302"));
        put(&mut settings, "netdata6ColorMode", json!("value"));
        let charts = netdata_charts(database, &settings).await;
        assert_eq!(charts[0]["display"], json!("ring"));
        assert_eq!(charts[0]["color"], json!("#2ecc71"));
        // A color and no mode is a fixed color.
        assert_eq!(charts[1]["display"], json!("gauge"));
        assert_eq!(charts[1]["color"], json!("#46e302"));
        assert_eq!(charts[2]["display"], json!("number"));
        assert_eq!(charts[3]["display"], json!("ring"));
        // 12.5 passes a warning limit of 10.
        assert_eq!(charts[3]["color"], json!("#f39c12"));
        // The maximum is in the unit that Netdata uses: 2000 KiB/s.
        assert!(is_close(&charts[4]["max"], 1.953), "{}", charts[4]);
        assert!(is_close(&charts[4]["percent"], 75.0), "{}", charts[4]);
        assert_eq!(charts[4]["units"], json!("MiB/s"));
        // The mode value ignores the color.
        assert_eq!(charts[5]["color"], json!("#2ecc71"));
    })
    .await;
}

#[tokio::test]
async fn netdata_picks_a_context_with_an_instance() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let service = homepage_services::netdata().await;
        let mut settings = netdata_item(&service.url(), &["context"]);
        put(&mut settings, "netdata1Context", json!("net.net"));
        put(&mut settings, "netdata1Instance", json!("eth0"));
        let charts = netdata_charts(database, &settings).await;
        assert!(is_close(&charts[0]["value"], 50.0), "{}", charts[0]);
        assert_eq!(charts[0]["units"], json!("kilobits/s"));
        assert_eq!(charts[0].get("error"), None);
    })
    .await;
}

#[tokio::test]
async fn netdata_with_a_window_of_zeros_has_percent_zero() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let service = homepage_services::netdata().await;
        let mut settings = netdata_item(&service.url(), &["context"]);
        put(&mut settings, "netdata1Context", json!("system.zero"));
        let charts = netdata_charts(database, &settings).await;
        assert!(is_close(&charts[0]["value"], 0.0), "{}", charts[0]);
        assert!(is_close(&charts[0]["percent"], 0.0), "{}", charts[0]);
        assert_eq!(charts[0].get("error"), None);
    })
    .await;
}

#[tokio::test]
async fn netdata_asks_only_for_the_units_of_the_picked_contexts() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let service = homepage_services::netdata().await;
        let mut settings = netdata_item(&service.url(), &["context", "context", "cpu"]);
        put(&mut settings, "netdata1Context", json!("system.zero"));
        put(&mut settings, "netdata2Context", json!("system.load"));
        let charts = netdata_charts(database, &settings).await;
        assert_eq!(charts[1].get("error"), None, "{}", charts[1]);
        let seen: Vec<String> = service
            .seen()
            .into_iter()
            .map(|request| request.path)
            .collect();
        let units: Vec<&String> = seen
            .iter()
            .filter(|path| path.starts_with("/api/v3/contexts"))
            .collect();
        assert_eq!(
            units,
            ["/api/v3/contexts?scope_contexts=system.zero%7Csystem.load"],
            "{seen:?}"
        );
        let data = |context: &str| {
            seen.iter()
                .find(|path| path.contains(&format!("contexts={context}&")))
                .cloned()
                .unwrap_or_default()
        };
        // A rate is added up, a load is averaged.
        assert!(data("system.zero").contains("aggregation=sum"), "{seen:?}");
        assert!(
            data("system.load").contains("aggregation=average"),
            "{seen:?}"
        );
    })
    .await;
}

#[tokio::test]
async fn netdata_without_the_units_says_so_for_a_picked_chart() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let service = homepage_services::netdata_without_contexts().await;
        let mut settings = netdata_item(&service.url(), &["context", "cpu"]);
        put(&mut settings, "netdata1Context", json!("system.load"));
        let charts = netdata_charts(database, &settings).await;
        assert_eq!(charts[0]["error"], json!("Netdata did not answer"));
        assert_eq!(charts[0]["value"], Value::Null);
        assert!(is_close(&charts[1]["value"], 12.5), "{}", charts[1]);
    })
    .await;
}

#[tokio::test]
async fn netdata_is_refused_as_every_item_and_shows_no_value_without_netdata() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let mut settings: Settings = vec![
            ("homepageNetdataEnabled", json!(true)),
            ("netdataURL", json!(NOWHERE)),
        ];
        is_refused_as_every_item(database, "/homepage/netdata/data", "netdata", &settings).await;

        // Netdata cannot be reached: every chart that is on says so, without a number.
        settings.extend(chart(1, "cpu"));
        settings.extend(chart(2, "net-out"));
        let charts = netdata_charts(database, &settings).await;
        assert_eq!(charts.len(), 2);
        for chart in &charts {
            assert_eq!(chart["error"], json!("Netdata did not answer"));
            assert_eq!(chart["value"], Value::Null);
        }
        assert_eq!(charts[0]["title"], json!("Chart 1"));
    })
    .await;
}

#[tokio::test]
async fn monitorr_gives_the_services_of_its_page_with_the_offline_ones_first() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let service = homepage_services::monitorr().await;
        let settings: Settings = vec![
            ("homepageMonitorrEnabled", json!(true)),
            ("monitorrURL", json!(format!("{}/", service.url()))),
            ("monitorrCompact", json!(true)),
        ];
        let app = installed_app_with(database, &settings);

        let answer = get(&app, "/homepage/monitorr/data").await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
        let data = answer.data();
        let services = data["services"].as_object().expect("an object");
        let names: Vec<&String> = services.keys().collect();
        assert_eq!(names, ["Backup & Sync", "Plex", "Router"]);
        assert_eq!(
            services["Plex"],
            json!({
                "status": true,
                "sort": 0,
                // The picture comes with the answer.
                "image": "data:image/png;base64,/9j/4AAQSkZJRg==",
                "link": "https://plex.example.com/web",
            })
        );
        // A picture that cannot be loaded is the picture of PHP for "none".
        assert_eq!(
            services["Router"],
            json!({
                "status": "unresponsive",
                "sort": 1,
                "image": "plugins/images/homepage/no-list.png",
            })
        );
        assert_eq!(services["Backup & Sync"]["status"], json!(false));
        assert_eq!(services["Backup & Sync"]["sort"], json!(2));
        assert_eq!(
            data["options"],
            json!({"title": "Monitorr", "titleToggle": true, "compact": true})
        );
        let seen = service.seen();
        assert_eq!(seen[0].path, "/assets/php/loop.php");
        // The API key of Organizr does not go to Monitorr.
        assert_eq!(seen[0].header("token"), None);
        assert!(
            seen.iter()
                .any(|seen| seen.path == "/assets/data/usrimg/plex.png")
        );
    })
    .await;
}

#[tokio::test]
async fn monitorr_is_refused_as_every_item_and_fails_as_in_php() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let settings: Settings = vec![
            ("homepageMonitorrEnabled", json!(true)),
            ("monitorrURL", json!(NOWHERE)),
        ];
        is_refused_as_every_item(database, "/homepage/monitorr/data", "monitorr", &settings).await;

        // PHP answers 401 for a Monitorr that cannot be reached.
        let app = installed_app_with(database, &settings);
        let answer = get(&app, "/homepage/monitorr/data").await;
        assert_eq!(answer.status, StatusCode::UNAUTHORIZED);
        assert!(!answer.body.contains("127.0.0.1"), "{}", answer.body);

        // A service that is no Monitorr has no page for the tiles.
        let other = homepage_services::netdata().await;
        let settings: Settings = vec![
            ("homepageMonitorrEnabled", json!(true)),
            ("monitorrURL", json!(other.url())),
        ];
        let app = installed_app_with(database, &settings);
        let answer = get(&app, "/homepage/monitorr/data").await;
        assert_eq!(answer.status, StatusCode::UNAUTHORIZED);
        assert_eq!(
            answer.message(),
            json!("Monitorr answered with the status 404")
        );
    })
    .await;
}

#[tokio::test]
async fn speed_test_item_gives_the_last_result_of_speedtest_tracker() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let service = homepage_services::speedtest_tracker().await;
        let settings: Settings = vec![
            ("homepageSpeedtestEnabled", json!(true)),
            ("speedtestURL", json!(service.url())),
            ("speedtestHeader", json!("Line")),
        ];
        let app = installed_app_with(database, &settings);

        let answer = get(&app, "/homepage/speedtest/data").await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
        let data = answer.data();
        assert_eq!(data["data"]["current"]["ping"], json!(12.345));
        assert_eq!(data["data"]["current"]["download"], json!(250.12));
        assert_eq!(data["data"]["average"]["upload"], json!(39));
        // An old version names the highest values `max`.
        assert_eq!(data["data"]["maximum"]["download"], json!(260.5));
        assert_eq!(data["data"]["minimum"]["ping"], json!(9.5));
        assert_eq!(data["data"].get("max"), None);
        assert_eq!(
            data["options"],
            json!({"title": "Line", "titleToggle": true})
        );
        assert_eq!(service.seen()[0].path, "/api/speedtest/latest");

        is_refused_as_every_item(
            database,
            "/homepage/speedtest/data",
            "speedtest",
            &vec![
                ("homepageSpeedtestEnabled", json!(true)),
                ("speedtestURL", json!(NOWHERE)),
            ],
        )
        .await;
    })
    .await;
}

#[tokio::test]
async fn speed_test_item_fails_with_the_answers_of_php() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let settings = |url: String| -> Settings {
            vec![
                ("homepageSpeedtestEnabled", json!(true)),
                ("speedtestURL", json!(url)),
            ]
        };
        let app = installed_app_with(database, &settings(NOWHERE.to_owned()));
        let answer = get(&app, "/homepage/speedtest/data").await;
        assert_eq!(answer.status, StatusCode::INTERNAL_SERVER_ERROR);
        assert!(!answer.body.contains("127.0.0.1"), "{}", answer.body);

        // A service that is no Speedtest Tracker refuses the request.
        let other = homepage_services::netdata().await;
        let app = installed_app_with(database, &settings(other.url()));
        let answer = get(&app, "/homepage/speedtest/data").await;
        assert_eq!(answer.status, StatusCode::CONFLICT);
        assert_eq!(answer.message(), json!("SpeedTest connection error"));
    })
    .await;
}

#[tokio::test]
async fn netronome_item_gives_the_last_test_and_the_average_of_the_time_range() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let service = homepage_services::netronome().await;
        let settings = |range: &str| -> Settings {
            vec![
                ("homepageNetronomeEnabled", json!(true)),
                ("netronomeURL", json!(service.url())),
                ("homepageNetronomeHeader", json!("Line")),
                ("homepageNetronomeTimeRange", json!(range)),
            ]
        };
        let app = installed_app_with(database, &settings("week"));

        let answer = get(&app, "/homepage/netronome/data").await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
        let data = answer.data();
        assert_eq!(
            data["data"]["current"],
            json!({
                "ping": 12.345, "download": 250.12, "upload": 40.26, "jitter": 1.25,
                "server": "A server", "type": "speedtest", "time": "2026-11-03T10:00:00Z",
            })
        );
        assert_eq!(data["data"]["maximum"]["download"], json!(260.5));
        assert_eq!(data["data"]["maximum"]["ping"], json!(20));
        // A latency without a unit is a count of milliseconds.
        assert_eq!(data["data"]["minimum"]["ping"], json!(9.5));
        assert_eq!(data["data"]["minimum"]["upload"], json!(35));
        let average = data["data"]["average"]["download"].as_f64();
        assert!(average.is_some_and(|speed| (speed - 236.9567).abs() < 0.001));
        assert_eq!(data["data"]["tests"], json!(3));
        assert_eq!(
            data["options"],
            json!({"title": "Line", "titleToggle": true, "timeRange": "week"})
        );
        // The request is for the public history, and it carries no login.
        let seen = service.seen();
        assert_eq!(seen.len(), 1);
        assert_eq!(
            seen[0].path,
            "/api/speedtest/public/history?timeRange=week&page=1&limit=1000"
        );
        assert_eq!(seen[0].header("authorization"), None);
        assert_eq!(seen[0].header("cookie"), None);

        // A time range without a test: the last test is an older one, and there is no
        // average.
        let app = installed_app_with(database, &settings("24h"));
        let answer = get(&app, "/homepage/netronome/data").await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
        let data = answer.data();
        assert_eq!(
            data["data"]["current"]["time"],
            json!("2026-11-03T10:00:00Z")
        );
        assert_eq!(data["data"].get("average"), None);
        assert_eq!(data["options"]["timeRange"], json!("24h"));
        assert_eq!(
            service.seen()[2].path,
            "/api/speedtest/public/history?timeRange=all&page=1&limit=1"
        );

        // A text that is no time range of Netronome never goes into the request.
        let app = installed_app_with(database, &settings("all&limit=5"));
        let answer = get(&app, "/homepage/netronome/data").await;
        assert_eq!(answer.data()["options"]["timeRange"], json!("week"));
        assert!(service.seen()[3].path.contains("timeRange=week&"));

        is_refused_as_every_item(
            database,
            "/homepage/netronome/data",
            "netronome",
            &vec![
                ("homepageNetronomeEnabled", json!(true)),
                ("netronomeURL", json!(NOWHERE)),
            ],
        )
        .await;
    })
    .await;
}

#[tokio::test]
async fn netronome_item_fails_as_the_speed_test_item() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let settings = |url: String| -> Settings {
            vec![
                ("homepageNetronomeEnabled", json!(true)),
                ("netronomeURL", json!(url)),
            ]
        };
        let app = installed_app_with(database, &settings(NOWHERE.to_owned()));
        let answer = get(&app, "/homepage/netronome/data").await;
        assert_eq!(answer.status, StatusCode::INTERNAL_SERVER_ERROR);
        assert!(!answer.body.contains("127.0.0.1"), "{}", answer.body);

        // A service that is no Netronome refuses the request, or answers with something
        // that is no history.
        for other in [
            homepage_services::netdata().await,
            homepage_services::speedtest_tracker().await,
        ] {
            let app = installed_app_with(database, &settings(other.url()));
            let answer = get(&app, "/homepage/netronome/data").await;
            assert_eq!(answer.status, StatusCode::CONFLICT);
            assert_eq!(answer.message(), json!("Netronome connection error"));
        }
    })
    .await;
}

#[tokio::test]
async fn octoprint_gives_the_job_and_only_the_webcam_of_the_settings() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let service = homepage_services::octoprint().await;
        let settings = |key: &str| -> Settings {
            vec![
                ("homepageOctoprintEnabled", json!(true)),
                ("octoprintURL", json!(service.url())),
                ("octoprintToken", json!(key)),
            ]
        };
        let app = installed_app_with(database, &settings(OCTOPRINT_KEY));

        let answer = get(&app, "/homepage/octoprint/data").await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
        let data = answer.data();
        assert_eq!(data["data"]["url"], json!(service.url()));
        assert_eq!(data["data"]["job"]["state"], json!("Printing"));
        assert_eq!(
            data["data"]["job"]["job"]["file"]["display"],
            json!("Bracket.gcode")
        );
        assert_eq!(data["data"]["job"]["progress"]["completion"], json!(41.6));
        assert_eq!(
            data["data"]["settings"],
            json!({"webcam": {"webcamEnabled": true, "streamUrl": "/webcam/?action=stream"}})
        );
        // The settings of OctoPrint hold a key, which stays on the server.
        assert!(
            !answer.body.contains(OCTOPRINT_INNER_KEY),
            "{}",
            answer.body
        );
        assert!(!answer.body.contains(OCTOPRINT_KEY), "{}", answer.body);
        assert_eq!(
            data["options"],
            json!({"title": "Octoprint", "titleToggle": true})
        );
        let seen = service.seen();
        assert_eq!(seen[0].path, "/api/job");
        assert_eq!(seen[1].path, "/api/settings");
        assert_eq!(seen[0].header("x-api-key"), Some(OCTOPRINT_KEY));

        // OctoPrint refuses a wrong key.
        let app = installed_app_with(database, &settings("wrong"));
        let answer = get(&app, "/homepage/octoprint/data").await;
        assert_eq!(answer.status, StatusCode::CONFLICT);
        assert_eq!(answer.message(), json!("OctoPrint connection error"));
    })
    .await;
}

#[tokio::test]
async fn octoprint_is_refused_as_every_item_and_fails_without_its_address() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let secret = "made-up-secret-key";
        let settings: Settings = vec![
            ("homepageOctoprintEnabled", json!(true)),
            ("octoprintURL", json!(NOWHERE)),
            ("octoprintToken", json!(secret)),
        ];
        is_refused_as_every_item(database, "/homepage/octoprint/data", "octoprint", &settings)
            .await;

        let app = installed_app_with(database, &settings);
        let answer = get(&app, "/homepage/octoprint/data").await;
        assert_eq!(answer.status, StatusCode::INTERNAL_SERVER_ERROR);
        assert!(!answer.body.contains("127.0.0.1"), "{}", answer.body);
        assert!(!answer.body.contains(secret), "{}", answer.body);
    })
    .await;
}

fn unifi_settings(url: &str, password: &str, site: &str) -> Settings {
    vec![
        ("homepageUnifiEnabled", json!(true)),
        ("unifiURL", json!(url)),
        ("unifiUsername", json!(UNIFI_LOGIN.0)),
        ("unifiPassword", json!(password)),
        ("unifiSiteName", json!(site)),
    ]
}

#[tokio::test]
async fn unifi_logs_in_to_a_classic_controller_and_reads_the_health_of_the_site() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let service = homepage_services::unifi_classic().await;
        let settings = |password: &str, site: &str| unifi_settings(&service.url(), password, site);
        let app = installed_app_with(database, &settings(UNIFI_LOGIN.1, "default"));

        let answer = get(&app, "/homepage/unifi/data").await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
        let health = &answer.data()["content"]["unifi"];
        assert_eq!(health["meta"]["rc"], json!("ok"));
        assert_eq!(health["data"][0]["subsystem"], json!("wlan"));
        assert_eq!(health["data"][0]["num_user"], json!(14));
        assert_eq!(health["data"][1]["wan_ip"], json!("203.0.113.7"));
        let seen = service.seen();
        let paths: Vec<&str> = seen.iter().map(|seen| seen.path.as_str()).collect();
        assert_eq!(
            paths,
            ["/", "/manage", "/api/login", "/api/s/default/stat/health"]
        );
        assert_eq!(
            seen[2].json(),
            json!({
                "username": UNIFI_LOGIN.0,
                "password": UNIFI_LOGIN.1,
                "remember": true,
                "strict": true,
            })
        );
        assert_eq!(seen[2].header("x-csrf-token"), None);
        // The password stays on the server.
        assert!(!answer.body.contains(UNIFI_LOGIN.1), "{}", answer.body);

        // The test passes, and the list of the sites comes for the choice of one.
        let answer = call(&app, As::Admin, "POST", "/test/unifi", None).await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
        assert_eq!(answer.message(), json!("API Connection succeeded"));
        let answer = call(&app, As::Admin, "POST", "/test/unifi/site", None).await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
        assert_eq!(answer.data()["data"][1]["name"], json!("x7k2m9qa"));
        assert_eq!(answer.data()["data"][1]["desc"], json!("Second house"));

        // A wrong password. PHP answers this with a success and no data.
        let app = installed_app_with(database, &settings("wrong", "default"));
        for (method, path) in [
            ("GET", "/homepage/unifi/data"),
            ("POST", "/test/unifi"),
            ("POST", "/test/unifi/site"),
        ] {
            let answer = call(&app, As::Admin, method, path, None).await;
            assert_eq!(answer.status, StatusCode::CONFLICT, "{path}");
            assert_eq!(
                answer.message(),
                json!("Unifi response error - Check Credentials")
            );
        }

        // A site that the controller does not have, and a name that is no name.
        for site in ["other", "", "../../self/sites?"] {
            let app = installed_app_with(database, &settings(UNIFI_LOGIN.1, site));
            let answer = get(&app, "/homepage/unifi/data").await;
            assert_eq!(answer.status, StatusCode::CONFLICT, "{site}");
            assert_eq!(answer.message(), json!("Unifi response error3"));
        }
    })
    .await;
}

#[tokio::test]
async fn unifi_logs_in_to_a_console_with_unifi_os_with_its_token() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let service = homepage_services::unifi_os().await;
        // The name of the site does not count for a console.
        let settings = unifi_settings(&service.url(), UNIFI_LOGIN.1, "other");
        let app = installed_app_with(database, &settings);

        let answer = get(&app, "/homepage/unifi/data").await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
        assert_eq!(
            answer.data()["content"]["unifi"]["data"][3]["subsystem"],
            json!("lan")
        );
        let seen = service.seen();
        let paths: Vec<&str> = seen.iter().map(|seen| seen.path.as_str()).collect();
        assert_eq!(
            paths,
            [
                "/",
                "/api/auth/login",
                "/proxy/network/api/s/default/stat/health"
            ]
        );
        assert_eq!(seen[1].header("x-csrf-token"), Some(UNIFI_TOKEN));
        assert_eq!(
            seen[1].form().get("username").map(String::as_str),
            Some(UNIFI_LOGIN.0)
        );
        assert_eq!(seen[2].header("x-csrf-token"), Some(UNIFI_TOKEN));

        let answer = call(&app, As::Admin, "POST", "/test/unifi", None).await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
        // A console has one site.
        let answer = call(&app, As::Admin, "POST", "/test/unifi/site", None).await;
        assert_eq!(answer.status, StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(
            answer.message(),
            json!("Unifi OS does not support Multi Site")
        );
    })
    .await;
}

#[tokio::test]
async fn unifi_is_refused_as_every_item_and_fails_without_its_address() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let secret = "made-up-secret-password";
        let mut settings = unifi_settings(NOWHERE, secret, "default");
        settings.truncate(4);
        is_refused_as_every_item(database, "/homepage/unifi/data", "unifi", &settings).await;

        let app = installed_app_with(database, &settings);
        for (method, path) in [
            ("GET", "/homepage/unifi/data"),
            ("POST", "/test/unifi"),
            ("POST", "/test/unifi/site"),
        ] {
            let answer = call(&app, As::Admin, method, path, None).await;
            assert_eq!(answer.status, StatusCode::INTERNAL_SERVER_ERROR, "{path}");
            assert!(!answer.body.contains("127.0.0.1"), "{}", answer.body);
            assert!(!answer.body.contains(secret), "{}", answer.body);
        }

        // The tests need the level of a Co-Admin, and the settings of the login, but
        // not the switch of the item.
        let user = seed::logged_in(database, &app, "Sam", 4).await;
        for path in ["/test/unifi", "/test/unifi/site"] {
            let answer = call(&app, As::User(&user), "POST", path, None).await;
            assert_eq!(answer.status, StatusCode::UNAUTHORIZED, "{path}");
            let no_password = installed_app_with(database, &settings[1..3]);
            let answer = call(&no_password, As::Admin, "POST", path, None).await;
            assert_eq!(answer.status, StatusCode::UNPROCESSABLE_ENTITY, "{path}");
            assert_eq!(answer.message(), json!("unifiPassword was not supplied"));
        }
    })
    .await;
}
