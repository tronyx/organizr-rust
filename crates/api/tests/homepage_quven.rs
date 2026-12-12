//! The Quven item of the homepage, against stand-ins for Quven (D-228).

#![allow(
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    reason = "helper functions of a test file may panic; the lint settings only exempt test functions"
)]

use axum::http::StatusCode;
use organizr_testkit::engines::on_each_engine;
use organizr_testkit::homepage_services::{self, QUVEN_KEY};
use organizr_testkit::http::{As, call};
use organizr_testkit::{installed_app_with, seed};
use serde_json::{Value, json};

const DATA: &str = "/homepage/quven/data";
const TEST: &str = "/test/quven";

type Changed = Vec<(&'static str, Value)>;

fn settings(url: &str) -> Changed {
    vec![
        ("homepageQuvenEnabled", json!(true)),
        ("homepageQuvenAuth", json!("1")),
        ("quvenURL", json!(url)),
        ("quvenToken", json!(QUVEN_KEY)),
    ]
}

/// The settings with other values for some of them.
fn with(mut settings: Changed, changes: &[(&'static str, Value)]) -> Changed {
    for (key, value) in changes {
        settings.retain(|(known, _)| known != key);
        settings.push((key, value.clone()));
    }
    settings
}

#[tokio::test]
async fn data_holds_only_the_shown_fields() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let service = homepage_services::quven().await;
        let url = service.url();
        let app = installed_app_with(database, &settings(&url));

        // Browsers arriving together share one cold read of each resource.
        let (answer, concurrent) = tokio::join!(
            call(&app, As::Admin, "GET", DATA, None),
            call(&app, As::Admin, "GET", DATA, None),
        );
        assert_eq!(concurrent.data(), answer.data());
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
        assert_eq!(
            answer.data(),
            json!({
                "server": {"name": "Den Server", "version": "1.5.21"},
                "link": url,
                "streams": {
                    "items": [
                        {"title": "The Lighthouse", "kind": "episode",
                         "seriesTitle": "Harbor Lights", "seasonNumber": 2, "episodeNumber": 5,
                         "positionSeconds": 1260, "durationSeconds": 2520, "progress": 50,
                         "playbackMethod": "Transcode", "isTranscoding": true,
                         "bitrateKbps": 8000, "viewer": "Robin", "client": "web",
                         "device": "Den TV", "platform": "Linux"},
                        {"title": "Quiet Fields", "kind": "movie", "seriesTitle": null,
                         "seasonNumber": null, "episodeNumber": null, "positionSeconds": 600,
                         "durationSeconds": 6000, "progress": 10, "playbackMethod": null,
                         "isTranscoding": false, "bitrateKbps": null, "viewer": null,
                         "client": null, "device": null, "platform": null},
                    ],
                    "totalBitrateKbps": 8000,
                    "refreshAfterSeconds": 15,
                },
                "statistics": {"movies": 812, "shows": 64, "episodes": 3120, "files": 4100,
                               "storageBytes": 21_990_232_555_520_u64},
                "badge": 2,
            })
        );
        // No id, poster address or key reaches the browser.
        for hidden in ["0b5c1f7e", "posters.example", QUVEN_KEY] {
            assert!(!answer.body.contains(hidden), "{hidden}: {}", answer.body);
        }
        let seen = service.seen();
        let paths: Vec<&str> = seen.iter().map(|request| request.path.as_str()).collect();
        assert_eq!(
            paths,
            [
                "/api/integration/v1/server",
                "/api/integration/v1/sessions",
                "/api/integration/v1/statistics",
            ]
        );
        for request in &seen {
            assert_eq!(request.method, "GET");
            assert_eq!(request.header("x-quven-key"), Some(QUVEN_KEY));
        }

        // A second look a moment later is answered from what was read: Quven allows a key
        // only 120 requests a minute.
        let again = call(&app, As::Admin, "GET", DATA, None).await;
        assert_eq!(again.status, StatusCode::OK, "{}", again.body);
        assert_eq!(again.data()["badge"], 2);
        assert_eq!(service.seen().len(), 3);
    })
    .await;
}

#[tokio::test]
async fn parts_that_are_off_are_not_asked() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let service = homepage_services::quven().await;
        let changed = with(
            settings(&service.url()),
            &[
                ("homepageQuvenStreams", json!(false)),
                ("homepageQuvenStatistics", json!(false)),
            ],
        );
        let app = installed_app_with(database, &changed);

        let answer = call(&app, As::Admin, "GET", DATA, None).await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
        let data = answer.data();
        assert_eq!(data["streams"], Value::Null);
        assert_eq!(data["statistics"], Value::Null);
        assert_eq!(data["badge"], 0);
        let seen = service.seen();
        assert_eq!(seen.len(), 1);
        assert_eq!(seen[0].path, "/api/integration/v1/server");
    })
    .await;
}

#[tokio::test]
async fn refusals_of_quven_are_named_not_shown() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let service = homepage_services::quven().await;
        let wrong = with(
            settings(&service.url()),
            &[("quvenToken", json!("qvn_a-wrong-quven-key"))],
        );
        let app = installed_app_with(database, &wrong);
        let answer = call(&app, As::Admin, "GET", DATA, None).await;
        assert_eq!(answer.status, StatusCode::INTERNAL_SERVER_ERROR);
        let text = answer.message();
        let text = text.as_str().unwrap_or_default();
        assert!(text.starts_with("Quven answered HTTP 401"), "{text}");
        assert!(!answer.body.contains("qvn_a-wrong-quven-key"));
        assert!(!answer.body.contains(&service.url()));

        let retry = call(&app, As::Admin, "GET", DATA, None).await;
        assert_eq!(retry.status, answer.status);
        assert_eq!(service.seen().len(), 1);

        let old = homepage_services::quven_without_integration_api().await;
        let app = installed_app_with(database, &settings(&old.url()));
        let answer = call(&app, As::Admin, "GET", DATA, None).await;
        assert_eq!(answer.status, StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(
            answer.message(),
            json!("This Quven server has no Integration API (update Quven)")
        );

        let busy = homepage_services::quven_busy().await;
        let app = installed_app_with(database, &settings(&busy.url()));
        let answer = call(&app, As::Admin, "GET", DATA, None).await;
        assert_eq!(answer.status, StatusCode::INTERNAL_SERVER_ERROR);
        assert!(
            answer
                .message()
                .as_str()
                .is_some_and(|text| text.starts_with("Quven answered HTTP 429")),
            "{}",
            answer.body
        );
        // A throttled key pauses all homepage requests for a minute.
        call(&app, As::Admin, "GET", DATA, None).await;
        assert_eq!(busy.seen().len(), 1);
    })
    .await;
}

#[tokio::test]
async fn path_only_address_is_not_configured() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let app = installed_app_with(database, &settings("/quven"));
        let answer = call(&app, As::Admin, "GET", DATA, None).await;
        assert_eq!(answer.status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(answer.message(), json!("Quven is not configured"));
    })
    .await;
}

#[tokio::test]
async fn item_needs_its_switch_its_address_its_key_and_the_level() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let service = homepage_services::quven().await;
        let app = installed_app_with(database, &settings(&service.url()));
        let user = seed::logged_in(database, &app, "Robin", 4).await;
        for who in [As::Guest, As::User(&user)] {
            let answer = call(&app, who, "GET", DATA, None).await;
            assert_eq!(answer.status, StatusCode::UNAUTHORIZED);
        }

        let off = with(
            settings(&service.url()),
            &[("homepageQuvenEnabled", json!(false))],
        );
        let answer = call(
            &installed_app_with(database, &off),
            As::Admin,
            "GET",
            DATA,
            None,
        )
        .await;
        assert_eq!(answer.status, StatusCode::CONFLICT);

        let no_key = with(settings(&service.url()), &[("quvenToken", json!(""))]);
        let answer = call(
            &installed_app_with(database, &no_key),
            As::Admin,
            "GET",
            DATA,
            None,
        )
        .await;
        assert_eq!(answer.status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(answer.message(), json!("quvenToken was not supplied"));
        assert_eq!(service.seen().len(), 0);
    })
    .await;
}

#[tokio::test]
async fn item_is_listed_in_its_place() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let placed = with(
            settings("http://quven.example.com:5181"),
            &[("homepageOrderquven", json!("3"))],
        );
        let app = installed_app_with(database, &placed);
        let listed = call(&app, As::Admin, "GET", "/homepage/items", None).await;
        assert_eq!(
            listed.data(),
            json!([{"key": "homepageOrderquven", "kind": "quven", "id": ""}])
        );
    })
    .await;
}

#[tokio::test]
async fn connection_test_reads_the_server_and_names_no_key() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let service = homepage_services::quven().await;
        let url = service.url();
        let test = async |changed: &Changed| {
            call(
                &installed_app_with(database, changed),
                As::Admin,
                "POST",
                TEST,
                None,
            )
            .await
        };

        let answer = test(&settings(&url)).await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
        assert_eq!(answer.message(), json!("API Connection succeeded"));
        let seen = service.seen();
        assert_eq!(seen.len(), 1);
        assert_eq!(
            (seen[0].method.as_str(), seen[0].path.as_str()),
            ("GET", "/api/integration/v1/server")
        );

        let wrong = test(&with(
            settings(&url),
            &[("quvenToken", json!("qvn_a-wrong-key"))],
        ))
        .await;
        assert_eq!(wrong.status, StatusCode::INTERNAL_SERVER_ERROR);
        assert!(
            wrong.message().as_str().is_some_and(
                |text| text.starts_with("Connection test failed: Quven answered HTTP 401")
            ),
            "{}",
            wrong.body
        );
        assert!(!wrong.body.contains("qvn_a-wrong-key"));
        assert!(!wrong.body.contains("127.0.0.1"));

        let old = homepage_services::quven_without_integration_api().await;
        let answer = test(&settings(&old.url())).await;
        assert_eq!(answer.status, StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(
            answer.message(),
            json!(
                "Connection test failed: This Quven server has no Integration API (update Quven)"
            )
        );

        let none = test(&with(settings(&url), &[("quvenURL", json!(""))])).await;
        assert_eq!(none.status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(none.message(), json!("Quven URL is not defined"));
        let no_key = test(&with(settings(&url), &[("quvenToken", json!(""))])).await;
        assert_eq!(no_key.status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(
            no_key.message(),
            json!("Quven integration key is not defined")
        );

        // Only an Admin or a Co-Admin runs the test.
        let app = installed_app_with(database, &settings(&url));
        let user = seed::logged_in(database, &app, "uma", 4).await;
        let answer = call(&app, As::User(&user), "POST", TEST, None).await;
        assert_eq!(answer.status, StatusCode::UNAUTHORIZED);
    })
    .await;
}
