//! The lists of the libraries that the settings forms offer (issue #7, D-221): the
//! libraries of the Plex server for the homepage and for the invites, from plex.tv as in
//! PHP, and the libraries of Tautulli.

#![allow(
    clippy::expect_used,
    clippy::indexing_slicing,
    reason = "a test reads the answers it knows, and its helpers may panic"
)]

use axum::Router;
use axum::http::StatusCode;
use organizr_api::router;
use organizr_db::Database;
use organizr_testkit::engines::on_each_engine;
use organizr_testkit::homepage_services::{self, TAUTULLI_KEY};
use organizr_testkit::http::{As, call};
use organizr_testkit::services::{self, OWNER_TOKEN, SERVER_ID, StandIn};
use organizr_testkit::{NO_LOGIN_LIMIT, installed_app_with, installed_settings, seed, state_with};
use serde_json::{Value, json};

fn plex_app(database: &Database, plex: &StandIn, more: &[(&'static str, Value)]) -> Router {
    let mut settings = vec![
        ("plexToken", json!(OWNER_TOKEN)),
        ("plexID", json!(SERVER_ID)),
        ("loginAttempts", json!(NO_LOGIN_LIMIT)),
    ];
    settings.extend(more.iter().cloned());
    let state = state_with(database, installed_settings(&settings)).with_plex_tv(&plex.url());
    router(state).expect("the route table is valid")
}

/// The homepage stores the key of a library, which the server names its items by; the
/// invites store its id at plex.tv, which a share names. As in PHP.
#[tokio::test]
async fn plex_libraries_come_by_key_for_the_homepage_and_by_id_for_the_invites() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let plex = services::plex_tv().await;
        let app = plex_app(database, &plex, &[]);
        let user = seed::logged_in(database, &app, "uma", 4).await;
        let co_admin = seed::logged_in(database, &app, "cora", 1).await;

        let homepage = call(
            &app,
            As::User(&co_admin),
            "GET",
            "/homepage/plex/libraries",
            None,
        )
        .await;
        assert_eq!(homepage.status, StatusCode::OK, "{}", homepage.body);
        assert_eq!(
            homepage.data(),
            json!([
                {"label": "Films", "value": "1"},
                {"label": "Shows", "value": "2"},
                {"label": "Music", "value": "3"},
                {"label": "Photos", "value": "4"},
            ])
        );
        let invites = call(
            &app,
            As::Admin,
            "GET",
            "/plugins/invites/plex/libraries",
            None,
        )
        .await;
        assert_eq!(invites.status, StatusCode::OK, "{}", invites.body);
        assert_eq!(
            invites.data(),
            json!([
                {"label": "Films", "value": "7001"},
                {"label": "Shows", "value": "7002"},
                {"label": "Music", "value": "7003"},
                {"label": "Photos", "value": "7004"},
            ])
        );
        assert!(!homepage.body.contains(OWNER_TOKEN));

        for path in [
            "/homepage/plex/libraries",
            "/plugins/invites/plex/libraries",
        ] {
            for who in [As::Guest, As::User(&user)] {
                let refused = call(&app, who, "GET", path, None).await;
                assert_eq!(refused.status, StatusCode::UNAUTHORIZED, "{path}");
            }
        }
    })
    .await;
}

/// A list that cannot be read is empty, and its message says why; a Plex that is not set
/// up gives an empty list without a message.
#[tokio::test]
async fn plex_list_says_why_it_is_empty() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let plex = services::plex_tv().await;
        let cases = [
            (vec![("plexToken", json!(""))], Value::Null),
            (
                vec![("plexToken", json!("a-token-that-plex-does-not-know"))],
                json!("plex.tv refused the Plex token"),
            ),
            (
                vec![("plexID", json!("a-server-that-is-not-there"))],
                json!("plex.tv does not know the Plex Machine ID of the settings"),
            ),
        ];
        for (more, message) in cases {
            let app = plex_app(database, &plex, &more);
            for path in [
                "/homepage/plex/libraries",
                "/plugins/invites/plex/libraries",
            ] {
                let answer = call(&app, As::Admin, "GET", path, None).await;
                assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
                assert_eq!(answer.data(), json!([]), "{path}");
                assert_eq!(answer.message(), message, "{path}");
            }
        }
    })
    .await;
}

#[tokio::test]
async fn tautulli_libraries_come_by_their_section_id() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let service = homepage_services::tautulli_statistics().await;
        let app = installed_app_with(
            database,
            &[
                ("tautulliURL", json!(service.url())),
                ("tautulliApikey", json!(TAUTULLI_KEY)),
                ("loginAttempts", json!(NO_LOGIN_LIMIT)),
            ],
        );
        let user = seed::logged_in(database, &app, "uma", 4).await;

        let answer = call(&app, As::Admin, "GET", "/homepage/tautulli/libraries", None).await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
        assert_eq!(
            answer.data(),
            json!([
                {"label": "Films", "value": "1"},
                {"label": "Shows", "value": "2"},
                {"label": "Films for children", "value": "3"},
            ])
        );
        let refused = call(
            &app,
            As::User(&user),
            "GET",
            "/homepage/tautulli/libraries",
            None,
        )
        .await;
        assert_eq!(refused.status, StatusCode::UNAUTHORIZED);

        let wrong = installed_app_with(
            database,
            &[
                ("tautulliURL", json!(service.url())),
                ("tautulliApikey", json!("a-wrong-key")),
            ],
        );
        let answer = call(
            &wrong,
            As::Admin,
            "GET",
            "/homepage/tautulli/libraries",
            None,
        )
        .await;
        assert_eq!(answer.data(), json!([]));
        assert_eq!(
            answer.message(),
            json!("Tautulli refused the request. Check the API key")
        );
        assert!(!answer.body.contains("a-wrong-key"));
    })
    .await;
}
