//! The Shelfmark item of the homepage, against stand-ins for Shelfmark (D-227).

#![allow(
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    reason = "helper functions of a test file may panic; the lint settings only exempt test functions"
)]

use axum::http::StatusCode;
use organizr_testkit::engines::on_each_engine;
use organizr_testkit::homepage_services::{self, SHELFMARK_KEY};
use organizr_testkit::http::{As, call};
use organizr_testkit::{installed_app_with, seed};
use serde_json::{Value, json};

const ACTIVITY: &str = "/homepage/shelfmark/activity";
const TEST: &str = "/test/shelfmark";

type Changed = Vec<(&'static str, Value)>;

fn settings(url: &str) -> Changed {
    vec![
        ("homepageShelfmarkEnabled", json!(true)),
        ("homepageShelfmarkAuth", json!("1")),
        ("shelfmarkURL", json!(url)),
        ("shelfmarkToken", json!(SHELFMARK_KEY)),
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
async fn activity_holds_only_the_shown_fields() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let service = homepage_services::shelfmark().await;
        let app = installed_app_with(database, &settings(&service.url()));

        let answer = call(&app, As::Admin, "GET", ACTIVITY, None).await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
        assert_eq!(
            answer.data(),
            json!({
                "downloads": [
                    {"title": "Dune", "status": "Downloading from [link]", "state": "downloading",
                     "size": "2.4 MB", "source": "Libgen", "progress": 47},
                    {"title": "Middlemarch", "status": "Queued", "state": "queued",
                     "size": "1.2 MB", "source": "Anna's Archive", "progress": 0},
                    {"title": "Ulysses", "status": "No source had the book", "state": "error",
                     "size": "", "source": "", "progress": 0},
                    {"title": "Emma", "status": "Complete", "state": "complete",
                     "size": "845.0 kB", "source": "", "progress": 100},
                ],
                "requests": [
                    {"title": "Persuasion", "author": "Jane Austen", "status": "pending", "type": "ebook"},
                    {"title": "Beloved", "author": "Toni Morrison", "status": "rejected", "type": "audiobook"},
                    {"title": "Emma", "author": "Jane Austen", "status": "fulfilled", "type": "ebook"},
                ],
                "badge": 3,
                "showType": true,
            })
        );
        // No user name, note, path, address or key reaches the browser.
        for hidden in [
            "robin",
            "uma",
            "book club",
            "not available",
            "/books/",
            "mirror.example",
            "key=secret",
            SHELFMARK_KEY,
        ] {
            assert!(!answer.body.contains(hidden), "{hidden}: {}", answer.body);
        }

        let seen = service.seen();
        assert_eq!(seen.len(), 1);
        assert_eq!(seen[0].method, "GET");
        assert_eq!(seen[0].path, "/api/activity/snapshot");
        assert_eq!(seen[0].header("x-api-key"), Some(SHELFMARK_KEY));
    })
    .await;
}

#[tokio::test]
async fn type_is_left_out_when_its_switch_is_off() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let service = homepage_services::shelfmark().await;
        let changed = with(
            settings(&service.url()),
            &[("homepageShelfmarkShowType", json!(false))],
        );
        let app = installed_app_with(database, &changed);

        let answer = call(&app, As::Admin, "GET", ACTIVITY, None).await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
        let data = answer.data();
        assert_eq!(data["showType"], false);
        assert_eq!(
            data["requests"][0],
            json!({"title": "Persuasion", "author": "Jane Austen", "status": "pending"})
        );
        assert!(!answer.body.contains("audiobook"), "{}", answer.body);
    })
    .await;
}

#[tokio::test]
async fn shelfmark_without_authentication_needs_no_key() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let service = homepage_services::shelfmark_without_auth().await;
        let changed = with(settings(&service.url()), &[("shelfmarkToken", json!(""))]);
        let app = installed_app_with(database, &changed);

        let answer = call(&app, As::Admin, "GET", ACTIVITY, None).await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
        assert_eq!(answer.data()["badge"], 3);
        assert_eq!(service.seen()[0].header("x-api-key"), None);
    })
    .await;
}

#[tokio::test]
async fn refusals_of_shelfmark_are_named_not_shown() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let service = homepage_services::shelfmark().await;
        let wrong = with(
            settings(&service.url()),
            &[("shelfmarkToken", json!("a-wrong-shelfmark-key"))],
        );
        let app = installed_app_with(database, &wrong);
        let answer = call(&app, As::Admin, "GET", ACTIVITY, None).await;
        assert_eq!(answer.status, StatusCode::INTERNAL_SERVER_ERROR);
        let text = answer.message();
        let text = text.as_str().unwrap_or_default();
        assert!(text.starts_with("Shelfmark answered HTTP 401"), "{text}");
        assert!(!answer.body.contains("a-wrong-shelfmark-key"));
        assert!(!answer.body.contains(&service.url()));

        let service = homepage_services::shelfmark_without_admin_user().await;
        let app = installed_app_with(database, &settings(&service.url()));
        let answer = call(&app, As::Admin, "GET", ACTIVITY, None).await;
        assert_eq!(answer.status, StatusCode::INTERNAL_SERVER_ERROR);
        let text = answer.message();
        assert!(
            text.as_str()
                .is_some_and(|text| text.starts_with("Shelfmark answered HTTP 403")),
            "{}",
            answer.body
        );
    })
    .await;
}

#[tokio::test]
async fn unreachable_install_is_a_plain_error() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let closed = std::net::TcpListener::bind("127.0.0.1:0").expect("a free port");
        let url = format!("http://{}", closed.local_addr().expect("an address"));
        drop(closed);
        let app = installed_app_with(database, &settings(&url));
        let answer = call(&app, As::Admin, "GET", ACTIVITY, None).await;
        assert_eq!(answer.status, StatusCode::INTERNAL_SERVER_ERROR);
        assert!(
            answer
                .message()
                .as_str()
                .is_some_and(|text| text.starts_with("Could not reach Shelfmark")),
            "{}",
            answer.body
        );
        let address = url.trim_start_matches("http://");
        assert!(!answer.body.contains(address), "{}", answer.body);
        assert!(!answer.body.contains(SHELFMARK_KEY));
    })
    .await;
}

#[tokio::test]
async fn path_only_address_is_not_configured() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let app = installed_app_with(database, &settings("/shelfmark"));
        let answer = call(&app, As::Admin, "GET", ACTIVITY, None).await;
        assert_eq!(answer.status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(answer.message(), json!("Shelfmark is not configured"));
    })
    .await;
}

#[tokio::test]
async fn item_needs_its_switch_its_address_and_the_level() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let service = homepage_services::shelfmark().await;
        let app = installed_app_with(database, &settings(&service.url()));
        let user = seed::logged_in(database, &app, "Robin", 4).await;
        for who in [As::Guest, As::User(&user)] {
            let answer = call(&app, who, "GET", ACTIVITY, None).await;
            assert_eq!(answer.status, StatusCode::UNAUTHORIZED);
        }

        let off = with(
            settings(&service.url()),
            &[("homepageShelfmarkEnabled", json!(false))],
        );
        let answer = call(
            &installed_app_with(database, &off),
            As::Admin,
            "GET",
            ACTIVITY,
            None,
        )
        .await;
        assert_eq!(answer.status, StatusCode::CONFLICT);

        let no_address = with(settings(""), &[]);
        let answer = call(
            &installed_app_with(database, &no_address),
            As::Admin,
            "GET",
            ACTIVITY,
            None,
        )
        .await;
        assert_eq!(answer.status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(answer.message(), json!("shelfmarkURL was not supplied"));
        assert_eq!(service.seen().len(), 0);
    })
    .await;
}

#[tokio::test]
async fn item_is_listed_alone_or_in_the_combined_downloader() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let alone = with(
            settings("http://shelfmark.example.com"),
            &[("homepageOrdershelfmark", json!("3"))],
        );
        let app = installed_app_with(database, &alone);
        let listed = call(&app, As::Admin, "GET", "/homepage/items", None).await;
        assert_eq!(
            listed.data(),
            json!([{"key": "homepageOrdershelfmark", "kind": "shelfmark", "id": ""}])
        );

        let combined = with(alone, &[("homepageShelfmarkCombine", json!(true))]);
        let app = installed_app_with(database, &combined);
        let listed = call(&app, As::Admin, "GET", "/homepage/items", None).await;
        assert_eq!(
            listed.data(),
            json!([{
                "key": "homepageOrderdownloader", "kind": "downloader", "id": "",
                "options": {"members": ["shelfmark"]},
            }])
        );
    })
    .await;
}

#[tokio::test]
async fn connection_test_reads_the_activity_and_names_no_key() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let service = homepage_services::shelfmark().await;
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
            ("GET", "/api/activity/snapshot")
        );

        let wrong = test(&with(
            settings(&url),
            &[("shelfmarkToken", json!("a-wrong-key"))],
        ))
        .await;
        assert_eq!(wrong.status, StatusCode::INTERNAL_SERVER_ERROR);
        assert!(
            wrong.message().as_str().is_some_and(
                |text| text.starts_with("Connection test failed: Shelfmark answered HTTP 401")
            ),
            "{}",
            wrong.body
        );
        assert!(!wrong.body.contains("a-wrong-key"));
        assert!(!wrong.body.contains("127.0.0.1"));

        let none = test(&with(settings(&url), &[("shelfmarkURL", json!(""))])).await;
        assert_eq!(none.status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(none.message(), json!("Shelfmark URL is not defined"));

        // Only an Admin or a Co-Admin runs the test.
        let app = installed_app_with(database, &settings(&url));
        let user = seed::logged_in(database, &app, "uma", 4).await;
        let answer = call(&app, As::User(&user), "POST", TEST, None).await;
        assert_eq!(answer.status, StatusCode::UNAUTHORIZED);
    })
    .await;
}
