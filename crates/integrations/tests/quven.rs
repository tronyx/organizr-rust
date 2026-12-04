//! The Quven client against stand-ins for Quven (D-228).

#![allow(
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    reason = "helper functions of a test file may panic; the lint settings only exempt test functions"
)]

use organizr_integrations::http::Outbound;
use organizr_integrations::quven::{Failure, Install};
use organizr_testkit::homepage_services::{self, QUVEN_KEY};

fn install<'a>(url: &'a str, key: &'a str) -> Install<'a> {
    Install {
        url,
        key,
        timeout: None,
        never_check_certificate: false,
    }
}

#[tokio::test]
async fn server_statistics_and_sessions_are_read_with_the_key() {
    let service = homepage_services::quven().await;
    let http = Outbound::new().expect("the client can be made");
    let url = service.url();
    let quven = install(&url, QUVEN_KEY);

    let server = quven.server(&http).await.expect("Quven answers");
    assert_eq!(
        (server.name.as_str(), server.version.as_str()),
        ("Den Server", "1.5.21")
    );
    let statistics = quven.statistics(&http).await.expect("Quven answers");
    assert_eq!(
        (statistics.movies, statistics.shows, statistics.episodes),
        (812, 64, 3120)
    );
    assert_eq!(statistics.files, 4100);
    let sessions = quven.sessions(&http).await.expect("Quven answers");
    assert_eq!(sessions.refresh_after_seconds, Some(15));
    assert_eq!(sessions.total_bitrate_kbps, Some(8000));
    assert_eq!(sessions.items.len(), 2);
    let episode = &sessions.items[0];
    assert_eq!(episode.series_title.as_deref(), Some("Harbor Lights"));
    assert_eq!(
        (episode.season_number, episode.episode_number),
        (Some(2), Some(5))
    );
    assert_eq!(episode.progress, Some(50));
    assert_eq!(episode.viewer.as_deref(), Some("Robin"));
    // An older Quven sends no playback method and no bit rate.
    let film = &sessions.items[1];
    assert_eq!(
        (film.playback_method.as_deref(), film.bitrate_kbps),
        (None, None)
    );
    assert_eq!(
        (film.viewer.as_deref(), film.device.as_deref()),
        (None, None)
    );

    let seen = service.seen();
    let paths: Vec<&str> = seen.iter().map(|request| request.path.as_str()).collect();
    assert_eq!(
        paths,
        [
            "/api/integration/v1/server",
            "/api/integration/v1/statistics",
            "/api/integration/v1/sessions",
        ]
    );
    for request in &seen {
        assert_eq!(request.method, "GET");
        assert_eq!(request.header("x-quven-key"), Some(QUVEN_KEY));
    }
}

#[tokio::test]
async fn refusals_are_named() {
    let http = Outbound::new().expect("the client can be made");

    let service = homepage_services::quven().await;
    let url = service.url();
    let wrong = install(&url, "qvn_a-wrong-key").server(&http).await;
    assert_eq!(wrong, Err(Failure::Status(401)));
    let none = install(&url, " ").server(&http).await;
    assert_eq!(none, Err(Failure::Status(401)));
    assert_eq!(service.seen()[1].header("x-quven-key"), None);

    let old = homepage_services::quven_without_integration_api().await;
    let url = old.url();
    let failure = install(&url, QUVEN_KEY)
        .server(&http)
        .await
        .expect_err("an old Quven has no such route");
    assert_eq!(failure, Failure::NoIntegrationApi);
    assert_eq!(
        failure.to_string(),
        "This Quven server has no Integration API (update Quven)"
    );

    let busy = homepage_services::quven_busy().await;
    let url = busy.url();
    let failure = install(&url, QUVEN_KEY)
        .sessions(&http)
        .await
        .expect_err("too many requests");
    assert_eq!(failure, Failure::Status(429));
}

#[tokio::test]
async fn unreachable_server_names_no_address() {
    let closed = std::net::TcpListener::bind("127.0.0.1:0").expect("a free port");
    let url = format!("http://{}", closed.local_addr().expect("an address"));
    drop(closed);
    let http = Outbound::new().expect("the client can be made");

    let failure = install(&url, QUVEN_KEY)
        .server(&http)
        .await
        .expect_err("nothing answers");
    let text = failure.to_string();
    assert!(text.starts_with("Could not reach Quven"), "{text}");
    assert!(!text.contains("127.0.0.1"), "{text}");
    assert!(!text.contains(QUVEN_KEY), "{text}");
}
