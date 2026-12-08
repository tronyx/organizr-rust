//! The setting `matchUserIP`: a session works only from the network it logged in from,
//! except for a caller on a local network (D-240).

#![allow(
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    reason = "helper functions of a test file may panic; the lint settings only exempt test functions"
)]

use std::net::SocketAddr;

use axum::Router;
use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{Request, header};
use organizr_api::client::TrustedProxies;
use organizr_api::router;
use organizr_testkit::engines::on_each_engine;
use organizr_testkit::http::{Answer, send};
use organizr_testkit::{installed_settings, seed, state_with};
use serde_json::{Value, json};

/// The name of the session cookie of the seeded install.
const SESSION_COOKIE: &str = "organizr_token_5d0c6f0e-2b7a-4a36-8e55-9c1f4d3a7b21";

/// The reverse proxy in front of the application, which is trusted.
const PROXY: &str = "172.18.0.2:41000";

fn app(database: &organizr_db::Database, match_user_ip: bool) -> Router {
    let trusted: TrustedProxies = "172.18.0.0/16".parse().expect("the proxy list is valid");
    let settings = installed_settings(&[("matchUserIP", json!(match_user_ip))]);
    router(state_with(database, settings).with_trusted_proxies(trusted))
        .expect("the route table is valid")
}

/// Sends a request through the proxy for a browser at `address`.
async fn send_from(
    app: &Router,
    method: &str,
    path: &str,
    address: &str,
    cookie: Option<&str>,
    body: &str,
) -> Answer {
    let peer: SocketAddr = PROXY.parse().expect("the proxy address is valid");
    let mut request = Request::builder()
        .method(method)
        .uri(path)
        .header(header::HOST, "organizr.test")
        .header(header::CONTENT_TYPE, "application/json")
        .header("x-forwarded-for", address)
        .extension(ConnectInfo(peer));
    if let Some(cookie) = cookie {
        request = request.header(header::COOKIE, cookie);
    }
    send(
        app,
        request
            .body(Body::from(body.to_owned()))
            .expect("the request is valid"),
    )
    .await
}

/// Logs in as the Admin from `address` and returns the session cookie.
async fn log_in_from(app: &Router, address: &str) -> String {
    let body = json!({"username": seed::ADMIN_NAME, "password": seed::ADMIN_PASSWORD}).to_string();
    let answer = send_from(app, "POST", "/api/v2/login", address, None, &body).await;
    answer
        .cookie(SESSION_COOKIE)
        .unwrap_or_else(|| panic!("the login sets the session cookie: {}", answer.body))
}

/// The user name that `/token/me` gives for the cookie from `address`, if any.
async fn me_from(app: &Router, address: &str, cookie: &str) -> Value {
    send_from(app, "GET", "/api/v2/token/me", address, Some(cookie), "")
        .await
        .data()["username"]
        .clone()
}

#[tokio::test]
async fn session_works_only_from_the_network_of_the_login() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let app = app(database, true);
        let cookie = log_in_from(&app, "203.0.113.7").await;

        assert_eq!(me_from(&app, "203.0.113.7", &cookie).await, json!("admin"));
        // Another address of the same network, as a router gives out.
        assert_eq!(me_from(&app, "203.0.113.99", &cookie).await, json!("admin"));

        let other = send_from(
            &app,
            "GET",
            "/api/v2/token/me",
            "198.51.100.7",
            Some(&cookie),
            "",
        )
        .await;
        assert_eq!(other.data(), Value::Null);
        assert!(
            !other.cookies_named(SESSION_COOKIE).is_empty(),
            "the cookie is dropped"
        );

        // The session itself goes on from its own network.
        assert_eq!(me_from(&app, "203.0.113.7", &cookie).await, json!("admin"));

        // Asking about the token from another network: as for another browser, the
        // answer says "success" and carries `false`.
        let token = cookie.split_once('=').expect("name=value").1;
        let target = format!("/api/v2/token/validate?Token={token}");
        let asked = send_from(&app, "POST", &target, "198.51.100.7", None, "").await;
        assert_eq!(asked.status, 200);
        assert_eq!(asked.data(), json!(false));
        let asked = send_from(&app, "POST", &target, "203.0.113.50", None, "").await;
        assert_eq!(asked.message(), json!("Token is valid"));
    })
    .await;
}

#[tokio::test]
async fn ipv6_network_is_the_first_half_of_the_address() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let app = app(database, true);
        let cookie = log_in_from(&app, "2001:db8:1:2::1").await;

        assert_eq!(
            me_from(&app, "2001:db8:1:2:ffff::9", &cookie).await,
            json!("admin")
        );
        assert_eq!(me_from(&app, "2001:db8:1:3::1", &cookie).await, Value::Null);
        assert_eq!(me_from(&app, "203.0.113.7", &cookie).await, Value::Null);
    })
    .await;
}

#[tokio::test]
async fn caller_on_a_local_network_is_not_checked() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let app = app(database, true);
        let cookie = log_in_from(&app, "203.0.113.7").await;

        assert_eq!(me_from(&app, "192.168.1.5", &cookie).await, json!("admin"));
        assert_eq!(me_from(&app, "10.0.0.8", &cookie).await, json!("admin"));
    })
    .await;
}

#[tokio::test]
async fn without_the_setting_a_session_works_from_anywhere() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let app = app(database, false);
        let cookie = log_in_from(&app, "203.0.113.7").await;

        assert_eq!(me_from(&app, "198.51.100.7", &cookie).await, json!("admin"));
    })
    .await;
}
