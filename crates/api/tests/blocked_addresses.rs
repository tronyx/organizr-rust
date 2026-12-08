//! The list of blocked addresses, `blacklisted`, and the page that a blocked address gets
//! (D-239).

#![allow(
    clippy::expect_used,
    reason = "helper functions of a test file may panic; the lint settings only exempt test functions"
)]

use std::net::SocketAddr;

use axum::Router;
use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{Request, StatusCode, header};
use axum::middleware::from_fn_with_state;
use organizr_api::blocked::refuse_blocked;
use organizr_api::client::TrustedProxies;
use organizr_api::router;
use organizr_testkit::engines::on_each_engine;
use organizr_testkit::http::{Answer, send};
use organizr_testkit::{installed_settings, seed, state_with};
use serde_json::{Value, json};

const MESSAGE: &str = "<p>Go <b>away</b>, <a href=\"https://example.com/why\">here is why</a>.\
                       <script>window.ran = true</script></p><img src=x onerror=alert(1)>";

/// The application as the server runs it: the block in front of everything, with these
/// settings and trusted proxies.
fn app(database: &organizr_db::Database, changed: &[(&str, Value)], trusted: &str) -> Router {
    let trusted: TrustedProxies = trusted.parse().expect("the proxy list is valid");
    let state = state_with(database, installed_settings(changed)).with_trusted_proxies(trusted);
    router(state.clone())
        .expect("the route table is valid")
        .layer(from_fn_with_state(state, refuse_blocked))
}

/// Asks for `path` over a connection from `peer`, with the headers given.
async fn get(app: &Router, path: &str, peer: &str, headers: &[(&str, &str)]) -> Answer {
    let peer: SocketAddr = peer.parse().expect("the peer address is valid");
    let mut request = Request::builder()
        .uri(path)
        .header(header::HOST, "organizr.test")
        .extension(ConnectInfo(peer));
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    send(
        app,
        request.body(Body::empty()).expect("the request is valid"),
    )
    .await
}

/// Sends `PUT /api/v2/config` as the Admin, over a connection from `peer`.
async fn change(app: &Router, peer: &str, body: &Value) -> Answer {
    let peer: SocketAddr = peer.parse().expect("the peer address is valid");
    let request = Request::builder()
        .method("PUT")
        .uri("/api/v2/config")
        .header(header::HOST, "organizr.test")
        .header("token", seed::API_KEY)
        .header(header::CONTENT_TYPE, "application/json")
        .extension(ConnectInfo(peer))
        .body(Body::from(body.to_string()))
        .expect("the request is valid");
    send(app, request).await
}

fn blocked_settings() -> Vec<(&'static str, Value)> {
    vec![
        ("blacklisted", json!("203.0.113.7, 198.51.100.0/24")),
        ("blacklistedMessage", json!(MESSAGE)),
    ]
}

#[tokio::test]
async fn blocked_address_gets_the_page_with_the_message_for_every_path() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let app = app(database, &blocked_settings(), "");

        for (path, peer) in [
            ("/api/v2/ping", "203.0.113.7:50000"),
            ("/", "203.0.113.7:50000"),
            ("/data/userTabs/plex.png", "198.51.100.9:50000"),
            ("/api/v2/auth/1", "198.51.100.200:50000"),
        ] {
            let answer = get(&app, path, peer, &[]).await;
            assert_eq!(answer.status, StatusCode::FORBIDDEN, "{path} from {peer}");
            let header = |name: &str| {
                answer
                    .headers
                    .get(name)
                    .and_then(|value| value.to_str().ok())
                    .map(str::to_owned)
            };
            assert_eq!(
                header("content-type").as_deref(),
                Some("text/html; charset=utf-8")
            );
            assert_eq!(
                header("content-security-policy").as_deref(),
                Some("default-src 'none'; style-src 'unsafe-inline'")
            );
            assert!(answer.body.contains("<title>Blacklisted</title>"), "{}", answer.body);
            assert!(answer.body.contains("Go <b>away</b>"), "{}", answer.body);
            assert!(
                answer.body.contains(
                    "<a href=\"https://example.com/why\" rel=\"noopener noreferrer\">here is why</a>"
                ),
                "{}",
                answer.body
            );
            assert!(!answer.body.contains("<script"), "{}", answer.body);
            assert!(!answer.body.contains("<img"), "{}", answer.body);
        }

        // Every other address gets the application.
        for peer in ["203.0.113.8:50000", "198.51.101.1:50000", "[2001:db8::1]:50000"] {
            let answer = get(&app, "/api/v2/ping", peer, &[]).await;
            assert_eq!(answer.status, StatusCode::OK, "{peer}: {}", answer.body);
        }
    })
    .await;
}

#[tokio::test]
async fn address_behind_a_trusted_proxy_is_the_one_the_proxy_reports() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let app = app(database, &blocked_settings(), "172.18.0.0/16");

        let blocked = get(
            &app,
            "/api/v2/ping",
            "172.18.0.2:41000",
            &[("x-forwarded-for", "203.0.113.7")],
        )
        .await;
        assert_eq!(blocked.status, StatusCode::FORBIDDEN);

        let allowed = get(
            &app,
            "/api/v2/ping",
            "172.18.0.2:41000",
            &[("x-forwarded-for", "192.0.2.1")],
        )
        .await;
        assert_eq!(allowed.status, StatusCode::OK, "{}", allowed.body);

        // A caller that is no trusted proxy cannot hide behind the header.
        let direct = get(
            &app,
            "/api/v2/ping",
            "203.0.113.7:50000",
            &[("x-forwarded-for", "192.0.2.1")],
        )
        .await;
        assert_eq!(direct.status, StatusCode::FORBIDDEN);
    })
    .await;
}

#[tokio::test]
async fn empty_list_and_entries_that_are_no_address_block_nobody() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        // A list from PHP can hold a host name, which PHP looked up. Here it is left out.
        let app = app(
            database,
            &[("blacklisted", json!("blocked.example.com, "))],
            "",
        );

        let answer = get(&app, "/api/v2/ping", "203.0.113.7:50000", &[]).await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
    })
    .await;
}

#[tokio::test]
async fn list_that_holds_the_address_of_the_admin_who_saves_it_is_refused() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let app = app(database, &[], "");

        let refused = change(
            &app,
            "198.51.100.9:50000",
            &json!({"blacklisted": "203.0.113.7, 198.51.100.0/24"}),
        )
        .await;
        assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", refused.body);
        assert_eq!(
            refused.message(),
            json!(
                "Config item: blacklisted holds your own address 198.51.100.9, which would block you"
            )
        );

        let not_an_address = change(
            &app,
            "192.0.2.1:50000",
            &json!({"blacklisted": "203.0.113.7, blocked.example.com"}),
        )
        .await;
        assert_eq!(not_an_address.status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(
            not_an_address.message(),
            json!("Config item: blacklisted is not valid")
        );

        let saved = change(
            &app,
            "192.0.2.1:50000",
            &json!({"blacklisted": "203.0.113.7, 198.51.100.0/24"}),
        )
        .await;
        assert_eq!(saved.status, StatusCode::OK, "{}", saved.body);
        let blocked = get(&app, "/api/v2/ping", "203.0.113.7:50000", &[]).await;
        assert_eq!(blocked.status, StatusCode::FORBIDDEN);
    })
    .await;
}
