//! The Shelfmark client against stand-ins for Shelfmark (D-227).

#![allow(
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    reason = "helper functions of a test file may panic; the lint settings only exempt test functions"
)]

use organizr_integrations::http::Outbound;
use organizr_integrations::shelfmark::{Failure, Install};
use organizr_testkit::homepage_services::{self, SHELFMARK_KEY};

fn install<'a>(url: &'a str, key: &'a str) -> Install<'a> {
    Install {
        url,
        key,
        timeout: None,
        never_check_certificate: false,
    }
}

#[tokio::test]
async fn activity_is_read_with_the_admin_key() {
    let service = homepage_services::shelfmark().await;
    let http = Outbound::new().expect("the client can be made");
    let url = service.url();

    let activity = install(&url, SHELFMARK_KEY)
        .activity(&http)
        .await
        .expect("Shelfmark answers");

    let titles: Vec<&str> = activity
        .downloads
        .iter()
        .map(|download| download.title.as_str())
        .collect();
    // The newest first.
    assert_eq!(titles, ["Dune", "Middlemarch", "Ulysses", "Emma"]);
    let dune = &activity.downloads[0];
    assert_eq!(dune.status, "Downloading from [link]");
    assert_eq!(dune.progress, 47);
    assert_eq!(dune.size, "2.4 MB");
    assert_eq!(dune.source, "Libgen");
    let emma = &activity.downloads[3];
    assert_eq!((emma.state.as_str(), emma.progress), ("complete", 100));
    assert_eq!(emma.size, "845.0 kB");
    assert_eq!(activity.requests.len(), 3);
    // Two downloads wait or run, and one failed: three are active.
    assert_eq!(activity.badge, 3);

    let seen = service.seen();
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].method, "GET");
    assert_eq!(seen[0].path, "/api/activity/snapshot");
    assert_eq!(seen[0].header("x-api-key"), Some(SHELFMARK_KEY));
}

#[tokio::test]
async fn empty_key_sends_no_header() {
    let service = homepage_services::shelfmark_without_auth().await;
    let http = Outbound::new().expect("the client can be made");
    let url = service.url();

    let activity = install(&url, " ").activity(&http).await;
    assert!(activity.is_ok(), "{activity:?}");
    assert_eq!(service.seen()[0].header("x-api-key"), None);
}

#[tokio::test]
async fn refusals_are_named() {
    let http = Outbound::new().expect("the client can be made");

    let service = homepage_services::shelfmark().await;
    let url = service.url();
    let wrong = install(&url, "a-wrong-key").snapshot(&http).await;
    assert_eq!(wrong, Err(Failure::Status(401)));
    let none = install(&url, "").snapshot(&http).await;
    assert_eq!(none, Err(Failure::Status(401)));

    let service = homepage_services::shelfmark_without_admin_user().await;
    let url = service.url();
    let refused = install(&url, SHELFMARK_KEY).snapshot(&http).await;
    assert_eq!(refused, Err(Failure::Status(403)));

    // An address where something else answers.
    let other = homepage_services::shelfmark_without_auth().await;
    let elsewhere = format!("{}/not-shelfmark", other.url());
    let missing = install(&elsewhere, "").snapshot(&http).await;
    assert_eq!(missing, Err(Failure::Status(404)));
}

#[tokio::test]
async fn unreachable_install_names_no_address() {
    let closed = std::net::TcpListener::bind("127.0.0.1:0").expect("a free port");
    let url = format!("http://{}", closed.local_addr().expect("an address"));
    drop(closed);
    let http = Outbound::new().expect("the client can be made");

    let failure = install(&url, SHELFMARK_KEY)
        .snapshot(&http)
        .await
        .expect_err("nothing answers");
    let text = failure.to_string();
    assert!(text.starts_with("Could not reach Shelfmark"), "{text}");
    assert!(!text.contains("127.0.0.1"), "{text}");
    assert!(!text.contains(SHELFMARK_KEY), "{text}");
}
