//! The recommendations of Radarr, and the films that are added to it or excluded
//! from its lists, against a stand-in for Radarr.

#![allow(
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    reason = "helper functions of a test file may panic; the lint settings only exempt test functions"
)]

use axum::http::{StatusCode, header};
use axum::routing::{get, post};
use axum::{Json, Router};
use organizr_integrations::arr::{ArrError, Install, Kind};
use organizr_integrations::http::Outbound;
use organizr_testkit::homepage_services::{self, ARR_KEY};
use organizr_testkit::services::StandIn;
use serde_json::json;

fn install(url: &str) -> Install<'_> {
    Install {
        kind: Kind::Radarr,
        url,
        key: ARR_KEY,
        timeout: None,
        never_check_certificate: false,
    }
}

fn outbound() -> Outbound {
    Outbound::new().expect("the client can be made")
}

#[tokio::test]
async fn recommendations_leave_out_owned_and_excluded_films() {
    let service = homepage_services::radarr().await;
    let url = service.url();

    let films = install(&url)
        .recommendations(&outbound())
        .await
        .expect("Radarr answers");

    let ids: Vec<u64> = films.iter().map(|film| film.tmdb_id).collect();
    assert_eq!(ids, [603, 604]);

    let full = &films[0];
    assert_eq!(
        (full.title.as_str(), full.year, full.runtime),
        ("The Recommended Film", 1999, 136)
    );
    // The rating of The Movie Database counts before the one of the Internet Movie
    // Database.
    assert!((full.rating - 7.2).abs() < f64::EPSILON);
    assert_eq!(full.genres, ["Action", "Science Fiction"]);
    assert_eq!(full.overview, "A film that Radarr recommends.");
    assert_eq!(
        full.poster.as_deref(),
        Some("https://art.example.net/recommended-poster.jpg")
    );

    let bare = &films[1];
    assert_eq!(bare.title, "The Bare Film");
    assert_eq!(bare.genres, Vec::<String>::new());
    assert_eq!(bare.runtime, 0);
    assert!(bare.rating.abs() < f64::EPSILON);
    assert_eq!(bare.poster, None);
}

#[tokio::test]
async fn the_request_asks_for_recommendations() {
    let service = homepage_services::radarr().await;
    let url = service.url();

    install(&url)
        .recommendations(&outbound())
        .await
        .expect("Radarr answers");

    let seen = service.seen();
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].method, "GET");
    assert_eq!(
        seen[0].path,
        "/api/v3/importlist/movie?includeRecommendations=true"
    );
    assert_eq!(seen[0].header("x-api-key"), Some(ARR_KEY));
}

#[tokio::test]
async fn lookup_gives_the_film_of_the_id() {
    let service = homepage_services::radarr().await;
    let url = service.url();

    let film = install(&url)
        .lookup_tmdb(&outbound(), 603)
        .await
        .expect("Radarr answers");

    assert_eq!(film["tmdbId"], json!(603));
    assert_eq!(film["title"], json!("The Recommended Film"));
    assert_eq!(
        service.seen()[0].path,
        "/api/v3/movie/lookup/tmdb?tmdbId=603"
    );
}

#[tokio::test]
async fn add_posts_the_movie() {
    let service = homepage_services::radarr().await;
    let url = service.url();
    let movie = json!({
        "tmdbId": 603,
        "title": "The Recommended Film",
        "year": 1999,
        "qualityProfileId": 1,
        "rootFolderPath": "/media",
        "monitored": true,
        "addOptions": {"searchForMovie": true},
    });

    install(&url)
        .add_movie(&outbound(), movie.clone())
        .await
        .expect("Radarr adds the film");

    let seen = service.seen();
    assert_eq!(seen.len(), 1);
    assert_eq!(
        (seen[0].method.as_str(), seen[0].path.as_str()),
        ("POST", "/api/v3/movie")
    );
    assert_eq!(seen[0].header("x-api-key"), Some(ARR_KEY));
    assert_eq!(seen[0].json(), movie);
}

#[tokio::test]
async fn refused_add_gives_radarrs_message() {
    let service = homepage_services::radarr().await;
    let url = service.url();

    let error = install(&url)
        .add_movie(
            &outbound(),
            json!({"tmdbId": 604, "title": "The Bare Film"}),
        )
        .await
        .expect_err("Radarr has the film");

    match &error {
        ArrError::Refused(status, message) => {
            assert_eq!(
                (*status, message.as_str()),
                (400, "This movie has already been added")
            );
        }
        other => panic!("the error is {other:?}"),
    }
    // The text of the error names no address.
    assert!(!error.to_string().contains("127.0.0.1"));
}

#[tokio::test]
async fn exclusion_posts_title_and_year() {
    let service = homepage_services::radarr().await;
    let url = service.url();

    install(&url)
        .add_exclusion(&outbound(), 603, "The Recommended Film", 1999)
        .await
        .expect("Radarr excludes the film");

    let seen = service.seen();
    assert_eq!(seen.len(), 1);
    assert_eq!(
        (seen[0].method.as_str(), seen[0].path.as_str()),
        ("POST", "/api/v3/exclusions")
    );
    assert_eq!(seen[0].header("x-api-key"), Some(ARR_KEY));
    assert_eq!(
        seen[0].json(),
        json!({"tmdbId": 603, "movieTitle": "The Recommended Film", "movieYear": 1999})
    );
}

#[tokio::test]
async fn root_folders_and_profiles_are_listed() {
    let service = homepage_services::radarr().await;
    let url = service.url();
    let (radarr, http) = (install(&url), outbound());

    let folders = radarr.root_folders(&http).await.expect("Radarr answers");
    assert_eq!(folders, ["/media"]);

    let profiles = radarr
        .quality_profiles(&http)
        .await
        .expect("Radarr answers");
    assert_eq!(
        profiles,
        [(1, "HD-1080p".to_owned()), (4, "Ultra-HD".to_owned())]
    );
}

#[tokio::test]
async fn redirected_add_is_refused_and_not_followed() {
    // A proxy that sends every request to another address. A client that follows it
    // asks the new address with GET and without the film, and gets a list of films.
    let service = StandIn::start(
        Router::new()
            .route(
                "/api/v3/movie",
                post(|| async {
                    (
                        StatusCode::MOVED_PERMANENTLY,
                        [(header::LOCATION, "/api/v3/moved")],
                    )
                }),
            )
            .route("/api/v3/moved", get(|| async { Json(json!([])) })),
    )
    .await;
    let url = service.url();

    let error = install(&url)
        .add_movie(&outbound(), json!({"tmdbId": 603}))
        .await
        .expect_err("a redirect adds no film");

    assert!(
        matches!(&error, ArrError::Refused(301, text) if text.is_empty()),
        "the error is {error:?}"
    );
    let paths: Vec<String> = service.seen().into_iter().map(|seen| seen.path).collect();
    assert_eq!(paths, ["/api/v3/movie"]);
}
