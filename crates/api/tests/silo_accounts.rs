//! The accounts of Silo: the login back end `silo` (D-230), single sign-on to the web
//! client of Silo (D-231) and the user import (D-232), against a stand-in for Silo.

#![allow(
    clippy::expect_used,
    clippy::indexing_slicing,
    reason = "a test reads the answers it knows, and its helpers may panic"
)]

use std::net::{IpAddr, SocketAddr};

use axum::Router;
use axum::extract::ConnectInfo;
use axum::http::StatusCode;
use organizr_auth::password::{self, PasswordCheck};
use organizr_db::Database;
use organizr_domain::User;
use organizr_testkit::engines::on_each_engine;
use organizr_testkit::homepage_services::{self, SILO_KEY};
use organizr_testkit::http::{Answer, As, call, request, send};
use organizr_testkit::{NO_LOGIN_LIMIT, installed_app_with, seed};
use serde_json::{Value, json};

async fn log_in(app: &Router, name: &str, password: &str) -> Answer {
    let body = json!({"username": name, "password": password});
    call(app, As::Guest, "POST", "/login", Some(body)).await
}

async fn user(database: &Database, name: &str) -> Option<User> {
    database
        .users()
        .find_by_username(name)
        .await
        .expect("the lookup works")
}

/// Stores an Organizr account of the default group.
async fn store_user(database: &Database, username: &str, email: &str, password: &str) {
    let group = database
        .groups()
        .find_default()
        .await
        .expect("the lookup works")
        .expect("the install has a default group");
    database
        .users()
        .insert(organizr_domain::NewUser {
            username: username.to_owned(),
            email: Some(email.to_owned()),
            password_hash: password::hash(password).expect("hashed"),
            group: group.id,
            image: None,
            created_at: organizr_domain::Timestamp::from_unix_seconds(1_800_000_000),
        })
        .await
        .expect("the user can be stored");
}

fn backend_settings(url: &str, more: &[(&'static str, Value)]) -> Vec<(&'static str, Value)> {
    let mut settings = vec![
        ("authType", json!("external")),
        ("authBackend", json!("silo")),
        ("siloURL", json!(url)),
        ("loginAttempts", json!(NO_LOGIN_LIMIT)),
    ];
    settings.extend(more.iter().cloned());
    settings
}

/// The whole `Set-Cookie` text of a cookie that an answer sets.
fn cookie<'a>(answer: &'a Answer, name: &str) -> Option<&'a str> {
    answer
        .cookies
        .iter()
        .map(String::as_str)
        .find(|cookie| cookie.starts_with(&format!("{name}=")))
}

/// How many logins the stand-in for Silo got.
fn logins(server: &organizr_testkit::services::StandIn) -> usize {
    server
        .seen()
        .iter()
        .filter(|seen| seen.path == "/api/v2/auth/login")
        .count()
}

#[tokio::test]
async fn silo_login_makes_an_account_with_the_typed_name_and_no_address_of_silo() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let server = homepage_services::silo().await;
        let app = installed_app_with(database, &backend_settings(&server.url(), &[]));

        let answer = log_in(&app, "Robin", "robin-silo-password").await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
        let robin = user(database, "robin").await.expect("the account was made");
        // Robin is no administrator of Silo, whose addresses are not checked, so a login
        // by e-mail address, such as Plex's, can't find this account by Silo's address.
        assert_ne!(robin.email.as_deref(), Some("robin@example.com"));
        assert!(matches!(
            password::verify("robin-silo-password", &robin.password_hash),
            PasswordCheck::Correct { .. }
        ));
        // The session that the check opened was ended at once.
        let paths: Vec<String> = server.seen().into_iter().map(|seen| seen.path).collect();
        assert_eq!(paths, ["/api/v2/auth/login", "/api/v2/auth/logout"]);
        assert!(
            server.seen()[1]
                .header("authorization")
                .is_some_and(|token| token.starts_with("Bearer silo-access-robin.")),
            "{:?}",
            server.seen()[1].header("authorization")
        );

        let wrong = log_in(&app, "robin", "wrong").await;
        assert_eq!(wrong.status, StatusCode::UNAUTHORIZED);
    })
    .await;
}

#[tokio::test]
async fn silo_login_counts_only_when_silo_answers_and_ends_its_session() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let server = homepage_services::silo().await;
        let app = installed_app_with(database, &backend_settings(&server.url(), &[]));

        // Silo takes the login, but its session cannot be ended.
        let sticky = log_in(&app, "sticky", "sticky-silo-password").await;
        assert_eq!(sticky.status, StatusCode::UNAUTHORIZED, "{}", sticky.body);
        // Silo is busy.
        let busy = log_in(&app, "busy", "busy-silo-password").await;
        assert_eq!(busy.status, StatusCode::UNAUTHORIZED, "{}", busy.body);
        assert!(user(database, "sticky").await.is_none());
        assert!(user(database, "busy").await.is_none());

        // An address that is no server is a refusal too.
        let nowhere = installed_app_with(database, &backend_settings("http://127.0.0.1:9", &[]));
        let answer = log_in(&nowhere, "robin", "robin-silo-password").await;
        assert_eq!(answer.status, StatusCode::UNAUTHORIZED);
    })
    .await;
}

#[tokio::test]
async fn only_an_administrator_of_silo_opens_the_organizr_admin_account() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let server = homepage_services::silo().await;
        let app = installed_app_with(database, &backend_settings(&server.url(), &[]));

        // Someone signed up at Silo with the name of the Organizr Admin.
        let impostor = log_in(&app, seed::ADMIN_NAME, "impostor-silo-password").await;
        assert_eq!(
            impostor.status,
            StatusCode::UNAUTHORIZED,
            "{}",
            impostor.body
        );

        let admin = log_in(&app, seed::ADMIN_NAME, "real-admin-silo-password").await;
        assert_eq!(admin.status, StatusCode::OK, "{}", admin.body);
    })
    .await;
}

#[tokio::test]
async fn a_temporary_silo_password_does_not_log_in() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let server = homepage_services::silo().await;
        let app = installed_app_with(database, &backend_settings(&server.url(), &[]));

        let answer = log_in(&app, "temp", "temp-silo-password").await;
        assert_eq!(answer.status, StatusCode::UNAUTHORIZED, "{}", answer.body);
        assert!(user(database, "temp").await.is_none());
        // Its session was still ended.
        let paths: Vec<String> = server.seen().into_iter().map(|seen| seen.path).collect();
        assert_eq!(paths, ["/api/v2/auth/login", "/api/v2/auth/logout"]);
    })
    .await;
}

#[tokio::test]
async fn a_silo_login_with_an_email_address_does_not_count() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        // Alice has, in Organizr, the address that robin has at Silo.
        store_user(
            database,
            "alice",
            "robin@example.com",
            "the organizr password",
        )
        .await;
        let server = homepage_services::silo().await;
        let app = installed_app_with(database, &backend_settings(&server.url(), &[]));

        // Silo takes robin's address and password, but the account is robin's, not the one
        // that Organizr would find by that address.
        let answer = log_in(&app, "robin@example.com", "robin-silo-password").await;
        assert_eq!(answer.status, StatusCode::UNAUTHORIZED, "{}", answer.body);
        let alice = user(database, "alice").await.expect("alice is there");
        assert!(matches!(
            password::verify("the organizr password", &alice.password_hash),
            PasswordCheck::Correct { .. }
        ));
    })
    .await;
}

#[tokio::test]
async fn a_silo_name_that_is_the_address_of_another_account_does_not_open_it() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        store_user(
            database,
            "dave",
            "carol@example.com",
            "the organizr password",
        )
        .await;
        let server = homepage_services::silo().await;
        let app = installed_app_with(database, &backend_settings(&server.url(), &[]));

        let answer = log_in(&app, "carol@example.com", "carol-silo-password").await;
        assert_eq!(answer.status, StatusCode::UNAUTHORIZED, "{}", answer.body);
        let dave = user(database, "dave").await.expect("dave is there");
        assert!(matches!(
            password::verify("the organizr password", &dave.password_hash),
            PasswordCheck::Correct { .. }
        ));
    })
    .await;
}

#[tokio::test]
async fn single_sign_on_hands_the_refresh_token_of_silo_to_the_browser() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let server = homepage_services::silo().await;
        let app = installed_app_with(
            database,
            &backend_settings(
                &server.url(),
                &[("ssoSilo", json!(true)), ("rememberMeDays", json!("365"))],
            ),
        );

        let answer = log_in(&app, "robin", "robin-silo-password").await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
        let handed = cookie(&answer, "silo_refresh_token").expect("the cookie of Silo");
        // Only the cookie of the wide domain, which the script on Silo's host deletes: a
        // copy for Organizr's host alone would stay readable there.
        let copies = answer
            .cookies
            .iter()
            .filter(|cookie| cookie.starts_with("silo_refresh_token="))
            .count();
        assert_eq!(copies, 1, "{:?}", answer.cookies);
        assert!(handed.contains("domain=.example.com"), "{handed}");
        assert!(
            handed.starts_with("silo_refresh_token=silo-refresh-robin;"),
            "{handed}"
        );
        // A script on the pages of Silo copies it, so it is not HttpOnly.
        assert!(!handed.contains("HttpOnly"), "{handed}");
        // It lasts as long as the login, but never past the 30 days of a Silo token.
        let expires = handed
            .split("; ")
            .find_map(|part| part.strip_prefix("expires="))
            .expect("an end");
        let expires = jiff::fmt::strtime::parse("%a, %d-%b-%Y %H:%M:%S GMT", expires)
            .and_then(|parsed| parsed.to_datetime())
            .expect("a date");
        let expires = jiff::tz::Offset::UTC.to_timestamp(expires).expect("a time");
        let days = (expires.as_second() - jiff::Timestamp::now().as_second()) / 86_400;
        assert!((29..=30).contains(&days), "{days} days: {handed}");
        // The check of the back end, its log-out, and the session of single sign-on.
        let paths: Vec<String> = server.seen().into_iter().map(|seen| seen.path).collect();
        assert_eq!(
            paths,
            [
                "/api/v2/auth/login",
                "/api/v2/auth/logout",
                "/api/v2/auth/login"
            ]
        );
        assert_eq!(
            server.seen()[2].header("x-silo-device-name"),
            Some("Organizr SSO")
        );
        // A browser without a device id of Organizr gets a new one: no id that all
        // browsers share.
        let device = server.seen()[2]
            .header("x-silo-device-id")
            .map(str::to_owned)
            .expect("a device id");
        assert!(device.starts_with("organizr-"), "{device}");
        assert_ne!(device, "organizr-sso");
    })
    .await;
}

/// The name of the session cookie of the seeded install.
const SESSION_COOKIE: &str = "organizr_token_5d0c6f0e-2b7a-4a36-8e55-9c1f4d3a7b21";

/// The device id of Organizr of a browser.
const BROWSER: &str = "1b4e28ba-2fa1-41d2-883f-0016d3cca427";

/// Logs `robin` in from the browser with the device id [`BROWSER`].
async fn log_in_from_browser(app: &Router) -> Answer {
    let cookie = format!("organizr_user_uuid={BROWSER}");
    let headers = [
        ("cookie", cookie.as_str()),
        ("content-type", "application/json"),
    ];
    let body = json!({"username": "robin", "password": "robin-silo-password"}).to_string();
    send(app, request("POST", "/api/v2/login", &headers, &body)).await
}

/// The paths at Silo that end a login session.
fn ended_sessions(server: &organizr_testkit::services::StandIn) -> Vec<String> {
    server
        .seen()
        .into_iter()
        .filter(|seen| seen.path.contains("/login-sessions/"))
        .map(|seen| seen.path)
        .collect()
}

/// Waits a little for the logout, which ends the session of Silo in the background.
async fn wait_for_ended_session(server: &organizr_testkit::services::StandIn) -> Vec<String> {
    for _ in 0..50 {
        let ended = ended_sessions(server);
        if !ended.is_empty() {
            return ended;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    ended_sessions(server)
}

#[tokio::test]
async fn each_browser_is_a_device_of_its_own_at_silo() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let server = homepage_services::silo().await;
        let app = installed_app_with(
            database,
            &backend_settings(&server.url(), &[("ssoSilo", json!(true))]),
        );

        let answer = log_in_from_browser(&app).await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);

        let session = server
            .seen()
            .into_iter()
            .rfind(|seen| seen.path == "/api/v2/auth/login")
            .expect("the login of single sign-on");
        let expected = format!("organizr-{BROWSER}");
        assert_eq!(session.header("x-silo-device-id"), Some(expected.as_str()));
    })
    .await;
}

/// Logs `robin` in over a connection from `peer`, with what the browser or a proxy says in
/// `X-Forwarded-For`, and gives the address that Silo was told with each sign-in.
async fn addresses_told(
    app: &Router,
    server: &organizr_testkit::services::StandIn,
    (peer, forwarded): (&str, Option<&str>),
) -> Vec<Option<String>> {
    let before = server.seen().len();
    let mut headers = vec![("content-type", "application/json")];
    headers.extend(forwarded.map(|chain| ("x-forwarded-for", chain)));
    let body = json!({"username": "robin", "password": "robin-silo-password"}).to_string();
    let mut login = request("POST", "/api/v2/login", &headers, &body);
    let peer: IpAddr = peer.parse().expect("an address");
    login
        .extensions_mut()
        .insert(ConnectInfo(SocketAddr::new(peer, 50_000)));
    let answer = send(app, login).await;
    assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
    server.seen()[before..]
        .iter()
        .filter(|seen| seen.path == "/api/v2/auth/login")
        .map(|seen| seen.header("x-forwarded-for").map(str::to_owned))
        .collect()
}

#[tokio::test]
async fn silo_counts_logins_for_the_address_of_the_browser_when_it_is_known() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let server = homepage_services::silo().await;
        let app = installed_app_with(
            database,
            &backend_settings(
                &server.url(),
                &[
                    ("ssoSilo", json!(true)),
                    ("trustedProxies", json!("198.51.100.1")),
                ],
            ),
        );

        // Each case has two sign-ins: the check of the back end, and single sign-on.
        for (from, told) in [
            (("192.0.2.7", None), Some("192.0.2.7")),
            // A trusted proxy adds the address that it saw; the rest is the browser's word.
            (
                ("198.51.100.1", Some("203.0.113.66, 192.0.2.8")),
                Some("192.0.2.8"),
            ),
            // A browser can't make up an address, and behind a proxy that is not listed
            // nobody knows who it is.
            (("192.0.2.9", Some("203.0.113.66")), None),
            // Silo never remembers this address for a person.
            (("127.0.0.1", None), None),
        ] {
            let told = told.map(str::to_owned);
            assert_eq!(
                addresses_told(&app, &server, from).await,
                [told.clone(), told],
                "{from:?}"
            );
        }
    })
    .await;
}

#[tokio::test]
async fn logout_ends_the_silo_session_of_its_login_with_the_key_of_the_homepage_item() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let server = homepage_services::silo().await;
        let app = installed_app_with(
            database,
            &backend_settings(
                &server.url(),
                &[("ssoSilo", json!(true)), ("siloToken", json!(SILO_KEY))],
            ),
        );

        let login = log_in_from_browser(&app).await;
        assert_eq!(login.status, StatusCode::OK, "{}", login.body);
        let whole = cookie(&login, "organizr_silo_session").expect("the cookie");
        // No script reads it, and it names no id that a person could read.
        assert!(whole.contains("HttpOnly"), "{whole}");
        assert!(!whole.contains("00000000-0000-4000-8000"), "{whole}");
        let session = login.cookie(SESSION_COOKIE).expect("the session cookie");

        let other = log_in(&app, "robin", "robin-silo-password").await;
        let other_ids = other.cookie("organizr_silo_session").expect("the cookie");

        // The cookie of another login opens to nothing with this session.
        let mixed = format!("{session}; {other_ids}");
        let headers = [("cookie", mixed.as_str())];
        let out = send(&app, request("GET", "/api/v2/logout", &headers, "")).await;
        assert_eq!(out.status, StatusCode::OK, "{}", out.body);
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        assert_eq!(ended_sessions(&server), Vec::<String>::new());

        // Its own cookie ends the session at Silo, by the key of an administrator.
        let login = log_in_from_browser(&app).await;
        let session = login.cookie(SESSION_COOKIE).expect("the session cookie");
        let ids = login
            .cookie("organizr_silo_session")
            .expect("the cookie of the session");
        let both = format!("{session}; {ids}");
        let headers = [("cookie", both.as_str())];
        let out = send(&app, request("GET", "/api/v2/logout", &headers, "")).await;
        assert_eq!(out.status, StatusCode::OK, "{}", out.body);
        assert!(
            out.cookies
                .iter()
                .any(|cookie| cookie.starts_with("organizr_silo_session=;")),
            "{:?}",
            out.cookies
        );
        let robin = homepage_services::SILO_ACCOUNTS
            .iter()
            .position(|(name, ..)| *name == "robin")
            .expect("robin");
        assert_eq!(
            wait_for_ended_session(&server).await,
            [format!(
                "/api/v2/admin/users/{}/login-sessions/{}",
                homepage_services::silo_account_id(robin),
                homepage_services::silo_session_id(robin)
            )]
        );
        let revoke = server
            .seen()
            .into_iter()
            .find(|seen| seen.path.contains("/login-sessions/"))
            .expect("the request");
        let bearer = format!("Bearer {SILO_KEY}");
        assert_eq!(revoke.header("authorization"), Some(bearer.as_str()));
    })
    .await;
}

#[tokio::test]
async fn logout_ends_no_silo_session_without_the_key_of_the_homepage_item() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let server = homepage_services::silo().await;
        let app = installed_app_with(
            database,
            &backend_settings(&server.url(), &[("ssoSilo", json!(true))]),
        );

        let login = log_in_from_browser(&app).await;
        let session = login.cookie(SESSION_COOKIE).expect("the session cookie");
        let ids = login.cookie("organizr_silo_session").expect("the cookie");
        let both = format!("{session}; {ids}");
        let out = send(
            &app,
            request("GET", "/api/v2/logout", &[("cookie", both.as_str())], ""),
        )
        .await;

        assert_eq!(out.status, StatusCode::OK, "{}", out.body);
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        assert_eq!(ended_sessions(&server), Vec::<String>::new());
        // The cookie goes all the same.
        assert!(
            out.cookies
                .iter()
                .any(|cookie| cookie.starts_with("organizr_silo_session=;"))
        );
    })
    .await;
}

#[tokio::test]
async fn a_refused_silo_login_is_not_asked_again_for_single_sign_on() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let server = homepage_services::silo().await;
        // Robin already has an Organizr password, which Silo does not take. The back end
        // is asked, the stored password then passes, and single sign-on must not ask Silo
        // a second time.
        store_user(
            database,
            "robin",
            "robin@organizr.example",
            "the organizr password",
        )
        .await;
        let app = installed_app_with(
            database,
            &backend_settings(
                &server.url(),
                &[("authType", json!("both")), ("ssoSilo", json!(true))],
            ),
        );

        let answer = log_in(&app, "robin", "the organizr password").await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
        assert!(cookie(&answer, "silo_refresh_token").is_none());
        assert_eq!(logins(&server), 1);

        let again = log_in(&app, "robin", "the organizr password").await;
        assert_eq!(again.status, StatusCode::OK, "{}", again.body);
        // The back end still checks the password. Single sign-on stays skipped.
        assert_eq!(logins(&server), 2);
    })
    .await;
}

#[tokio::test]
async fn a_wrong_password_does_not_stop_single_sign_on_with_the_stored_password() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let server = homepage_services::silo().await;
        store_user(
            database,
            "robin",
            "robin@example.com",
            "robin-silo-password",
        )
        .await;
        let app = installed_app_with(
            database,
            &backend_settings(
                &server.url(),
                &[("authType", json!("both")), ("ssoSilo", json!(true))],
            ),
        );

        let wrong = log_in(&app, "robin", "wrong").await;
        assert_eq!(wrong.status, StatusCode::UNAUTHORIZED);

        // The local login takes Robin's e-mail address. The Silo back end accepts the
        // credentials but cannot count a login by e-mail, so it has not cleared a mark.
        let answer = log_in(&app, "robin@example.com", "robin-silo-password").await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
        assert!(cookie(&answer, "silo_refresh_token").is_some());
    })
    .await;
}

#[tokio::test]
async fn a_refused_email_address_does_not_stop_single_sign_on_by_username() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let server = homepage_services::silo().await;
        store_user(
            database,
            "robin",
            "robin@organizr.example",
            "robin-silo-password",
        )
        .await;
        let app = installed_app_with(
            database,
            &backend_settings(
                &server.url(),
                &[("authType", json!("both")), ("ssoSilo", json!(true))],
            ),
        );

        // Silo does not know this address, but single sign-on uses Robin's user name.
        let answer = log_in(&app, "robin@organizr.example", "robin-silo-password").await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
        assert!(cookie(&answer, "silo_refresh_token").is_some());
    })
    .await;
}

#[tokio::test]
async fn a_refused_single_sign_on_is_not_tried_again_with_the_same_password() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let server = homepage_services::silo().await;
        // Organizr checks its own passwords; robin's is not the one of Silo.
        let app = installed_app_with(
            database,
            &[
                ("ssoSilo", json!(true)),
                ("siloURL", json!(server.url())),
                ("loginAttempts", json!(NO_LOGIN_LIMIT)),
            ],
        );
        seed::logged_in(database, &app, "robin", 4).await;
        assert_eq!(logins(&server), 1);

        let again = log_in(&app, "robin", seed::USER_PASSWORD).await;
        assert_eq!(again.status, StatusCode::OK, "{}", again.body);
        assert!(cookie(&again, "silo_refresh_token").is_none());
        // Silo was not asked again, so the name keeps its sign-in attempts there.
        assert_eq!(logins(&server), 1);

        // Another user is still asked.
        seed::logged_in(database, &app, "pat", 4).await;
        assert_eq!(logins(&server), 2);
    })
    .await;
}

#[tokio::test]
async fn single_sign_on_hands_on_no_session_of_another_silo_account() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let server = homepage_services::silo().await;
        // An Organizr account whose name is the e-mail address of robin at Silo, with
        // robin's password. Silo takes the address as a name and opens robin's session.
        let group = database
            .groups()
            .find_default()
            .await
            .expect("the lookup works")
            .expect("the install has a default group");
        database
            .users()
            .insert(organizr_domain::NewUser {
                username: "robin@example.com".to_owned(),
                email: Some("someone@example.org".to_owned()),
                password_hash: password::hash("robin-silo-password").expect("hashed"),
                group: group.id,
                image: None,
                created_at: organizr_domain::Timestamp::from_unix_seconds(1_800_000_000),
            })
            .await
            .expect("the user can be stored");
        let app = installed_app_with(
            database,
            &[
                ("ssoSilo", json!(true)),
                ("siloURL", json!(server.url())),
                ("loginAttempts", json!(NO_LOGIN_LIMIT)),
            ],
        );

        let answer = log_in(&app, "robin@example.com", "robin-silo-password").await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
        assert!(cookie(&answer, "silo_refresh_token").is_none());
        // The session of robin was ended at once.
        let paths: Vec<String> = server.seen().into_iter().map(|seen| seen.path).collect();
        assert_eq!(paths, ["/api/v2/auth/login", "/api/v2/auth/logout"]);
    })
    .await;
}

#[tokio::test]
async fn an_answer_that_is_no_refusal_sets_no_single_sign_on_mark() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let server = homepage_services::silo().await;
        let app = installed_app_with(
            database,
            &[
                ("ssoSilo", json!(true)),
                ("siloURL", json!(server.url())),
                ("loginAttempts", json!(NO_LOGIN_LIMIT)),
            ],
        );
        // A proxy answers 404 for the login of `lost`: Silo never judged the password.
        seed::logged_in(database, &app, "lost", 4).await;
        let again = log_in(&app, "lost", seed::USER_PASSWORD).await;
        assert_eq!(again.status, StatusCode::OK, "{}", again.body);
        assert_eq!(logins(&server), 2, "Silo is asked again");
    })
    .await;
}

#[tokio::test]
async fn no_single_sign_on_to_silo_when_the_switch_is_off() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let server = homepage_services::silo().await;
        let app = installed_app_with(database, &backend_settings(&server.url(), &[]));
        let answer = log_in(&app, "robin", "robin-silo-password").await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
        assert!(cookie(&answer, "silo_refresh_token").is_none());
        // Only the check of the back end.
        assert_eq!(logins(&server), 1);
    })
    .await;
}

#[tokio::test]
async fn import_makes_accounts_of_the_enabled_silo_users_on_every_page() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let server = homepage_services::silo().await;
        let app = installed_app_with(
            database,
            &[
                ("siloURL", json!(server.url())),
                ("siloToken", json!(SILO_KEY)),
            ],
        );

        let answer = call(&app, As::Admin, "POST", "/users/import/silo", None).await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
        assert_eq!(answer.message(), json!("Imported 4 users"));
        let email = async |name: &str| {
            user(database, name)
                .await
                .and_then(|user| user.email)
                .unwrap_or_default()
        };
        // Only the address of an administrator of Silo is kept: Silo doesn't check the
        // address of a user who signed up.
        assert_eq!(email("robin").await, "robin@example.com");
        assert!(email("kim").await.ends_with("@placeholder.eml"));
        // The placeholder of Silo, and no address, give a made-up one.
        assert!(email("pat").await.ends_with("@placeholder.eml"));
        assert!(email("sam").await.ends_with("@placeholder.eml"));
        // A disabled account is left out.
        assert!(user(database, "gone").await.is_none());
        let pages: Vec<String> = server.seen().into_iter().map(|seen| seen.path).collect();
        assert_eq!(
            pages,
            [
                "/api/v2/admin/users?limit=200",
                "/api/v2/admin/users?limit=200&cursor=page-two"
            ]
        );

        // A second import finds every account there already.
        let again = call(&app, As::Admin, "POST", "/users/import/silo", None).await;
        assert_eq!(again.message(), json!("Imported 0 users"));
    })
    .await;
}

#[tokio::test]
async fn import_says_when_silo_refuses_the_list() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let server = homepage_services::silo().await;
        let app = installed_app_with(
            database,
            &[
                ("siloURL", json!(server.url())),
                ("siloToken", json!("sa_not-an-admin-key")),
            ],
        );
        let answer = call(&app, As::Admin, "POST", "/users/import/silo", None).await;
        assert_eq!(
            answer.status,
            StatusCode::INTERNAL_SERVER_ERROR,
            "{}",
            answer.body
        );
        assert_eq!(
            answer.message(),
            json!("Silo refused the list of its users: the API key must be an administrator's")
        );
    })
    .await;
}
