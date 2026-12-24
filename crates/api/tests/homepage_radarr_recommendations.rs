//! The Radarr Recommendations item of the homepage, against a stand-in for Radarr.

#![allow(
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    reason = "helper functions of a test file may panic; the lint settings only exempt test functions"
)]

use axum::http::{StatusCode, header};
use axum::routing::{get, post};
use axum::{Json, Router};
use organizr_testkit::engines::on_each_engine;
use organizr_testkit::homepage_services::{self, ARR_KEY};
use organizr_testkit::http::{Answer, As, call};
use organizr_testkit::services::{Seen, StandIn};
use organizr_testkit::{installed_app_with, seed};
use serde_json::{Value, json};

/// The settings of an install that shows Radarr to level 4.
fn settings(radarr: &StandIn) -> Vec<(&'static str, Value)> {
    vec![
        ("homepageRadarrEnabled", json!(true)),
        ("homepageRadarrAuth", json!("4")),
        ("radarrURL", json!(radarr.url())),
        ("radarrToken", json!(ARR_KEY)),
    ]
}

/// The kinds of the items that the homepage lists for a caller.
async fn kinds(app: &Router, who: As<'_>) -> Vec<String> {
    call(app, who, "GET", "/homepage/items", None)
        .await
        .data()
        .as_array()
        .expect("a list of items")
        .iter()
        .map(|item| item["kind"].as_str().unwrap_or("?").to_owned())
        .collect()
}

#[tokio::test]
async fn recommendations_item_needs_its_switch_and_level() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let radarr = homepage_services::radarr().await;

        let off = installed_app_with(database, &settings(&radarr));
        assert!(
            !kinds(&off, As::Admin)
                .await
                .contains(&"radarrrecommendations".to_owned())
        );

        let mut changed = settings(&radarr);
        changed.push(("homepageRadarrRecommendationsEnabled", json!(true)));
        let app = installed_app_with(database, &changed);
        let user = seed::logged_in(database, &app, "zed", 4).await;
        assert!(
            kinds(&app, As::Admin)
                .await
                .contains(&"radarrrecommendations".to_owned())
        );
        // The user has the level of Radarr, and not the level of the item.
        assert!(
            !kinds(&app, As::User(&user))
                .await
                .contains(&"radarrrecommendations".to_owned())
        );
    })
    .await;
}

const LIST: &str = "/homepage/radarr/recommendations";

/// The settings of an install that shows the recommendations of Radarr.
fn recommending(radarr: &StandIn) -> Vec<(&'static str, Value)> {
    let mut changed = settings(radarr);
    changed.push(("homepageRadarrRecommendationsEnabled", json!(true)));
    changed
}

/// The ids of the films of an answer.
fn ids(answer: &Answer) -> Vec<u64> {
    answer.data()["movies"]
        .as_array()
        .expect("a list of films")
        .iter()
        .map(|film| film["tmdbId"].as_u64().unwrap_or(0))
        .collect()
}

/// The bodies of the requests with POST that a stand-in got at a path.
fn posted(radarr: &StandIn, path: &str) -> Vec<Value> {
    radarr
        .seen()
        .iter()
        .filter(|seen| seen.method == "POST" && seen.path == path)
        .map(Seen::json)
        .collect()
}

/// How many requests with POST a stand-in got.
fn posts(radarr: &StandIn) -> usize {
    radarr
        .seen()
        .iter()
        .filter(|seen| seen.method == "POST")
        .count()
}

#[tokio::test]
async fn recommendations_need_the_switch_of_radarr() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let radarr = homepage_services::radarr().await;
        let mut changed = recommending(&radarr);
        changed.push(("homepageRadarrEnabled", json!(false)));
        let app = installed_app_with(database, &changed);

        assert!(
            !kinds(&app, As::Admin)
                .await
                .contains(&"radarrrecommendations".to_owned())
        );
        let answer = call(&app, As::Admin, "GET", LIST, None).await;
        assert_eq!(answer.status, StatusCode::CONFLICT, "{}", answer.body);
        assert_eq!(
            answer.message(),
            "homepageRadarrEnabled module is not enabled"
        );
        assert!(radarr.seen().is_empty(), "{:?}", radarr.seen());
    })
    .await;
}

#[tokio::test]
async fn list_shows_recommendations_with_posters() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let radarr = homepage_services::radarr().await;
        let app = installed_app_with(database, &recommending(&radarr));

        let answer = call(&app, As::Admin, "GET", LIST, None).await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
        assert_eq!(ids(&answer), [603, 604]);
        let data = answer.data();
        assert_eq!(data["canAct"], true);
        let film = &data["movies"][0];
        assert_eq!(film["title"], "The Recommended Film");
        assert_eq!(film["year"], 1999);
        assert_eq!(film["runtime"], 136);
        assert!(film["rating"].as_f64().is_some_and(|rating| rating > 0.0));
        assert_eq!(film["genres"], json!(["Action", "Science Fiction"]));
        assert_eq!(film["overview"], "A film that Radarr recommends.");
        assert_eq!(film["poster"], "data/cache/poster-movie-603.jpg");
        let bare = &data["movies"][1];
        assert_eq!(bare["title"], "The Bare Film");
        assert_eq!(bare["poster"], Value::Null);
        assert_eq!(bare["genres"], json!([]));
    })
    .await;
}

#[tokio::test]
async fn unreachable_radarr_is_an_error_without_its_address() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        // Nothing listens at this address.
        let changed = [
            ("homepageRadarrEnabled", json!(true)),
            ("homepageRadarrRecommendationsEnabled", json!(true)),
            ("radarrURL", json!("http://127.0.0.1:9")),
            ("radarrToken", json!(ARR_KEY)),
        ];
        let app = installed_app_with(database, &changed);

        let answer = call(&app, As::Admin, "GET", LIST, None).await;
        assert_eq!(
            answer.status,
            StatusCode::INTERNAL_SERVER_ERROR,
            "{}",
            answer.body
        );
        assert_eq!(answer.message(), "Radarr cannot be reached");
        assert!(!answer.body.contains("127.0.0.1"), "{}", answer.body);
        assert!(!answer.body.contains(ARR_KEY), "{}", answer.body);
    })
    .await;
}

#[tokio::test]
async fn limit_is_clamped() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let radarr = homepage_services::radarr().await;
        // A text that is no number cannot be stored, so the limit is then the default.
        for (limit, films) in [("1", 1), ("0", 1), ("500", 2)] {
            let mut changed = recommending(&radarr);
            changed.push(("homepageRadarrRecommendationsLimit", json!(limit)));
            let app = installed_app_with(database, &changed);
            let answer = call(&app, As::Admin, "GET", LIST, None).await;
            assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
            assert_eq!(ids(&answer).len(), films, "the limit {limit}");
        }
    })
    .await;
}

#[tokio::test]
async fn title_is_the_header_of_the_settings() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let radarr = homepage_services::radarr().await;
        // An empty header falls back to "Recommendations", so the row always has one.
        for (header, title) in [
            (None, "Recommendations"),
            (Some("Radarr Recommendations"), "Radarr Recommendations"),
            (Some("  Films to add  "), "Films to add"),
            (Some("   "), "Recommendations"),
        ] {
            let mut changed = recommending(&radarr);
            if let Some(header) = header {
                changed.push(("homepageRadarrRecommendationsHeader", json!(header)));
            }
            let app = installed_app_with(database, &changed);
            let answer = call(&app, As::Admin, "GET", LIST, None).await;
            assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
            assert_eq!(
                answer.data()["title"],
                json!(title),
                "the header {header:?}"
            );
        }
    })
    .await;
}

#[tokio::test]
async fn chosen_install_is_used() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let first = homepage_services::radarr().await;
        let second = homepage_services::radarr().await;
        let mut changed = recommending(&first);
        changed.extend([
            (
                "radarrURL",
                json!(format!("{}, {}", first.url(), second.url())),
            ),
            ("radarrToken", json!(format!("{ARR_KEY},{ARR_KEY}"))),
            (
                "homepageRadarrRecommendationsInstall",
                json!(format!(" {} ", second.url())),
            ),
        ]);
        let app = installed_app_with(database, &changed);

        let answer = call(&app, As::Admin, "GET", LIST, None).await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
        assert_eq!(ids(&answer), [603, 604]);
        let added = call(&app, As::Admin, "POST", &format!("{LIST}/603/add"), None).await;
        assert_eq!(added.status, StatusCode::OK, "{}", added.body);
        assert!(first.seen().is_empty(), "{:?}", first.seen());
        assert_eq!(posted(&second, "/api/v3/movie").len(), 1);
    })
    .await;
}

#[tokio::test]
async fn first_install_is_used_without_a_choice() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let first = homepage_services::radarr().await;
        let second = homepage_services::radarr().await;
        let mut changed = recommending(&first);
        changed.extend([
            (
                "radarrURL",
                json!(format!("{},{}", first.url(), second.url())),
            ),
            ("radarrToken", json!(format!("{ARR_KEY},{ARR_KEY}"))),
        ]);
        let app = installed_app_with(database, &changed);

        let answer = call(&app, As::Admin, "GET", LIST, None).await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
        assert_eq!(first.seen().len(), 1, "{:?}", first.seen());
        assert!(second.seen().is_empty(), "{:?}", second.seen());
    })
    .await;
}

#[tokio::test]
async fn missing_install_is_refused() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let first = homepage_services::radarr().await;
        let second = homepage_services::radarr().await;
        let message =
            "The install chosen for the recommendations is no longer in the Radarr settings";

        // The setting names an address that the list does not have.
        let mut gone = recommending(&first);
        gone.push(("homepageRadarrRecommendationsInstall", json!(second.url())));
        // The address of the setting has no key at its place.
        let mut keyless = recommending(&first);
        keyless.extend([
            (
                "radarrURL",
                json!(format!("{},{}", first.url(), second.url())),
            ),
            ("homepageRadarrRecommendationsInstall", json!(second.url())),
        ]);
        for changed in [gone, keyless] {
            let app = installed_app_with(database, &changed);
            for (method, path) in [
                ("GET", LIST.to_owned()),
                ("POST", format!("{LIST}/603/add")),
                ("POST", format!("{LIST}/603/exclude")),
            ] {
                let answer = call(&app, As::Admin, method, &path, None).await;
                assert_eq!(answer.status, StatusCode::CONFLICT, "{}", answer.body);
                assert_eq!(answer.message(), message);
                assert!(!answer.body.contains("127.0.0.1"), "{}", answer.body);
            }
        }
        // No other install is asked in its place.
        assert!(first.seen().is_empty(), "{:?}", first.seen());
        assert!(second.seen().is_empty(), "{:?}", second.seen());
    })
    .await;
}

#[tokio::test]
async fn user_below_action_group_can_view_but_not_act() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let radarr = homepage_services::radarr().await;
        let mut changed = recommending(&radarr);
        changed.push(("homepageRadarrRecommendationsAuth", json!("4")));
        let app = installed_app_with(database, &changed);
        let user = seed::logged_in(database, &app, "zed", 4).await;

        let answer = call(&app, As::User(&user), "GET", LIST, None).await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
        assert_eq!(ids(&answer), [603, 604]);
        assert_eq!(answer.data()["canAct"], false);

        for action in ["add", "exclude"] {
            let path = format!("{LIST}/603/{action}");
            let refused = call(&app, As::User(&user), "POST", &path, None).await;
            assert_eq!(refused.status, StatusCode::UNAUTHORIZED, "{}", refused.body);
        }
        assert_eq!(posts(&radarr), 0);

        // A guest gets neither the list nor the actions.
        let guest = call(&app, As::Guest, "GET", LIST, None).await;
        assert_eq!(guest.status, StatusCode::UNAUTHORIZED, "{}", guest.body);
    })
    .await;
}

#[tokio::test]
async fn add_uses_settings_or_radarrs_first() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let radarr = homepage_services::radarr().await;
        let app = installed_app_with(database, &recommending(&radarr));

        let added = call(&app, As::Admin, "POST", &format!("{LIST}/603/add"), None).await;
        assert_eq!(added.status, StatusCode::OK, "{}", added.body);
        assert_eq!(added.json()["response"]["result"], "success");
        assert_eq!(added.message(), "The Recommended Film was added to Radarr");
        let sent = posted(&radarr, "/api/v3/movie");
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0]["tmdbId"], 603);
        assert_eq!(sent[0]["title"], "The Recommended Film");
        assert_eq!(sent[0]["rootFolderPath"], "/media");
        assert_eq!(sent[0]["qualityProfileId"], 1);
        assert_eq!(sent[0]["monitored"], true);
        assert_eq!(sent[0]["minimumAvailability"], "released");
        assert_eq!(sent[0]["addOptions"], json!({"searchForMovie": true}));

        let other = homepage_services::radarr().await;
        let mut changed = recommending(&other);
        changed.extend([
            ("homepageRadarrRecommendationsRootFolder", json!("/media")),
            ("homepageRadarrRecommendationsQualityProfile", json!("4")),
            ("homepageRadarrRecommendationsSearch", json!(false)),
        ]);
        let app = installed_app_with(database, &changed);
        let added = call(&app, As::Admin, "POST", &format!("{LIST}/603/add"), None).await;
        assert_eq!(added.status, StatusCode::OK, "{}", added.body);
        let sent = posted(&other, "/api/v3/movie");
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0]["rootFolderPath"], "/media");
        assert_eq!(sent[0]["qualityProfileId"], 4);
        assert_eq!(sent[0]["addOptions"], json!({"searchForMovie": false}));
    })
    .await;
}

#[tokio::test]
async fn stale_folder_is_refused() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let radarr = homepage_services::radarr().await;
        let mut changed = recommending(&radarr);
        changed.push(("homepageRadarrRecommendationsRootFolder", json!("/gone")));
        let app = installed_app_with(database, &changed);

        let answer = call(&app, As::Admin, "POST", &format!("{LIST}/603/add"), None).await;
        assert_eq!(answer.status, StatusCode::CONFLICT, "{}", answer.body);
        assert_eq!(
            answer.message(),
            "The root folder of the settings is no longer in Radarr"
        );
        assert_eq!(posts(&radarr), 0);
    })
    .await;
}

#[tokio::test]
async fn stale_profile_is_refused() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let radarr = homepage_services::radarr().await;
        for profile in ["9", "HD-1080p"] {
            let mut changed = recommending(&radarr);
            changed.push((
                "homepageRadarrRecommendationsQualityProfile",
                json!(profile),
            ));
            let app = installed_app_with(database, &changed);

            let answer = call(&app, As::Admin, "POST", &format!("{LIST}/603/add"), None).await;
            assert_eq!(answer.status, StatusCode::CONFLICT, "{}", answer.body);
            assert_eq!(
                answer.message(),
                "The quality profile of the settings is no longer in Radarr"
            );
        }
        assert_eq!(posts(&radarr), 0);
    })
    .await;
}

#[tokio::test]
async fn refused_add_shows_radarrs_text() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let radarr = homepage_services::radarr().await;
        let app = installed_app_with(database, &recommending(&radarr));

        let answer = call(&app, As::Admin, "POST", &format!("{LIST}/604/add"), None).await;
        assert_eq!(
            answer.status,
            StatusCode::INTERNAL_SERVER_ERROR,
            "{}",
            answer.body
        );
        assert_eq!(answer.message(), "This movie has already been added");
    })
    .await;
}

/// A stand-in for an address that is not the one of Radarr: it answers a question
/// about a film, and sends what changes Radarr to another address.
async fn redirecting_radarr() -> StandIn {
    let moved = || async {
        (
            StatusCode::MOVED_PERMANENTLY,
            [(header::LOCATION, "/api/v3/moved")],
        )
    };
    StandIn::start(
        Router::new()
            .route(
                "/api/v3/movie/lookup/tmdb",
                get(|| async { Json(json!({"tmdbId": 603, "title": "The Film", "year": 1999})) }),
            )
            .route(
                "/api/v3/rootfolder",
                get(|| async { Json(json!([{"path": "/movies"}])) }),
            )
            .route(
                "/api/v3/qualityprofile",
                get(|| async { Json(json!([{"id": 1, "name": "Any"}])) }),
            )
            .route("/api/v3/movie", post(moved))
            .route("/api/v3/exclusions", post(moved))
            .route("/api/v3/moved", get(|| async { Json(json!([])) })),
    )
    .await
}

#[tokio::test]
async fn redirected_action_says_that_the_address_is_wrong() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let radarr = redirecting_radarr().await;
        let app = installed_app_with(database, &recommending(&radarr));

        for action in ["add", "exclude"] {
            let path = format!("{LIST}/603/{action}");
            let answer = call(&app, As::Admin, "POST", &path, None).await;
            assert_eq!(
                answer.status,
                StatusCode::INTERNAL_SERVER_ERROR,
                "{}",
                answer.body
            );
            assert_eq!(
                answer.message(),
                "Radarr answered with a redirect. Enter the address that Radarr answers at."
            );
            assert!(!answer.body.contains(&radarr.url()), "{}", answer.body);
        }
        // The redirect was not followed.
        let asked: Vec<String> = radarr.seen().iter().map(|seen| seen.path.clone()).collect();
        assert!(
            !asked.iter().any(|path| path == "/api/v3/moved"),
            "{asked:?}"
        );
    })
    .await;
}

#[tokio::test]
async fn exclude_posts_exclusion() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let radarr = homepage_services::radarr().await;
        let app = installed_app_with(database, &recommending(&radarr));

        let answer = call(
            &app,
            As::Admin,
            "POST",
            &format!("{LIST}/603/exclude"),
            None,
        )
        .await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
        assert_eq!(answer.message(), "The Recommended Film was excluded");
        assert_eq!(
            posted(&radarr, "/api/v3/exclusions"),
            [json!({
                "tmdbId": 603,
                "movieTitle": "The Recommended Film",
                "movieYear": 1999,
            })]
        );
        assert_eq!(posts(&radarr), 1);
    })
    .await;
}

#[tokio::test]
async fn bad_ids_are_refused() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let radarr = homepage_services::radarr().await;
        let app = installed_app_with(database, &recommending(&radarr));

        for id in ["0", "000", "-1", "abc", "6.5", "1234567890123"] {
            for action in ["add", "exclude"] {
                let path = format!("{LIST}/{id}/{action}");
                let answer = call(&app, As::Admin, "POST", &path, None).await;
                assert_eq!(
                    answer.status,
                    StatusCode::UNPROCESSABLE_ENTITY,
                    "{path}: {}",
                    answer.body
                );
                assert_eq!(answer.message(), "Id was not supplied");
            }
        }
        assert!(radarr.seen().is_empty(), "{:?}", radarr.seen());
    })
    .await;
}

const FOLDERS: &str = "/homepage/radarr/root-folders";
const PROFILES: &str = "/homepage/radarr/quality-profiles";

#[tokio::test]
async fn radarr_lists_offer_folders_and_profiles() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let radarr = homepage_services::radarr().await;
        let app = installed_app_with(database, &recommending(&radarr));

        let folders = call(&app, As::Admin, "GET", FOLDERS, None).await;
        assert_eq!(folders.status, StatusCode::OK, "{}", folders.body);
        assert_eq!(
            folders.data(),
            json!([{"label": "/media", "value": "/media"}])
        );
        let profiles = call(&app, As::Admin, "GET", PROFILES, None).await;
        assert_eq!(profiles.status, StatusCode::OK, "{}", profiles.body);
        assert_eq!(
            profiles.data(),
            json!([
                {"label": "HD-1080p", "value": "1"},
                {"label": "Ultra-HD", "value": "4"},
            ])
        );
    })
    .await;
}

#[tokio::test]
async fn radarr_lists_need_co_admin() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let radarr = homepage_services::radarr().await;
        let app = installed_app_with(database, &recommending(&radarr));
        let user = seed::logged_in(database, &app, "zed", 4).await;
        for path in [FOLDERS, PROFILES] {
            let answer = call(&app, As::User(&user), "GET", path, None).await;
            assert_eq!(answer.status, StatusCode::UNAUTHORIZED, "{}", answer.body);
        }
    })
    .await;
}

#[tokio::test]
async fn radarr_lists_explain_a_missing_install() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let first = homepage_services::radarr().await;
        let second = homepage_services::radarr().await;
        let mut gone = recommending(&first);
        gone.push(("homepageRadarrRecommendationsInstall", json!(second.url())));
        let app = installed_app_with(database, &gone);
        for path in [FOLDERS, PROFILES] {
            let answer = call(&app, As::Admin, "GET", path, None).await;
            assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
            assert_eq!(answer.data(), json!([]));
            assert_eq!(
                answer.message(),
                "The install chosen for the recommendations is no longer in the Radarr settings"
            );
            assert!(!answer.body.contains("127.0.0.1"), "{}", answer.body);
        }

        // Radarr is not set up: nothing to list, and nothing to say.
        let unset = installed_app_with(database, &[("radarrURL", json!(""))]);
        for path in [FOLDERS, PROFILES] {
            let answer = call(&unset, As::Admin, "GET", path, None).await;
            assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
            assert_eq!(answer.data(), json!([]));
            assert!(answer.message().is_null(), "{}", answer.body);
        }
    })
    .await;
}
