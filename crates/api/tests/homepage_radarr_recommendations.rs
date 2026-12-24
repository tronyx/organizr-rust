//! The Radarr Recommendations item of the homepage, against a stand-in for Radarr.

#![allow(
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    reason = "helper functions of a test file may panic; the lint settings only exempt test functions"
)]

use axum::Router;
use organizr_testkit::engines::on_each_engine;
use organizr_testkit::homepage_services::{self, ARR_KEY};
use organizr_testkit::http::{As, call};
use organizr_testkit::services::StandIn;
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
