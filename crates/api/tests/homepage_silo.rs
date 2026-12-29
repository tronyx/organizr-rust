//! Silo on the homepage, against a stand-in for the server (D-229).

#![allow(
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    reason = "helper functions of a test file may panic; the lint settings only exempt test functions"
)]

use axum::Router;
use axum::http::StatusCode;
use axum::routing::{get, post};
use organizr_testkit::engines::on_each_engine;
use organizr_testkit::homepage_services::{self, SILO_KEY, SILO_PROFILE};
use organizr_testkit::http::{As, call};
use organizr_testkit::services::StandIn;
use organizr_testkit::{installed_app_in, installed_app_with, seed};
use serde_json::{Value, json};

/// The settings of a server that shows both items to users, with other values for some.
fn settings(url: &str, more: &[(&'static str, Value)]) -> Vec<(&'static str, Value)> {
    let mut settings = vec![
        ("homepageSiloEnabled", json!(true)),
        ("homepageSiloAuth", json!("4")),
        ("homepageSiloStreams", json!(true)),
        ("homepageSiloStreamsAuth", json!("4")),
        ("homepageSiloRecent", json!(true)),
        ("homepageSiloRecentAuth", json!("4")),
        ("siloURL", json!(url)),
        ("siloToken", json!(SILO_KEY)),
        (
            "homepageSiloLink",
            json!("https://silo.example.com/item/{id}"),
        ),
    ];
    for (key, value) in more {
        settings.retain(|(known, _)| known != key);
        settings.push((key, value.clone()));
    }
    settings
}

fn titles(items: &Value) -> Vec<String> {
    items
        .as_array()
        .expect("a list of items")
        .iter()
        .map(|item| item["title"].as_str().unwrap_or("?").to_owned())
        .collect()
}

#[tokio::test]
async fn streams_show_what_plays_and_who_only_to_callers_with_the_level() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let server = homepage_services::silo().await;
        let app = installed_app_with(
            database,
            &settings(&server.url(), &[("homepageShowStreamNames", json!(true))]),
        );
        let user = seed::logged_in(database, &app, "zedsilo", 4).await;

        let all = call(&app, As::Admin, "GET", "/homepage/silo/streams", None).await;
        assert_eq!(all.status, StatusCode::OK, "{}", all.body);
        let data = all.data();
        // The book that is read is left out.
        assert_eq!(titles(&data["content"]), ["The Show", "Heat"]);
        let episode = &data["content"][0];
        assert_eq!(episode["nowPlayingTitle"], "The Show - The One");
        assert_eq!(episode["nowPlayingBottom"], "S2 · E3");
        assert_eq!(episode["user"], "robin");
        assert_eq!(episode["userAddress"], "192.0.2.50");
        assert_eq!(episode["state"], "pause");
        assert_eq!(episode["watched"], 25);
        assert_eq!(episode["bandwidth"], 4000);
        assert_eq!(episode["address"], "https://silo.example.com/item/episode-1");
        assert_eq!(
            episode["imageURL"],
            "api/v2/homepage/image?source=silo&type=Primary&img=episode-1&height=600&width=400&key=episode-1-list"
        );
        let film = &data["content"][1];
        assert_eq!(film["state"], "play");
        assert_eq!(film["bandwidthType"], "lan");

        // The key goes as a bearer token, and not in the address.
        let seen = &server.seen()[0];
        assert_eq!(seen.path, "/api/v2/admin/sessions?limit=200");
        assert_eq!(
            seen.header("authorization"),
            Some(format!("Bearer {SILO_KEY}").as_str())
        );

        // The names and the addresses are for Admins and Co-Admins.
        let some = call(&app, As::User(&user), "GET", "/homepage/silo/streams", None).await;
        assert_eq!(some.status, StatusCode::OK, "{}", some.body);
        assert_eq!(some.data()["content"][0]["user"], "");
        assert_eq!(some.data()["content"][0]["userAddress"], "x.x.x.x");

        let guest = call(&app, As::Guest, "GET", "/homepage/silo/streams", None).await;
        assert_eq!(guest.status, StatusCode::UNAUTHORIZED);
        assert_eq!(
            call(&app, As::User(&user), "GET", "/homepage/items", None)
                .await
                .data(),
            json!([
                {"key": "homepageOrdersilonowplaying", "kind": "silostreams", "id": ""},
                {"key": "homepageOrdersilorecent", "kind": "silorecent", "id": ""},
            ])
        );
    })
    .await;
}

#[tokio::test]
async fn recent_items_are_those_of_the_primary_profile() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let server = homepage_services::silo().await;
        let app = installed_app_with(
            database,
            &settings(&server.url(), &[("homepageRecentLimit", json!("10"))]),
        );

        let answer = call(&app, As::Admin, "GET", "/homepage/silo/recent", None).await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
        let data = answer.data();
        // The file that Silo could not identify is left out. An episode shows as its series,
        // or with its own title when Silo doesn't name the series.
        assert_eq!(
            titles(&data["content"]),
            ["Heat", "The Show", "The Unknown", "The Show"]
        );
        let episode = &data["content"][1];
        assert_eq!(episode["nowPlayingTitle"], "The Show - The One");
        assert_eq!(episode["nowPlayingBottom"], "S2 · E3");
        assert_eq!(data["content"][0]["nowPlayingBottom"], 1995);
        assert_eq!(
            data["content"][0]["metadata"]["genres"],
            json!(["Crime", "Drama"])
        );

        let seen = server.seen();
        assert_eq!(seen[0].path, "/api/v2/profiles");
        // Without the profile and its libraries, Silo could also list what is hidden from it.
        assert_eq!(seen[1].path, "/api/v2/user/libraries");
        assert_eq!(seen[1].header("x-profile-id"), Some(SILO_PROFILE));
        assert_eq!(seen[2].path, "/api/v2/admin/sections/preview");
        assert_eq!(seen[2].header("x-profile-id"), Some(SILO_PROFILE));
        assert_eq!(
            serde_json::from_str::<Value>(&seen[2].body).expect("JSON"),
            json!({
                "section_type": "recently_added",
                "config": {"media_scope": "video"},
                "library_ids": ["1", "4"],
                "item_limit": 50,
            })
        );
        assert_eq!(
            seen[3].path,
            "/api/v2/admin/catalog/items?content_ids=episode-1&content_ids=episode-2&limit=2"
        );

        // The limit counts for what is shown.
        let app = installed_app_with(
            database,
            &settings(&server.url(), &[("homepageRecentLimit", json!("2"))]),
        );
        let answer = call(&app, As::Admin, "GET", "/homepage/silo/recent", None).await;
        assert_eq!(titles(&answer.data()["content"]), ["Heat", "The Show"]);
    })
    .await;
}

#[tokio::test]
async fn recent_items_stay_when_silo_cannot_name_the_episodes() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let item = |id: &str, kind: &str, title: &str| json!({"content_id": id, "type": kind, "title": title, "status": "matched"});
        let row = json!({"items": [
            item("episode-1", "episode", "The One"),
            item("movie-1", "movie", "Heat"),
        ]});
        let profiles = json!({"items": [{"id": SILO_PROFILE, "is_primary": true}]});
        let server = StandIn::start(
            Router::new()
                .route(
                    "/api/v2/profiles",
                    get(async move || axum::Json(profiles.clone())),
                )
                .route(
                    "/api/v2/user/libraries",
                    get(async || axum::Json(json!({"items": [{"id": "1"}]}))),
                )
                .route(
                    "/api/v2/admin/sections/preview",
                    post(async move || axum::Json(row.clone())),
                )
                .route(
                    "/api/v2/admin/catalog/items",
                    get(async || StatusCode::INTERNAL_SERVER_ERROR),
                ),
        )
        .await;
        let app = installed_app_with(database, &settings(&server.url(), &[]));

        let answer = call(&app, As::Admin, "GET", "/homepage/silo/recent", None).await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
        assert_eq!(titles(&answer.data()["content"]), ["The One", "Heat"]);
        // The names were asked for.
        assert!(
            server
                .seen()
                .iter()
                .any(|seen| seen.path.starts_with("/api/v2/admin/catalog/items?"))
        );
    })
    .await;
}

#[tokio::test]
async fn a_profile_without_libraries_sees_no_recent_items() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let profiles = json!({"items": [{"id": SILO_PROFILE, "is_primary": true}]});
        let server = StandIn::start(
            Router::new()
                .route(
                    "/api/v2/profiles",
                    get(async move || axum::Json(profiles.clone())),
                )
                .route(
                    "/api/v2/user/libraries",
                    get(async || axum::Json(json!({"items": []}))),
                ),
        )
        .await;
        let app = installed_app_with(database, &settings(&server.url(), &[]));

        let answer = call(&app, As::Admin, "GET", "/homepage/silo/recent", None).await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
        assert_eq!(answer.data()["content"], json!([]));
        // Silo would take an empty list of libraries for all of them, so it isn't asked.
        assert_eq!(server.seen().len(), 2);
    })
    .await;
}

#[tokio::test]
async fn details_name_an_item_by_its_id_only() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let server = homepage_services::silo().await;
        let app = installed_app_with(database, &settings(&server.url(), &[]));

        let found = call(
            &app,
            As::Admin,
            "POST",
            "/homepage/silo/metadata",
            Some(json!({"key": "movie:heat-1995"})),
        )
        .await;
        assert_eq!(found.status, StatusCode::OK, "{}", found.body);
        let film = &found.data()["content"][0];
        assert_eq!(film["title"], "Heat");
        assert_eq!(film["metadata"]["tagline"], "A Los Angeles crime saga");
        // Only the actors with a role are shown.
        assert_eq!(
            film["metadata"]["actors"],
            json!([{"name": "An Actor", "role": "The Thief", "thumb": ""}])
        );

        for key in ["../admin/users", "a/b", ""] {
            let refused = call(
                &app,
                As::Admin,
                "POST",
                "/homepage/silo/metadata",
                Some(json!({ "key": key })),
            )
            .await;
            assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY, "{key}");
        }
        // The refused keys reached no path of the server.
        assert!(
            server
                .seen()
                .iter()
                .all(|seen| !seen.path.contains("admin/users"))
        );
    })
    .await;
}

#[tokio::test]
async fn details_and_pictures_need_the_level_of_the_item() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let server = homepage_services::silo().await;
        // Only Co-Admins and Admins may see the item.
        let app = installed_app_with(
            database,
            &settings(&server.url(), &[("homepageSiloAuth", json!("1"))]),
        );
        let user = seed::logged_in(database, &app, "zedsilo", 4).await;

        let details = call(
            &app,
            As::User(&user),
            "POST",
            "/homepage/silo/metadata",
            Some(json!({"key": "movie:heat-1995"})),
        )
        .await;
        assert_ne!(details.status, StatusCode::OK, "{}", details.body);
        let poster = "/homepage/image?source=silo&type=Primary&img=movie%3Aheat-1995&height=600&width=400&key=movie%3Aheat-1995-list";
        let picture = call(&app, As::User(&user), "GET", poster, None).await;
        assert_ne!(picture.status, StatusCode::OK);
        // Silo was not asked.
        assert_eq!(server.seen().len(), 0);
    })
    .await;
}

#[tokio::test]
async fn pictures_come_through_a_fresh_signed_path_and_stay_in_the_cache() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let server = homepage_services::silo().await;
        let folder = tempfile::tempdir().expect("a folder for the pictures");
        let app = installed_app_in(database, folder.path());
        let saved = call(
            &app,
            As::Admin,
            "PUT",
            "/config",
            Some(json!({
                "homepageSiloEnabled": true,
                "homepageSiloAuth": 4,
                "siloURL": server.url(),
                "siloToken": SILO_KEY,
            })),
        )
        .await;
        assert_eq!(saved.status, StatusCode::OK, "{}", saved.body);

        let poster = "/homepage/image?source=silo&type=Primary&img=movie%3Aheat-1995&height=600&width=400&key=movie%3Aheat-1995-list";
        let first = call(&app, As::Admin, "GET", poster, None).await;
        assert_eq!(first.status, StatusCode::OK, "{}", first.body);
        // The body is read as text, so only the end of the JPEG header is compared.
        assert!(first.body.ends_with("JFIF"), "{}", first.body);
        // The regular catalog names the poster at TMDB; the administrator's catalog names
        // a path on Silo, which is the one fetched.
        let paths: Vec<String> = server.seen().into_iter().map(|seen| seen.path).collect();
        assert_eq!(
            paths,
            [
                "/api/v2/profiles",
                "/api/v2/catalog/items/movie:heat-1995?poster_width=400&backdrop_width=400",
                "/api/v2/admin/catalog/items?content_ids=movie%3Aheat-1995&limit=1",
                "/api/v2/item-posters/movie:heat-1995?sig=made-up&exp=1",
            ]
        );
        // The signed path carries no key. The catalog requests do.
        let seen = server.seen();
        assert_eq!(seen[3].header("authorization"), None);
        assert_eq!(
            seen[2].header("authorization"),
            Some("Bearer sa_made-up-silo-key")
        );

        // The second time the picture comes from the cache.
        assert_eq!(pictures_in(folder.path()), 1);
        let again = call(&app, As::Admin, "GET", poster, None).await;
        assert_eq!(again.status, StatusCode::OK);
        assert_eq!(server.seen().len(), 4);

        // Independent servers can use the same content id. A server change must miss.
        let other = homepage_services::silo().await;
        let changed = call(&app, As::Admin, "PUT", "/config", Some(json!({"siloURL": other.url()}))).await;
        assert_eq!(changed.status, StatusCode::OK);
        assert_eq!(call(&app, As::Admin, "GET", poster, None).await.status, StatusCode::OK);
        assert_eq!(other.seen().len(), 4);
        assert_eq!(pictures_in(folder.path()), 2);
        let server = other;

        // The administrator's catalog lists these films. The primary profile returns
        // 404 for one and details for a different film for the other.
        for id in ["secret", "wrong-details"] {
            let hidden = format!(
                "/homepage/image?source=silo&type=Primary&img=movie%3A{id}&height=600&width=400&key=movie%3A{id}-list"
            );
            let refused = call(&app, As::Admin, "GET", &hidden, None).await;
            assert_eq!(refused.status, StatusCode::NOT_FOUND, "{id}");
            let asked: Vec<String> = server.seen().into_iter().map(|seen| seen.path).collect();
            assert!(
                asked.iter()
                    .any(|path| path.contains(&format!("/api/v2/catalog/items/movie:{id}"))),
                "{asked:?}"
            );
            assert!(
                asked.iter().all(|path| !path.contains(&format!("item-posters/movie:{id}"))
                    && !path.contains(&format!("content_ids=movie%3A{id}"))),
                "{asked:?}"
            );
        }

        // A type that Silo has no picture for, and an id with a slash, name no picture.
        for odd in [
            "/homepage/image?source=silo&type=Thumb&img=movie%3Aheat-1995&height=6&width=4&key=x-list",
            "/homepage/image?source=silo&type=Primary&img=a%2Fb&height=6&width=4&key=x-list",
        ] {
            let answer = call(&app, As::Admin, "GET", odd, None).await;
            assert_eq!(answer.status, StatusCode::NOT_FOUND, "{odd}");
        }
    })
    .await;
}

/// How many pictures the folder holds, in any folder below it.
fn pictures_in(folder: &std::path::Path) -> usize {
    std::fs::read_dir(folder).map_or(0, |entries| {
        entries
            .flatten()
            .map(|entry| {
                let path = entry.path();
                if path.is_dir() {
                    pictures_in(&path)
                } else {
                    usize::from(path.extension().is_some_and(|ending| ending == "jpg"))
                }
            })
            .sum()
    })
}

#[tokio::test]
async fn a_wide_picture_that_silo_has_not_stored_shows_the_poster_for_an_hour_from_memory() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let server = homepage_services::silo().await;
        let folder = tempfile::tempdir().expect("a folder for the pictures");
        let app = installed_app_in(database, folder.path());
        let saved = call(
            &app,
            As::Admin,
            "PUT",
            "/config",
            Some(json!({
                "homepageSiloEnabled": true,
                "homepageSiloAuth": 4,
                "siloURL": server.url(),
                "siloToken": SILO_KEY,
            })),
        )
        .await;
        assert_eq!(saved.status, StatusCode::OK, "{}", saved.body);

        // The wide picture is still at its provider, which Organizr does not fetch, so the
        // poster on Silo stands in for it.
        let wide = "/homepage/image?source=silo&type=Backdrop&img=movie%3Aheat-1995&height=675&width=1200&key=movie%3Aheat-1995-np";
        let first = call(&app, As::Admin, "GET", wide, None).await;
        assert_eq!(first.status, StatusCode::OK, "{}", first.body);
        assert!(first.body.ends_with("JFIF"), "{}", first.body);
        let paths: Vec<String> = server.seen().into_iter().map(|seen| seen.path).collect();
        assert!(paths.iter().all(|path| !path.contains("example.com")));
        assert_eq!(
            paths.last().map(String::as_str),
            Some("/api/v2/item-posters/movie:heat-1995?sig=made-up&exp=1")
        );

        // The poster is not kept in the cache as the wide picture, so the wide picture
        // shows once Silo has stored it. For an hour it comes from memory, so each
        // homepage does not ask Silo again.
        assert_eq!(pictures_in(folder.path()), 0);
        let fetched = server.seen().len();
        let again = call(&app, As::Admin, "GET", wide, None).await;
        assert_eq!(again.status, StatusCode::OK);
        assert!(again.body.ends_with("JFIF"), "{}", again.body);
        assert_eq!(server.seen().len(), fetched);

        // A `$` in the key asks Silo anew.
        let anew = wide.replace("-np", "-np$1");
        let asked = call(&app, As::Admin, "GET", &anew, None).await;
        assert_eq!(asked.status, StatusCode::OK);
        assert!(server.seen().len() > fetched);
    })
    .await;
}

#[tokio::test]
async fn connection_test_reads_the_build_with_an_administrator_key() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let server = homepage_services::silo().await;
        let app = installed_app_with(database, &settings(&server.url(), &[]));
        let answer = call(&app, As::Admin, "POST", "/test/silo", None).await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
        assert_eq!(answer.message(), json!("Connected to Silo 1.0.0-beta.3"));

        let wrong = installed_app_with(
            database,
            &settings(&server.url(), &[("siloToken", json!("sa_wrong"))]),
        );
        let refused = call(&wrong, As::Admin, "POST", "/test/silo", None).await;
        assert_eq!(refused.status, StatusCode::INTERNAL_SERVER_ERROR);
        assert!(
            refused
                .message()
                .as_str()
                .is_some_and(|text| text.contains("administrator")),
            "{}",
            refused.body
        );
    })
    .await;
}

#[tokio::test]
async fn connection_test_fails_for_an_address_that_is_not_silo() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        // A proxy that answers every path with its own page.
        let page = organizr_testkit::services::StandIn::start(
            Router::new()
                .fallback(|| async { axum::response::Html("<html><body>Welcome</body></html>") }),
        )
        .await;
        let app = installed_app_with(
            database,
            &[
                ("homepageSiloEnabled", json!(true)),
                ("siloURL", json!(page.url())),
                ("siloToken", json!(SILO_KEY)),
            ],
        );
        let answer = call(&app, As::Admin, "POST", "/test/silo", None).await;
        assert_eq!(
            answer.status,
            StatusCode::INTERNAL_SERVER_ERROR,
            "{}",
            answer.body
        );
        assert_eq!(
            answer.message(),
            json!("Silo Connection Error: the address answered, but not as Silo")
        );
    })
    .await;
}

#[tokio::test]
async fn offline_artwork_uses_only_the_last_profile_for_this_key() {
    use organizr_api::silo_memo::PROFILE_TIME;
    use organizr_testkit::{installed_settings, state_with};
    use std::time::Instant;

    on_each_engine(async |database| {
        seed::installed(database).await;
        let server = homepage_services::silo().await;
        let url = server.url();
        let folder = tempfile::tempdir().expect("cache");
        let state = state_with(database, installed_settings(&settings(&url, &[])))
            .with_picture_cache(folder.path().to_owned());
        let app = organizr_api::router(state.clone()).expect("routes");
        let poster = "/homepage/image?source=silo&type=Primary&img=movie%3Aheat-1995&height=600&width=400&key=movie%3Aheat-1995-list";
        assert_eq!(call(&app, As::Admin, "GET", poster, None).await.status, StatusCode::OK);
        drop(server);
        let which = format!("{url}\n{SILO_KEY}");
        let expired = Instant::now().checked_sub(PROFILE_TIME).expect("five minutes ago");
        state.silo_memo().keep_profile(&which, SILO_PROFILE, expired);
        assert_eq!(call(&app, As::Admin, "GET", poster, None).await.status, StatusCode::OK);
        assert_eq!(call(&app, As::Admin, "GET", &format!("{poster}$new"), None).await.status, StatusCode::NOT_FOUND);
        state.silo_memo().keep_profile(&which, "another", expired);
        assert_eq!(call(&app, As::Admin, "GET", poster, None).await.status, StatusCode::NOT_FOUND);
    }).await;
}
