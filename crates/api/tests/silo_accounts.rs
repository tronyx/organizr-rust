//! The accounts of Silo: the login back end `silo` (D-230), single sign-on to the web
//! client of Silo (D-231) and the user import (D-232), against a stand-in for Silo.

#![allow(
    clippy::expect_used,
    clippy::indexing_slicing,
    reason = "a test reads the answers it knows, and its helpers may panic"
)]

use axum::Router;
use axum::http::StatusCode;
use organizr_auth::password::{self, PasswordCheck};
use organizr_db::Database;
use organizr_domain::User;
use organizr_testkit::engines::on_each_engine;
use organizr_testkit::homepage_services::{self, SILO_KEY};
use organizr_testkit::http::{Answer, As, call};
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
        assert_eq!(
            server.seen()[1].header("authorization"),
            Some("Bearer silo-access-robin")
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
