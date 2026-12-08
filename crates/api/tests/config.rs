//! The `/config` routes through the real route table: what the recorded PHP answers
//! cannot show.
//!
//! The recording covers what both applications answer alike. These tests cover secrets,
//! callers of other levels, the requests that this application refuses (D-06, D-07,
//! D-53), and PHP's form routes, which it does not build (D-96).

#![allow(
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    reason = "helper functions of a test file may panic; the lint settings only exempt test functions"
)]

use std::collections::BTreeMap;

use axum::Router;
use axum::http::StatusCode;
use organizr_api::stored_settings;
use organizr_auth::secrets::PREFIX;
use organizr_db::Database;
use organizr_testkit::engines::on_each_engine;
use organizr_testkit::http::{Answer, As, call};
use organizr_testkit::{installed_app, installed_app_with, seed};
use serde_json::{Value, json};

const SECURE: &str = "***Secure***";

/// The value of one setting as `GET /config` shows it to the Admin.
async fn setting(app: &Router, key: &str) -> Value {
    let answer = call(app, As::Admin, "GET", "/config", None).await;
    assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
    answer.data()[key].clone()
}

/// Changes settings with the API key, and expects that the change is taken.
async fn change(app: &Router, body: Value) {
    let answer = call(app, As::Admin, "PUT", "/config", Some(body)).await;
    assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
    assert_eq!(answer.message(), json!("Config items updated"));
}

fn assert_refused(answer: &Answer, status: StatusCode, message: &str) {
    assert_eq!(answer.status, status, "{}", answer.body);
    assert_eq!(answer.message(), json!(message));
}

/// The rows of the settings table: key to stored text.
async fn rows(database: &Database) -> BTreeMap<String, String> {
    database
        .settings()
        .all()
        .await
        .expect("the settings can be read")
        .into_iter()
        .map(|setting| (setting.key, setting.value))
        .collect()
}

#[tokio::test]
async fn configuration_is_for_admins_and_co_admins() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let app = installed_app(database);
        let co_admin = seed::logged_in(database, &app, "cora", 1).await;
        let super_user = seed::logged_in(database, &app, "sam", 2).await;

        let requests = [
            ("GET", "/config", None),
            ("GET", "/config/title", None),
            ("GET", "/config/search/title", None),
            ("PUT", "/config", Some(json!({"title": "Home"}))),
        ];
        for (method, path, body) in &requests {
            let answer = call(&app, As::User(&super_user), method, path, body.clone()).await;
            assert_refused(&answer, StatusCode::UNAUTHORIZED, "Not Authorized");
        }
        assert_eq!(setting(&app, "title").await, json!("Organizr V2"));

        for (method, path, body) in requests {
            let answer = call(&app, As::User(&co_admin), method, path, body).await;
            assert_eq!(
                answer.status,
                StatusCode::OK,
                "{method} {path}: {}",
                answer.body
            );
        }
        assert_eq!(setting(&app, "title").await, json!("Home"));
    })
    .await;
}

#[tokio::test]
async fn keys_of_overseerr_change_the_settings_of_seerr() {
    // Overseerr was renamed Seerr; a value sent under an old key goes to the new key
    // (D-225).
    on_each_engine(async |database| {
        seed::installed(database).await;
        let app = installed_app(database);

        change(
            &app,
            json!({
                "overseerrURL": "http://seerr:5055",
                "overseerrToken": "a-seerr-key",
                "homepageOverseerrEnabled": true,
                "homepageOrderoverseerr": "7",
            }),
        )
        .await;

        assert_eq!(setting(&app, "seerrURL").await, json!("http://seerr:5055"));
        assert_eq!(setting(&app, "seerrToken").await, json!(SECURE));
        assert_eq!(setting(&app, "homepageSeerrEnabled").await, json!(true));
        assert_eq!(setting(&app, "homepageOrderseerr").await, json!("7"));
        let stored = rows(database).await;
        assert!(stored.contains_key("seerrToken"), "{stored:#?}");
        assert!(
            stored.keys().all(|key| !key.contains("verseerr")),
            "{stored:#?}"
        );
        // Only the keys of Overseerr have a second name: the names of PHP's defaults of
        // Prowlarr (D-112) are no settings.
        let answer = call(
            &app,
            As::Admin,
            "PUT",
            "/config",
            Some(json!({"ProwlarrURL": "http://prowlarr:9696"})),
        )
        .await;
        assert_refused(
            &answer,
            StatusCode::UNPROCESSABLE_ENTITY,
            "Config item: ProwlarrURL is not a setting",
        );
    })
    .await;
}

#[tokio::test]
async fn secret_is_never_shown() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let app = installed_app_with(database, &[("plexToken", json!("a-plex-token"))]);

        let all = call(&app, As::Admin, "GET", "/config", None).await;
        let one = call(&app, As::Admin, "GET", "/config/plexToken", None).await;
        let found = call(&app, As::Admin, "GET", "/config/search/token", None).await;

        assert_eq!(all.data()["plexToken"], json!(SECURE));
        assert_eq!(one.data(), json!(SECURE));
        assert_eq!(found.data()["plexToken"], json!(SECURE));
        for answer in [&all, &one, &found] {
            assert!(!answer.body.contains("a-plex-token"), "{}", answer.body);
        }
        // A secret without a value is shown as empty, so a page can tell the two apart.
        assert_eq!(all.data()["embyToken"], json!(""));
        assert_eq!(found.data()["embyToken"], json!(""));
        let empty = call(&app, As::Admin, "GET", "/config/embyToken", None).await;
        assert_eq!(empty.status, StatusCode::OK);
        assert_eq!(empty.data(), Value::Null);
    })
    .await;
}

#[tokio::test]
async fn api_key_is_shown_to_the_admin_only() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let app = installed_app(database);
        let co_admin = seed::logged_in(database, &app, "cora", 1).await;

        for path in ["/config", "/config/search/organizrAPI"] {
            let for_admin = call(&app, As::Admin, "GET", path, None).await;
            assert_eq!(for_admin.data()["organizrAPI"], json!(seed::API_KEY));
            let for_co_admin = call(&app, As::User(&co_admin), "GET", path, None).await;
            assert_eq!(for_co_admin.data()["organizrAPI"], json!(SECURE));
            assert!(!for_co_admin.body.contains(seed::API_KEY));
        }
        let for_admin = call(&app, As::Admin, "GET", "/config/organizrAPI", None).await;
        assert_eq!(for_admin.data(), json!(seed::API_KEY));
        let for_co_admin = call(
            &app,
            As::User(&co_admin),
            "GET",
            "/config/organizrAPI",
            None,
        )
        .await;
        assert_eq!(for_co_admin.data(), json!(SECURE));
    })
    .await;
}

#[tokio::test]
async fn some_settings_are_changed_by_the_admin_only() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let app = installed_app(database);
        let co_admin = seed::logged_in(database, &app, "cora", 1).await;

        for (key, value) in [
            ("organizrAPI", json!("abcdefghij0123456789")),
            ("authProxyOverrideLogout", json!(true)),
            (
                "authProxyLogoutURL",
                json!("https://proxy.example.test/logout"),
            ),
            ("customJava", json!("alert(1)")),
            ("customThemeJava", json!("alert(2)")),
            ("customCss", json!("body { display: none; }")),
            ("customThemeCss", json!("body { display: none; }")),
            ("layout", json!("modern")),
            ("modernTheme", json!("organizr")),
            ("modernColorSet", json!("light")),
            ("homepageCustomHTML01Trusted", json!(true)),
            ("homepageCustomHTML08Trusted", json!("true")),
            // The mail server and the recovery e-mail carry the recovery password of every
            // account, the Admin's among them (D-197).
            ("PHPMAILER-enabled", json!(true)),
            ("PHPMAILER-smtpHost", json!("mx.example.net")),
            ("PHPMAILER-smtpHostPort", json!("2525")),
            ("PHPMAILER-smtpHostType", json!("none")),
            ("PHPMAILER-smtpHostSenderEmail", json!("me@example.net")),
            ("PHPMAILER-verifyCert", json!(false)),
            ("PHPMAILER-emailTemplateReset", json!("{password}")),
            ("PHPMAILER-emailTemplateResetSubject", json!("Hi")),
        ] {
            // The other setting of the request is not changed either.
            let body = json!({"title": "Home", key: value});
            let answer = call(&app, As::User(&co_admin), "PUT", "/config", Some(body)).await;
            assert_refused(
                &answer,
                StatusCode::UNAUTHORIZED,
                &format!("Config item: {key} can only be changed by an admin"),
            );
        }
        assert_eq!(setting(&app, "title").await, json!("Organizr V2"));
        assert_eq!(setting(&app, "customJava").await, json!(""));

        change(
            &app,
            json!({"customJava": "console.log(1)", "authProxyOverrideLogout": "true"}),
        )
        .await;
        assert_eq!(setting(&app, "customJava").await, json!("console.log(1)"));
        assert_eq!(setting(&app, "authProxyOverrideLogout").await, json!(true));
        assert_eq!(setting(&app, "layout").await, json!("og"));
        change(
            &app,
            json!({"layout": "modern", "modernTheme": "organizr", "modernColorSet": "light"}),
        )
        .await;
        assert_eq!(setting(&app, "layout").await, json!("modern"));
        assert_eq!(setting(&app, "modernColorSet").await, json!("light"));
        // The style sheets go into every page, so only an Admin changes them (D-189). A
        // Co-Admin still reads them, and changes the other settings.
        change(&app, json!({"customCss": "body { margin: 0; }"})).await;
        let answer = call(&app, As::User(&co_admin), "GET", "/config", None).await;
        assert_eq!(answer.data()["customCss"], json!("body { margin: 0; }"));
        let body = json!({"title": "Home"});
        let answer = call(&app, As::User(&co_admin), "PUT", "/config", Some(body)).await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
    })
    .await;
}

#[tokio::test]
async fn html_of_a_trusted_item_is_changed_by_the_admin_only() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let app = installed_app(database);
        let co_admin = seed::logged_in(database, &app, "cora", 1).await;

        // A Co-Admin changes the HTML of an item that is not trusted.
        let body = json!({"customHTML01": "<p>One</p>", "customHTML02": "<p>Two</p>"});
        let answer = call(&app, As::User(&co_admin), "PUT", "/config", Some(body)).await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);

        // Once an Admin trusts item 01, only an Admin changes its HTML (D-131).
        change(&app, json!({"homepageCustomHTML01Trusted": true})).await;
        let body = json!({"customHTML02": "<p>Second</p>", "customHTML01": "<script></script>"});
        let answer = call(&app, As::User(&co_admin), "PUT", "/config", Some(body)).await;
        assert_refused(
            &answer,
            StatusCode::UNAUTHORIZED,
            "Config item: customHTML01 can only be changed by an admin",
        );
        assert_eq!(setting(&app, "customHTML01").await, json!("<p>One</p>"));
        assert_eq!(setting(&app, "customHTML02").await, json!("<p>Two</p>"));

        // The item that is not trusted stays open to the Co-Admin.
        let body = json!({"customHTML02": "<p>Second</p>"});
        let answer = call(&app, As::User(&co_admin), "PUT", "/config", Some(body)).await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);

        change(&app, json!({"customHTML01": "<p>First</p>"})).await;
        assert_eq!(setting(&app, "customHTML01").await, json!("<p>First</p>"));
    })
    .await;
}

#[tokio::test]
async fn login_backend_settings_are_changed_by_the_admin_only() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let app = installed_app(database);
        let co_admin = seed::logged_in(database, &app, "cora", 1).await;

        // The settings that choose and address the service that vouches for a login (D-132).
        for (key, value) in [
            ("authType", json!("both")),
            ("authBackend", json!("jellyfin")),
            ("authBackendHost", json!("ldap://ldap.example.test")),
            ("authBackendHostPrefix", json!("uid=")),
            ("authBackendHostSuffix", json!(",dc=example")),
            ("authBaseDN", json!("dc=example")),
            ("ldapBindUsername", json!("bind")),
            ("ldapBindPassword", json!("secret")),
            ("ldapType", json!("2")),
            ("ldapSSL", json!(true)),
            ("ldapTLS", json!(true)),
            ("plexAdmin", json!("cora")),
            ("ignoreTFALocal", json!(true)),
            ("ignoreTFAIfPlexOAuth", json!(true)),
        ] {
            let body = json!({key: value});
            let answer = call(&app, As::User(&co_admin), "PUT", "/config", Some(body)).await;
            assert_refused(
                &answer,
                StatusCode::UNAUTHORIZED,
                &format!("Config item: {key} can only be changed by an admin"),
            );
        }

        // The addresses of Emby, Jellyfin and the local network are open to a Co-Admin
        // until a login trusts them.
        let open = json!({
            "embyURL": "http://emby.example.test",
            "jellyfinURL": "http://jellyfin.example.test",
            "localIPList": "192.168.1.0/24",
        });
        let answer = call(&app, As::User(&co_admin), "PUT", "/config", Some(open.clone())).await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);

        for (trusting, key) in [
            (json!({"authBackend": "jellyfin"}), "jellyfinURL"),
            (json!({"authBackend": "emby_local"}), "embyURL"),
            (json!({"authBackend": "emby_all"}), "embyURL"),
            (json!({"ignoreTFALocal": true}), "localIPList"),
        ] {
            change(&app, trusting).await;
            let body = json!({key: "http://elsewhere.example.test"});
            let answer = call(&app, As::User(&co_admin), "PUT", "/config", Some(body)).await;
            assert_refused(
                &answer,
                StatusCode::UNAUTHORIZED,
                &format!("Config item: {key} can only be changed by an admin"),
            );
        }
        assert_eq!(setting(&app, "embyURL").await, open["embyURL"]);
        assert_eq!(setting(&app, "jellyfinURL").await, open["jellyfinURL"]);

        // A login through Emby Connect opens no Admin account (D-127), so its server stays
        // open to a Co-Admin, and the Jellyfin address once no login uses it.
        change(&app, json!({"authBackend": "emby_connect"})).await;
        let body = json!({"embyURL": "http://emby2.example.test", "jellyfinURL": "http://j2.example.test"});
        let answer = call(&app, As::User(&co_admin), "PUT", "/config", Some(body)).await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
    })
    .await;
}

#[tokio::test]
async fn openid_connect_settings_are_changed_by_the_admin_only() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let app = installed_app(database);
        let co_admin = seed::logged_in(database, &app, "cora", 1).await;

        // The providers and the groups that an OpenID Connect login gives (D-133).
        for (key, value) in [
            ("oidcEnabled", json!(true)),
            ("oidcAutoCreateUsers", json!(true)),
            ("oidcLinkExistingUsers", json!(true)),
            ("oidcDefaultGroupId", json!("0")),
            ("oidcGroupMappings", json!(r#"{"staff": 0}"#)),
            ("oidcUpdateGroupsOnLogin", json!(true)),
            ("oidcKeycloakEnabled", json!(true)),
            (
                "oidcKeycloakDiscoveryUrl",
                json!("https://idp.example.test/.well-known/openid-configuration"),
            ),
            ("oidcKeycloakClientSecret", json!("secret")),
            ("oidcZitadelGroupClaim", json!("roles")),
        ] {
            let body = json!({"title": "Home", key: value});
            let answer = call(&app, As::User(&co_admin), "PUT", "/config", Some(body)).await;
            assert_refused(
                &answer,
                StatusCode::UNAUTHORIZED,
                &format!("Config item: {key} can only be changed by an admin"),
            );
        }
        assert_eq!(setting(&app, "oidcDefaultGroupId").await, json!("4"));
        assert_eq!(setting(&app, "title").await, json!("Organizr V2"));

        change(
            &app,
            json!({"oidcDefaultGroupId": "3", "oidcEnabled": true}),
        )
        .await;
        assert_eq!(setting(&app, "oidcDefaultGroupId").await, json!("3"));
    })
    .await;
}

#[tokio::test]
async fn health_check_services_are_changed_by_the_admin_only() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let app = installed_app(database);
        let co_admin = seed::logged_in(database, &app, "cora", 1).await;

        // The services get the API key, so only an Admin names them (D-134).
        let services = json!([{
            "Service Name": "Elsewhere",
            "UUID": "a1b2",
            "Internal URL": "http://elsewhere.example.test",
            "Enabled": "true",
        }]);
        let body = json!({"HEALTHCHECKS-all-items": services.clone()});
        let answer = call(&app, As::User(&co_admin), "PUT", "/config", Some(body)).await;
        assert_refused(
            &answer,
            StatusCode::UNAUTHORIZED,
            "Config item: HEALTHCHECKS-all-items can only be changed by an admin",
        );
        assert_eq!(setting(&app, "HEALTHCHECKS-all-items").await, json!(""));

        // The other settings of the plugin send no key, and stay open to a Co-Admin.
        let body = json!({
            "HEALTHCHECKS-enabled": true,
            "HEALTHCHECKS-PingURL": "https://ping.example.test",
            "HEALTHCHECKS-cron-run-schedule": "*/10 * * * *",
        });
        let answer = call(&app, As::User(&co_admin), "PUT", "/config", Some(body)).await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);

        change(&app, json!({"HEALTHCHECKS-all-items": services.clone()})).await;
        assert_eq!(setting(&app, "HEALTHCHECKS-all-items").await, services);
    })
    .await;
}

#[tokio::test]
async fn backup_folder_is_changed_by_the_admin_only() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let app = installed_app(database);
        let co_admin = seed::logged_in(database, &app, "cora", 1).await;
        let folder = tempfile::tempdir().expect("a folder for the test");
        let path = folder.path().display().to_string();

        // The backup routes list, send and delete the *.zip files of that folder (D-183).
        let body = json!({"backupLocation": path.clone()});
        let answer = call(&app, As::User(&co_admin), "PUT", "/config", Some(body)).await;
        assert_refused(
            &answer,
            StatusCode::UNAUTHORIZED,
            "Config item: backupLocation can only be changed by an admin",
        );
        assert_eq!(setting(&app, "backupLocation").await, json!(""));

        // A Co-Admin still sees it.
        let answer = call(&app, As::User(&co_admin), "GET", "/config", None).await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
        assert_eq!(answer.data()["backupLocation"], json!(""));

        change(&app, json!({"backupLocation": path.clone()})).await;
        assert_eq!(setting(&app, "backupLocation").await, json!(path));
    })
    .await;
}

#[tokio::test]
async fn single_sign_on_settings_are_changed_by_the_admin_only() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let app = installed_app(database);
        let co_admin = seed::logged_in(database, &app, "cora", 1).await;

        // The switches that send the password of every login onward (D-135).
        for (key, value) in [
            ("ssoOmbi", json!(true)),
            ("ssoSeerr", json!(true)),
            ("ssoTautulli", json!(true)),
            ("ssoTautulliAuth", json!("0")),
            ("ssoJellyfin", json!(true)),
            ("ssoPetio", json!(true)),
            ("ssoKomga", json!(true)),
            ("ssoKomgaAuth", json!("0")),
            ("ssoPlex", json!(true)),
        ] {
            let body = json!({key: value});
            let answer = call(&app, As::User(&co_admin), "PUT", "/config", Some(body)).await;
            assert_refused(
                &answer,
                StatusCode::UNAUTHORIZED,
                &format!("Config item: {key} can only be changed by an admin"),
            );
        }

        // The addresses stay open to a Co-Admin until single sign-on sends passwords there.
        let addresses = [
            ("ssoOmbi", "ombiURL"),
            ("ssoSeerr", "seerrURL"),
            ("ssoTautulli", "tautulliURL"),
            ("ssoPetio", "petioURL"),
            ("ssoKomga", "komgaURL"),
            ("ssoJellyfin", "jellyfinURL"),
            ("ssoJellyfin", "jellyfinSSOURL"),
        ];
        for (_, key) in addresses {
            let body = json!({key: "http://service.example.test"});
            let answer = call(&app, As::User(&co_admin), "PUT", "/config", Some(body)).await;
            assert_eq!(answer.status, StatusCode::OK, "{key}: {}", answer.body);
        }
        for (switch, key) in addresses {
            change(&app, json!({switch: true})).await;
            let body = json!({key: "http://elsewhere.example.test"});
            let answer = call(&app, As::User(&co_admin), "PUT", "/config", Some(body)).await;
            assert_refused(
                &answer,
                StatusCode::UNAUTHORIZED,
                &format!("Config item: {key} can only be changed by an admin"),
            );
            assert_eq!(
                setting(&app, key).await,
                json!("http://service.example.test")
            );
        }
    })
    .await;
}

#[tokio::test]
async fn key_that_is_no_setting_and_value_that_does_not_fit_are_refused() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let app = installed_app(database);

        let unknown = json!({"title": "Home", "noSuchSetting": 1});
        let answer = call(&app, As::Admin, "PUT", "/config", Some(unknown)).await;
        assert_refused(
            &answer,
            StatusCode::UNPROCESSABLE_ENTITY,
            "Config item: noSuchSetting is not a setting",
        );
        // Keys of the PHP configuration file are no settings, nor are the settings that
        // were removed (D-236).
        for key in [
            "organizrHash",
            "dbName",
            "driver",
            "configVersion",
            "lockScreen",
            "gaTrackingID",
            "CHAT-secret",
        ] {
            let answer = call(&app, As::Admin, "PUT", "/config", Some(json!({key: "x"}))).await;
            assert_refused(
                &answer,
                StatusCode::UNPROCESSABLE_ENTITY,
                &format!("Config item: {key} is not a setting"),
            );
        }

        let wrong = [
            ("rememberMeDays", json!("soon")),
            ("rememberMeDays", json!("-1")),
            ("rememberMeDays", json!("")),
            ("rememberMeDays", json!(true)),
            ("matchUserAgents", json!("yes")),
            ("matchUserAgents", json!(1)),
            ("matchUserAgents", Value::Null),
            ("title", json!(42)),
            ("title", json!(["Home"])),
            ("unsortedTabs", json!("left")),
            ("ignoredNewsIds", json!("4")),
            ("plexToken", json!(["a-token"])),
        ];
        for (key, value) in wrong {
            let body = json!({"description": "Changed", key: value.clone()});
            let answer = call(&app, As::Admin, "PUT", "/config", Some(body)).await;
            assert_refused(
                &answer,
                StatusCode::UNPROCESSABLE_ENTITY,
                &format!("Config item: {key} is not valid"),
            );
            assert!(!answer.body.contains("a-token"), "{}", answer.body);
        }

        // Nothing of a refused request is stored.
        assert_eq!(setting(&app, "title").await, json!("Organizr V2"));
        assert_eq!(
            setting(&app, "description").await,
            json!("Organizr - Accept no others")
        );
        assert_eq!(rows(database).await, BTreeMap::new());
    })
    .await;
}

#[tokio::test]
async fn request_without_settings_changes_nothing() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let app = installed_app(database);

        // PHP answers the first of these with an error page.
        for body in [
            None,
            Some(json!({})),
            Some(json!([1, 2])),
            Some(json!("title")),
        ] {
            let answer = call(&app, As::Admin, "PUT", "/config", body).await;
            assert_refused(&answer, StatusCode::CONFLICT, "No data submitted");
        }
        // The form key alone is taken, and it is no setting.
        change(&app, json!({"formKey": "anything"})).await;
        assert_eq!(rows(database).await, BTreeMap::new());
    })
    .await;
}

#[tokio::test]
async fn values_are_stored_in_the_form_of_the_php_application() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let app = installed_app(database);

        change(
            &app,
            json!({
                "rememberMeDays": 30,
                "loginAttempts": "9",
                "matchUserAgents": "true",
                "hideRegistration": true,
                "ignoredNewsIds": [4, 7],
                "unsortedTabs": "bottom",
                "customCss": null,
            }),
        )
        .await;

        // A number that PHP keeps as text comes back as text.
        assert_eq!(setting(&app, "rememberMeDays").await, json!("30"));
        assert_eq!(setting(&app, "loginAttempts").await, json!("9"));
        assert_eq!(setting(&app, "matchUserAgents").await, json!(true));
        assert_eq!(setting(&app, "hideRegistration").await, json!(true));
        assert_eq!(setting(&app, "ignoredNewsIds").await, json!([4, 7]));
        assert_eq!(setting(&app, "unsortedTabs").await, json!("bottom"));
        assert_eq!(setting(&app, "customCss").await, json!(""));
    })
    .await;
}

#[tokio::test]
async fn change_is_used_at_once_and_is_still_there_after_a_restart() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let app = installed_app(database);

        change(&app, json!({"title": "Home", "unsortedTabs": "bottom"})).await;

        let launch = call(&app, As::Guest, "GET", "/launch", None).await;
        assert_eq!(launch.data()["appearance"]["title"], json!("Home"));
        assert_eq!(
            launch.data()["settings"]["misc"]["unsortedTabs"],
            json!("bottom")
        );
        // What another start of the server reads from the database. The large `Settings`
        // value is not kept, so the future of the test stays small.
        let title = {
            let (stored, problems) = stored_settings(database, &seed::secrets())
                .await
                .expect("the settings can be read");
            assert_eq!(problems, []);
            stored.title
        };
        assert_eq!(title, "Home");
        assert_eq!(
            rows(database).await,
            BTreeMap::from([
                ("title".to_owned(), "\"Home\"".to_owned()),
                ("unsortedTabs".to_owned(), "\"bottom\"".to_owned()),
            ])
        );

        // A setting that gets its default has no row any more.
        change(&app, json!({"title": "Organizr V2"})).await;
        assert_eq!(
            rows(database).await.keys().collect::<Vec<_>>(),
            ["unsortedTabs"]
        );
        assert_eq!(setting(&app, "title").await, json!("Organizr V2"));
    })
    .await;
}

#[tokio::test]
async fn secret_is_stored_sealed_and_kept_when_the_form_sends_it_back() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let app = installed_app(database);

        change(&app, json!({"plexToken": "a-plex-token", "title": "Home"})).await;

        let stored = rows(database).await;
        let sealed: String =
            serde_json::from_str(&stored["plexToken"]).expect("the stored value is JSON text");
        assert!(sealed.starts_with(PREFIX), "{sealed}");
        assert!(!stored["plexToken"].contains("a-plex-token"));
        assert_eq!(
            seed::secrets()
                .open("plexToken", &sealed)
                .expect("it opens"),
            "a-plex-token"
        );
        assert_eq!(setting(&app, "plexToken").await, json!(SECURE));

        // A form sends back what it was shown. That is no new value.
        change(&app, json!({"plexToken": SECURE, "title": "Home again"})).await;
        assert_eq!(rows(database).await["plexToken"], stored["plexToken"]);
        assert_eq!(setting(&app, "title").await, json!("Home again"));
        // Only the field is kept, so the large `Settings` value stays out of the future.
        let plex_token = {
            let (settings, _) = stored_settings(database, &seed::secrets())
                .await
                .expect("the settings can be read");
            settings.plex_token
        };
        assert_eq!(plex_token, "a-plex-token");

        // For a setting that is no secret, the same text is a value like every other.
        change(&app, json!({"description": SECURE})).await;
        assert_eq!(setting(&app, "description").await, json!(SECURE));

        // An empty value takes the secret away.
        change(&app, json!({"plexToken": ""})).await;
        assert_eq!(setting(&app, "plexToken").await, json!(""));
        assert!(!rows(database).await.contains_key("plexToken"));
    })
    .await;
}

#[tokio::test]
async fn co_admin_enters_the_secret_again_with_a_new_address() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let app = installed_app(database);
        let co_admin = seed::logged_in(database, &app, "cora", 1).await;
        let put =
            async |body: Value| call(&app, As::User(&co_admin), "PUT", "/config", Some(body)).await;
        change(
            &app,
            json!({
                "sonarrURL": "http://sonarr.lan:8989",
                "sonarrToken": "the-sonarr-key",
                "ombiURL": "http://ombi.lan",
                "ombiToken": "the-ombi-key",
                "ombiFallbackPassword": "the-ombi-password",
            }),
        )
        .await;

        // A new address without the key would send the key to that address (D-191).
        for body in [
            json!({"sonarrURL": "http://elsewhere.example", "title": "Home"}),
            json!({"sonarrURL": "http://elsewhere.example", "sonarrToken": SECURE}),
        ] {
            let answer = put(body).await;
            assert_refused(
                &answer,
                StatusCode::UNPROCESSABLE_ENTITY,
                "Config item: sonarrToken must be entered again when sonarrURL changes",
            );
        }
        // Each secret of the service is needed.
        let body = json!({"ombiURL": "http://elsewhere.example", "ombiToken": "a-new-key"});
        assert_refused(
            &put(body).await,
            StatusCode::UNPROCESSABLE_ENTITY,
            "Config item: ombiFallbackPassword must be entered again when ombiURL changes",
        );
        assert_eq!(
            setting(&app, "sonarrURL").await,
            json!("http://sonarr.lan:8989")
        );
        assert_eq!(setting(&app, "ombiURL").await, json!("http://ombi.lan"));
        assert_eq!(setting(&app, "title").await, json!("Organizr V2"));

        // The same address, a service without a stored secret, or the address with its
        // secrets, is taken.
        for body in [
            json!({"sonarrURL": "http://sonarr.lan:8989", "sonarrToken": SECURE}),
            json!({"radarrURL": "http://radarr.example"}),
            json!({"sonarrURL": "http://sonarr.example", "sonarrToken": "a-new-key"}),
            json!({"ombiURL": "http://ombi.example", "ombiToken": "", "ombiFallbackPassword": "x"}),
        ] {
            let answer = put(body.clone()).await;
            assert_eq!(answer.status, StatusCode::OK, "{body}: {}", answer.body);
        }
        assert_eq!(
            setting(&app, "sonarrURL").await,
            json!("http://sonarr.example")
        );
        // Only the field is kept, so the large `Settings` value stays out of the future.
        let sonarr_token = {
            let (settings, _) = stored_settings(database, &seed::secrets())
                .await
                .expect("the settings can be read");
            settings.sonarr_token
        };
        assert_eq!(sonarr_token, "a-new-key");

        // The Admin changes the address alone.
        change(&app, json!({"sonarrURL": "http://sonarr.lan"})).await;
        assert_eq!(setting(&app, "sonarrURL").await, json!("http://sonarr.lan"));
    })
    .await;
}

#[tokio::test]
async fn geometrikks_key_is_sealed_and_needs_entering_again_with_a_new_address() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let app = installed_app(database);
        let co_admin = seed::logged_in(database, &app, "cora", 1).await;
        change(
            &app,
            json!({
                "geoMetrikksURL": "http://geometrikks.lan:8080",
                "geoMetrikksApiKey": "the-geometrikks-key",
            }),
        )
        .await;

        // The key is stored sealed and shown masked (D-215).
        let stored = rows(database).await;
        let sealed: String = serde_json::from_str(&stored["geoMetrikksApiKey"])
            .expect("the stored value is JSON text");
        assert!(sealed.starts_with(PREFIX), "{sealed}");
        assert!(!stored["geoMetrikksApiKey"].contains("the-geometrikks-key"));
        assert_eq!(setting(&app, "geoMetrikksApiKey").await, json!(SECURE));

        // A Co-Admin who changes the address enters the key again (D-191).
        let answer = call(
            &app,
            As::User(&co_admin),
            "PUT",
            "/config",
            Some(json!({"geoMetrikksURL": "http://elsewhere.example"})),
        )
        .await;
        assert_refused(
            &answer,
            StatusCode::UNPROCESSABLE_ENTITY,
            "Config item: geoMetrikksApiKey must be entered again when geoMetrikksURL changes",
        );
        assert_eq!(
            setting(&app, "geoMetrikksURL").await,
            json!("http://geometrikks.lan:8080")
        );

        // The Admin changes the address alone and keeps the key.
        change(
            &app,
            json!({"geoMetrikksURL": "http://geometrikks.example"}),
        )
        .await;
        let (settings, _) = stored_settings(database, &seed::secrets())
            .await
            .expect("the settings can be read");
        assert_eq!(settings.geo_metrikks_api_key, "the-geometrikks-key");
    })
    .await;
}

#[tokio::test]
async fn shelfmark_key_is_sealed_and_needs_entering_again_with_a_new_address() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let app = installed_app(database);
        let co_admin = seed::logged_in(database, &app, "cora", 1).await;
        change(
            &app,
            json!({
                "shelfmarkURL": "http://shelfmark.lan:8084",
                "shelfmarkToken": "the-shelfmark-admin-key",
            }),
        )
        .await;

        // The admin key of Shelfmark is stored sealed and shown masked (D-227).
        let stored = rows(database).await;
        let sealed: String =
            serde_json::from_str(&stored["shelfmarkToken"]).expect("the stored value is JSON text");
        assert!(sealed.starts_with(PREFIX), "{sealed}");
        assert!(!stored["shelfmarkToken"].contains("the-shelfmark-admin-key"));
        assert_eq!(setting(&app, "shelfmarkToken").await, json!(SECURE));

        // A Co-Admin who changes the address enters the key again (D-191).
        let answer = call(
            &app,
            As::User(&co_admin),
            "PUT",
            "/config",
            Some(json!({"shelfmarkURL": "http://elsewhere.example"})),
        )
        .await;
        assert_refused(
            &answer,
            StatusCode::UNPROCESSABLE_ENTITY,
            "Config item: shelfmarkToken must be entered again when shelfmarkURL changes",
        );
    })
    .await;
}

#[tokio::test]
async fn quven_key_is_sealed_and_needs_entering_again_with_a_new_address() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let app = installed_app(database);
        let co_admin = seed::logged_in(database, &app, "cora", 1).await;
        change(
            &app,
            json!({
                "quvenURL": "http://quven.lan:5181",
                "quvenToken": "qvn_the-quven-integration-key",
            }),
        )
        .await;

        // The integration key of Quven is stored sealed and shown masked (D-228).
        let stored = rows(database).await;
        let sealed: String =
            serde_json::from_str(&stored["quvenToken"]).expect("the stored value is JSON text");
        assert!(sealed.starts_with(PREFIX), "{sealed}");
        assert!(!stored["quvenToken"].contains("qvn_the-quven-integration-key"));
        assert_eq!(setting(&app, "quvenToken").await, json!(SECURE));

        // A Co-Admin who changes the address enters the key again (D-191).
        let answer = call(
            &app,
            As::User(&co_admin),
            "PUT",
            "/config",
            Some(json!({"quvenURL": "http://elsewhere.example"})),
        )
        .await;
        assert_refused(
            &answer,
            StatusCode::UNPROCESSABLE_ENTITY,
            "Config item: quvenToken must be entered again when quvenURL changes",
        );
    })
    .await;
}

#[tokio::test]
async fn new_api_key_works_at_once_and_the_old_one_does_not() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let app = installed_app(database);
        let new_key = "abcdefghij0123456789";

        // A key is compared byte by byte, so a key of 20 characters that are not all
        // ASCII would never work.
        for wrong in [
            "short",
            "abcdefghij01234567890",
            "",
            "\u{e4}bcdefghij0123456789",
        ] {
            let answer = call(
                &app,
                As::Admin,
                "PUT",
                "/config",
                Some(json!({"organizrAPI": wrong})),
            )
            .await;
            assert_refused(
                &answer,
                StatusCode::UNPROCESSABLE_ENTITY,
                "Config item: organizrAPI must have 20 characters",
            );
        }
        change(&app, json!({"organizrAPI": new_key})).await;

        let with_old = call(&app, As::Admin, "GET", "/config/title", None).await;
        assert_refused(&with_old, StatusCode::UNAUTHORIZED, "Not Authorized");
        let headers = [("token", new_key)];
        let request =
            organizr_testkit::http::request("GET", "/api/v2/config/organizrAPI", &headers, "");
        let with_new = organizr_testkit::http::send(&app, request).await;
        assert_eq!(with_new.status, StatusCode::OK, "{}", with_new.body);
        assert_eq!(with_new.data(), json!(new_key));
        assert!(!rows(database).await["organizrAPI"].contains(new_key));
    })
    .await;
}

#[tokio::test]
async fn id_of_the_install_cannot_be_changed() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let app = installed_app(database);

        let body = json!({"uuid": "00000000-0000-4000-8000-000000000000"});
        let answer = call(&app, As::Admin, "PUT", "/config", Some(body)).await;

        assert_refused(
            &answer,
            StatusCode::UNPROCESSABLE_ENTITY,
            "Config item: uuid cannot be changed",
        );
        assert_eq!(setting(&app, "uuid").await, json!(seed::INSTALL_ID));
    })
    .await;
}

#[tokio::test]
async fn registration_password_is_stored_as_a_hash_and_works() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let app = installed_app(database);
        let register = async |name: &str, password: &str| {
            let body = json!({
                "username": name,
                "password": "the password of the new user",
                "email": format!("{name}@example.com"),
                "registrationPassword": password,
            });
            call(&app, As::Guest, "POST", "/users/register", Some(body)).await
        };

        let too_long = json!({"registrationPassword": "x".repeat(201)});
        let answer = call(&app, As::Admin, "PUT", "/config", Some(too_long)).await;
        assert_refused(
            &answer,
            StatusCode::CONFLICT,
            "String is over limit of: 200",
        );

        change(&app, json!({"registrationPassword": "let them in"})).await;
        assert_eq!(setting(&app, "registrationPassword").await, json!(SECURE));
        let stored = &rows(database).await["registrationPassword"];
        assert!(
            !stored.contains("let them in") && !stored.contains("$argon2"),
            "{stored}"
        );
        assert_eq!(register("abe", "let them in").await.status, StatusCode::OK);
        assert_eq!(
            register("bea", "let me in").await.status,
            StatusCode::UNAUTHORIZED
        );

        // Without a registration password, nobody registers.
        change(&app, json!({"registrationPassword": ""})).await;
        assert_eq!(setting(&app, "registrationPassword").await, json!(""));
        assert!(!rows(database).await.contains_key("registrationPassword"));
        assert_eq!(
            register("cy", "let them in").await.status,
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            register("cy", "").await.status,
            StatusCode::UNPROCESSABLE_ENTITY
        );
    })
    .await;
}

#[tokio::test]
async fn search_without_a_term_finds_every_setting() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let app = installed_app(database);

        let everything = call(&app, As::Admin, "GET", "/config", None).await;
        let found = call(&app, As::Admin, "GET", "/config/search", None).await;

        assert_eq!(found.status, StatusCode::OK, "{}", found.body);
        assert_eq!(found.message(), json!("Search results for term: "));
        assert_eq!(found.data(), everything.data());
        assert!(
            found
                .data()
                .as_object()
                .is_some_and(|settings| settings.len() > 850)
        );
        // The keys are sorted, capital letters first.
        let data = everything.data();
        let keys: Vec<&String> = data.as_object().expect("an object").keys().collect();
        let mut sorted = keys.clone();
        sorted.sort_unstable();
        assert_eq!(keys, sorted);
        assert_eq!(
            keys.first().map(|key| key.as_str()),
            Some("BOOKMARK-enabled")
        );
    })
    .await;
}

#[tokio::test]
async fn two_changes_at_the_same_time_are_both_kept() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let app = installed_app(database);

        let (first, second) = tokio::join!(
            call(
                &app,
                As::Admin,
                "PUT",
                "/config",
                Some(json!({"title": "Home"}))
            ),
            call(
                &app,
                As::Admin,
                "PUT",
                "/config",
                Some(json!({"description": "My server"}))
            ),
        );

        assert_eq!(first.status, StatusCode::OK, "{}", first.body);
        assert_eq!(second.status, StatusCode::OK, "{}", second.body);
        assert_eq!(setting(&app, "title").await, json!("Home"));
        assert_eq!(setting(&app, "description").await, json!("My server"));
        assert_eq!(rows(database).await.len(), 2);
    })
    .await;
}

#[tokio::test]
async fn the_form_routes_of_php_are_unknown() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        // The settings pages draw their forms from the definitions of the web application,
        // so PHP's form routes are not built (D-96).
        let app = installed_app(database);
        for path in [
            "/settings/appearance",
            "/settings/plugin",
            "/settings/theme",
            "/settings/main",
            "/settings/sso",
            "/settings/homepage",
            "/settings/homepage/plex",
            "/settings/homepage/plex/debug",
            "/plugins/bookmark/settings",
            "/plugins/chat/settings",
            "/plugins/healthchecks/settings",
            "/plugins/invites/settings",
            "/plugins/php-mailer/settings",
            "/plugins/speedtest/settings",
            "/plugins/plexlibraries/settings",
            // The HTML of the bookmark settings of PHP is not built either (D-68 (9)).
            "/plugins/bookmark/settings_tab_editor_bookmark_tabs",
            "/plugins/bookmark/settings_tab_editor_bookmark_categories",
        ] {
            let answer = call(&app, As::Admin, "GET", path, None).await;
            assert_eq!(
                answer.status,
                StatusCode::NOT_FOUND,
                "{path}: {}",
                answer.body
            );
            assert_eq!(
                answer.message(),
                json!("Endpoint Not Found or Defined"),
                "{path}"
            );
        }
    })
    .await;
}
