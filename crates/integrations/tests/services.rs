//! The clients of the integrations against stand-ins for the services: what goes over
//! the wire, and what comes back.

#![allow(
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    reason = "helper functions of a test file may panic; the lint settings only exempt test functions"
)]

use std::time::Duration;

use organizr_integrations::http::{Outbound, user_agent};
use organizr_integrations::plex::{PlexError, PlexTv};
use organizr_integrations::sso::{
    Fallback, JellyfinSession, Login, TautulliInstall, TautulliSession, jellyfin_session,
    komga_token, ombi_token, petio_token, seerr_session, tautulli_sessions,
};
use organizr_testkit::services::{
    self, JELLYFIN_SERVER_ID, KOMGA_MASTER_PASSWORD, KOMGA_ROBIN, LOCAL_ACCOUNT, OWNER_TOKEN,
    PLEX_USERS, SERVER_ID, StandIn, TAUTULLI_API_KEY,
};

const TIMEOUT: Duration = Duration::from_secs(10);
const CLIENT_ID: &str = "5d0c6f0e-made-up-install";

fn outbound() -> Outbound {
    Outbound::new().expect("the client can be built")
}

async fn plex() -> (PlexTv, StandIn) {
    let stand_in = services::plex_tv().await;
    (PlexTv::new(outbound(), &stand_in.url()), stand_in)
}

fn login(plex_token: Option<&str>) -> Login<'_> {
    Login {
        username: "robin",
        email: "robin@example.com",
        password: "the password of robin in organizr",
        plex_token,
        client_ip: "203.0.113.9",
        user_agent: Some("Browser/1.0"),
    }
}

const FALLBACK: Fallback<'static> = Fallback {
    user: LOCAL_ACCOUNT.0,
    password: LOCAL_ACCOUNT.2,
};

#[tokio::test]
async fn plex_login_sends_the_form_of_the_service_and_reads_the_account() {
    let (plex, stand_in) = plex().await;
    let robin = &PLEX_USERS[1];

    let account = plex
        .sign_in(CLIENT_ID, "ROBIN@example.com", robin.password)
        .await
        .expect("the service answers")
        .expect("the login is right");

    assert_eq!(account.username, "Robin");
    assert_eq!(account.email, "robin@example.com");
    assert_eq!(account.token, robin.token);
    assert_eq!(
        account.image.as_deref(),
        Some("https://plex.tv/users/robin/avatar")
    );
    let seen = &stand_in.seen()[0];
    assert_eq!(
        (seen.method.as_str(), seen.path.as_str()),
        ("POST", "/users/sign_in.json")
    );
    assert_eq!(seen.header("x-plex-client-identifier"), Some(CLIENT_ID));
    assert_eq!(seen.header("x-plex-product"), Some("Organizr"));
    assert_eq!(seen.header("user-agent"), Some(user_agent().as_str()));
    assert_eq!(seen.form()["user[login]"], "ROBIN@example.com");
    assert_eq!(seen.form()["user[password]"], robin.password);

    let wrong = plex.sign_in(CLIENT_ID, "robin", "not the password").await;
    assert_eq!(wrong.expect("the service answers"), None);
}

#[tokio::test]
async fn plex_token_names_its_account() {
    let (plex, stand_in) = plex().await;

    let account = plex
        .account(PLEX_USERS[2].token)
        .await
        .expect("the service answers")
        .expect("the token is known");

    assert_eq!(account.username, "pat");
    assert_eq!(account.email, "Pat@Example.com");
    assert_eq!(
        stand_in.seen()[0].header("x-plex-token"),
        Some(PLEX_USERS[2].token)
    );
    assert_eq!(
        plex.account("no-such-token").await.expect("it answers"),
        None
    );
    // An empty token is not sent.
    assert_eq!(plex.account("").await.expect("no request is needed"), None);
    assert_eq!(stand_in.seen().len(), 2);
}

#[tokio::test]
async fn friend_of_the_owner_is_found_with_the_token_of_the_owner() {
    let (plex, stand_in) = plex().await;

    assert!(
        plex.is_friend(OWNER_TOKEN, "robin", None)
            .await
            .expect("it answers")
    );
    assert!(
        plex.is_friend(OWNER_TOKEN, "pat@example.com", None)
            .await
            .expect("it answers")
    );
    assert!(
        !plex
            .is_friend(OWNER_TOKEN, "stranger", None)
            .await
            .expect("it answers")
    );
    // The strict check: the server of the install must be shared with the friend.
    assert!(
        plex.is_friend(OWNER_TOKEN, "robin", Some(SERVER_ID))
            .await
            .expect("it answers")
    );
    assert!(
        !plex
            .is_friend(OWNER_TOKEN, "pat", Some(SERVER_ID))
            .await
            .expect("it answers")
    );
    assert_eq!(stand_in.seen()[0].path, "/api/users");
    assert_eq!(stand_in.seen()[0].header("x-plex-token"), Some(OWNER_TOKEN));

    // A token that is not the one of the owner, and no token at all.
    let refused = plex.is_friend("another-token", "robin", None).await;
    assert!(
        matches!(refused, Err(PlexError::Status(401))),
        "{refused:?}"
    );
    assert!(
        !plex
            .is_friend("", "robin", None)
            .await
            .expect("no request is needed")
    );
}

#[tokio::test]
async fn servers_of_the_owner_are_listed() {
    let (plex, stand_in) = plex().await;

    let servers = plex
        .servers(OWNER_TOKEN)
        .await
        .expect("the service answers");

    assert_eq!(servers.len(), 2);
    assert_eq!(servers[0].machine_identifier, SERVER_ID);
    assert!(servers[0].owned && !servers[1].owned);
    assert_eq!(
        stand_in.seen()[0].header("x-plex-client-identifier"),
        Some("01010101-10101010")
    );
}

#[tokio::test]
async fn service_that_is_away_is_an_error_and_no_wrong_login() {
    let stand_in = services::plex_tv().await;
    let url = stand_in.url();
    drop(stand_in);
    tokio::time::sleep(Duration::from_millis(50)).await;
    let plex = PlexTv::new(outbound(), &url);

    let result = plex.sign_in(CLIENT_ID, "robin", "a password").await;

    assert!(
        matches!(result, Err(PlexError::Unreachable(_))),
        "{result:?}"
    );
}

#[tokio::test]
async fn plex_finds_the_id_of_an_invite_by_its_address_and_adds_it_to_the_home() {
    let (plex, stand_in) = plex().await;

    let id = plex
        .requested_invite_id(OWNER_TOKEN, "ROBIN@example.com")
        .await
        .expect("plex.tv answers");
    assert_eq!(id.as_deref(), Some("5550001"));
    let none = plex
        .requested_invite_id(OWNER_TOKEN, "nobody@example.com")
        .await
        .expect("plex.tv answers");
    assert_eq!(none, None);

    plex.add_to_home(OWNER_TOKEN, "robin@example.com")
        .await
        .expect("the account is invited to the home");
    let seen = stand_in.seen().pop().expect("a request");
    assert_eq!(
        seen.path,
        "/api/home/users?invitedEmail=robin%40example.com&skipFriendship=1"
    );
    // The token goes in a header, not in the address as in PHP.
    assert_eq!(seen.header("x-plex-token"), Some(OWNER_TOKEN));
    assert!(
        plex.add_to_home("a wrong token", "robin@example.com")
            .await
            .is_err()
    );
}

#[tokio::test]
async fn plex_lists_the_shares_with_their_libraries_and_changes_one() {
    let (plex, stand_in) = plex().await;

    let shares = plex
        .shared_servers(OWNER_TOKEN, SERVER_ID)
        .await
        .expect("plex.tv answers");

    assert_eq!(shares.len(), 2);
    let robin = &shares[0];
    assert_eq!(robin.id, "9001");
    assert_eq!(robin.username, "Robin");
    assert_eq!(robin.email, "robin@example.com");
    let libraries: Vec<(&str, &str, bool)> = robin
        .libraries
        .iter()
        .map(|library| (library.id.as_str(), library.title.as_str(), library.shared))
        .collect();
    assert_eq!(
        libraries,
        [
            ("7001", "Films", true),
            ("7002", "Shows", false),
            ("7003", "Music", false)
        ]
    );
    // The token of the share is never read into the list.
    assert!(!format!("{shares:?}").contains("secret-of-robin"));

    plex.update_share(OWNER_TOKEN, SERVER_ID, "9001", &["7001", "7002"])
        .await
        .expect("plex.tv takes the change");
    let seen = stand_in.seen().pop().expect("a request");
    assert_eq!(seen.method, "PUT");
    assert_eq!(
        seen.path,
        "/api/servers/made-up-server-one/shared_servers/9001"
    );
    assert_eq!(
        seen.json(),
        serde_json::json!({
            "server_id": SERVER_ID,
            "shared_server": {"library_section_ids": [7001, 7002]},
        })
    );
    assert!(
        plex.update_share(OWNER_TOKEN, SERVER_ID, "1234", &[])
            .await
            .is_err()
    );
}

#[tokio::test]
async fn ombi_gives_a_token_for_a_plex_token_or_for_the_fallback_account() {
    let stand_in = services::ombi().await;
    let http = outbound();
    let url = stand_in.url();

    let token = ombi_token(&http, &url, login(Some(PLEX_USERS[1].token)), None, TIMEOUT).await;
    assert_eq!(token.as_deref(), Some("ombi-token-of-robin"));
    let seen = &stand_in.seen()[0];
    assert_eq!(seen.path, "/api/v1/Token/plextoken");
    assert_eq!(seen.json()["plexToken"], PLEX_USERS[1].token);
    // The password of the user is not sent with a Plex token.
    assert_eq!(seen.json()["password"], "");
    assert_eq!(seen.header("x-forwarded-for"), Some("203.0.113.9"));

    // Without a Plex token: the name and the password, which Ombi does not know here.
    let none = ombi_token(&http, &url, login(None), None, TIMEOUT).await;
    assert_eq!(none, None);
    let seen = &stand_in.seen()[1];
    assert_eq!(seen.path, "/api/v1/Token");
    assert_eq!(seen.json()["username"], "robin");
    assert_eq!(seen.json()["password"], "the password of robin in organizr");

    // The fallback account is tried after the user.
    let stranger = login(Some(PLEX_USERS[3].token));
    let token = ombi_token(&http, &url, stranger, Some(FALLBACK), TIMEOUT).await;
    assert_eq!(token.as_deref(), Some("ombi-token-of-fallback"));
    let last = stand_in.seen().pop().expect("a request was sent");
    assert_eq!(last.path, "/api/v1/Token");
    assert_eq!(last.json()["username"], LOCAL_ACCOUNT.0);
}

#[tokio::test]
async fn jellyfin_gives_the_login_of_its_web_client() {
    let stand_in = services::jellyfin().await;
    let http = outbound();
    let url = stand_in.url();
    let address = "https://organizr.example.com/jellyfin";

    let session = jellyfin_session(&http, &url, address, login(None), TIMEOUT)
        .await
        .expect("Jellyfin knows robin");

    let seen = &stand_in.seen()[0];
    assert_eq!(seen.json()["Username"], "robin");
    assert_eq!(seen.json()["Pw"], "the password of robin in organizr");
    assert_eq!(seen.header("x-forwarded-for"), Some("203.0.113.9"));
    // Jellyfin 12 refuses the device in `X-Emby-Authorization` (D-99).
    let device = seen.header("authorization").expect("the device is named");
    assert!(device.contains("DeviceId=\"Organizr_SSO\""), "{device}");
    let JellyfinSession {
        user_key,
        user,
        credentials,
    } = session;
    assert_eq!(
        user_key,
        format!("user-jellyfin-user-robin-{JELLYFIN_SERVER_ID}")
    );
    let user: serde_json::Value = serde_json::from_str(&user).expect("JSON");
    assert_eq!(user["Name"], "Robin");
    let credentials: serde_json::Value = serde_json::from_str(&credentials).expect("JSON");
    assert_eq!(
        credentials,
        serde_json::json!({"Servers": [{
            "ManualAddress": address,
            "Id": JELLYFIN_SERVER_ID,
            "UserId": "jellyfin-user-robin",
            "AccessToken": "jellyfin-token-of-robin",
        }]})
    );

    // A password that Jellyfin does not take gives no session.
    let wrong = Login {
        password: "another password",
        ..login(None)
    };
    assert_eq!(
        jellyfin_session(&http, &url, address, wrong, TIMEOUT).await,
        None
    );
}

#[tokio::test]
async fn petio_gives_a_token_for_a_plex_token_or_for_the_fallback_account() {
    let stand_in = services::petio().await;
    let http = outbound();
    let url = stand_in.url();

    let token = petio_token(&http, &url, login(Some(PLEX_USERS[1].token)), None, TIMEOUT).await;
    assert_eq!(token.as_deref(), Some("petio-token-of-robin"));
    let seen = &stand_in.seen()[0];
    assert_eq!(seen.path, "/api/login/plex_login");
    assert_eq!(seen.json()["token"], PLEX_USERS[1].token);
    // The name and the password are empty with a Plex token, as in PHP.
    assert_eq!(seen.json()["user"]["password"], "");
    assert_eq!(seen.json()["user"]["type"], 1);
    assert_eq!(seen.json()["authToken"], false);
    assert_eq!(seen.header("x-forwarded-for"), Some("203.0.113.9"));

    // Without a Plex token: the name and the password, which Petio does not know here.
    let none = petio_token(&http, &url, login(None), None, TIMEOUT).await;
    assert_eq!(none, None);
    let seen = &stand_in.seen()[1];
    assert_eq!(seen.path, "/api/login");
    assert_eq!(seen.json()["user"]["username"], "robin");
    assert_eq!(
        seen.json()["user"]["password"],
        "the password of robin in organizr"
    );

    // The fallback account is tried after the user, with its name and password.
    let token = petio_token(&http, &url, login(None), Some(FALLBACK), TIMEOUT).await;
    assert_eq!(token.as_deref(), Some("petio-token-of-fallback"));
    let last = stand_in.seen().pop().expect("a request was sent");
    assert_eq!(last.path, "/api/login");
    assert_eq!(last.json()["token"], serde_json::Value::Null);
}

#[tokio::test]
async fn komga_gives_its_session_token_for_the_email_and_the_password() {
    let stand_in = services::komga().await;
    let http = outbound();
    let url = stand_in.url();
    let robin = Fallback {
        user: KOMGA_ROBIN.0,
        password: KOMGA_ROBIN.1,
    };

    let token = komga_token(&http, &url, robin, None, TIMEOUT).await;
    assert_eq!(token.as_deref(), Some("komga-session-of-robin"));
    let seen = &stand_in.seen()[0];
    assert_eq!(seen.path, "/api/v2/users/me");
    assert_eq!(seen.header("x-auth-token"), Some("organizrSSO"));

    // A wrong password gives nothing, and then the fallback account is tried.
    let wrong = Fallback {
        user: KOMGA_ROBIN.0,
        password: "another password",
    };
    assert_eq!(komga_token(&http, &url, wrong, None, TIMEOUT).await, None);
    let fallback = Fallback {
        user: LOCAL_ACCOUNT.1,
        password: LOCAL_ACCOUNT.2,
    };
    let token = komga_token(&http, &url, wrong, Some(fallback), TIMEOUT).await;
    assert_eq!(token.as_deref(), Some("komga-session-of-fallback"));

    // The master password works as the password of the account.
    let master = Fallback {
        user: KOMGA_ROBIN.0,
        password: KOMGA_MASTER_PASSWORD,
    };
    let token = komga_token(&http, &url, master, None, TIMEOUT).await;
    assert_eq!(token.as_deref(), Some("komga-session-of-robin"));
}

#[tokio::test]
async fn seerr_gives_its_session_cookie() {
    let stand_in = services::seerr().await;
    let http = outbound();
    let url = stand_in.url();

    let session = seerr_session(&http, &url, login(Some(PLEX_USERS[1].token)), None, TIMEOUT).await;
    // The value of the cookie, decoded, as the browser must send it back.
    assert_eq!(
        session.as_deref(),
        Some("s:seerr-session-of-robin.sig+nature")
    );
    let seen = &stand_in.seen()[0];
    assert_eq!(seen.path, "/api/v1/auth/plex");
    assert_eq!(seen.json()["authToken"], PLEX_USERS[1].token);

    // Without a Plex token, the e-mail address and the password are sent.
    let none = seerr_session(&http, &url, login(None), None, TIMEOUT).await;
    assert_eq!(none, None);
    let seen = &stand_in.seen()[1];
    assert_eq!(seen.path, "/api/v1/auth/local");
    assert_eq!(seen.json()["email"], "robin@example.com");

    let fallback = Fallback {
        user: LOCAL_ACCOUNT.1,
        password: LOCAL_ACCOUNT.2,
    };
    let session = seerr_session(&http, &url, login(None), Some(fallback), TIMEOUT).await;
    assert_eq!(
        session.as_deref(),
        Some("s:seerr-session-of-fallback.sig+nature")
    );
}

#[tokio::test]
async fn each_tautulli_install_gives_a_session_with_its_id_and_path() {
    let first = services::tautulli("made-up-uuid-one", "").await;
    let second = services::tautulli("made-up-uuid-two", "/tautulli").await;
    let gone = services::tautulli("made-up-uuid-three", "").await;
    let gone_url = gone.url();
    drop(gone);
    let http = outbound();
    let installs = [
        install(&first.url(), "/", Some(TAUTULLI_API_KEY)),
        install(&gone_url, "/", None),
        install(&format!("{}/tautulli", second.url()), "/tautulli", None),
    ];

    let sessions =
        tautulli_sessions(&http, &installs, login(Some(PLEX_USERS[1].token)), TIMEOUT).await;

    assert_eq!(
        sessions,
        [
            TautulliSession {
                uuid: "made-up-uuid-one".to_owned(),
                token: "tautulli-session-of-robin".to_owned(),
                path: "/".to_owned(),
            },
            TautulliSession {
                uuid: "made-up-uuid-two".to_owned(),
                token: "tautulli-session-of-robin".to_owned(),
                path: "/tautulli".to_owned(),
            },
        ]
    );
    let seen = &first.seen()[0];
    assert_eq!(seen.path, "/auth/signin");
    assert_eq!(seen.form()["token"], PLEX_USERS[1].token);
    assert_eq!(seen.form()["username"], "");
    assert_eq!(seen.form()["remember_me"], "1");
    assert_eq!(seen.header("user-agent"), Some("Browser/1.0"));
    let paths: Vec<String> = second.seen().into_iter().map(|seen| seen.path).collect();
    assert_eq!(paths, ["/tautulli/auth/login", "/tautulli/auth/signin"]);

    // A user whom Tautulli does not know gets no session.
    let stranger = login(Some(PLEX_USERS[3].token));
    assert_eq!(
        tautulli_sessions(&http, &installs[..1], stranger, TIMEOUT).await,
        []
    );
}

fn install(url: &str, cookie_path: &str, api_key: Option<&str>) -> TautulliInstall {
    TautulliInstall {
        url: url.to_owned(),
        cookie_path: cookie_path.to_owned(),
        api_key: api_key.map(str::to_owned),
    }
}

/// Tautulli 2.19 lets a sign-in with its API key skip the CSRF check, for single sign-on.
/// With the key, Organizr signs in with one request and doesn't open the login page.
#[tokio::test]
async fn tautulli_sign_in_with_the_api_key_needs_no_login_page() {
    let tautulli = services::tautulli("made-up-uuid-one", "").await;
    let installs = [install(&tautulli.url(), "/", Some(TAUTULLI_API_KEY))];

    let sessions = tautulli_sessions(
        &outbound(),
        &installs,
        login(Some(PLEX_USERS[1].token)),
        TIMEOUT,
    )
    .await;

    assert_eq!(sessions.len(), 1, "{sessions:?}");
    let seen = tautulli.seen();
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].path, "/auth/signin");
    assert_eq!(seen[0].header("x-api-key"), Some(TAUTULLI_API_KEY));
    assert_eq!(seen[0].form()["token"], PLEX_USERS[1].token);
}

/// Without a key, Organizr does what a browser does: it opens the login page, keeps its
/// session cookie, and sends the CSRF token of the page with the sign-in.
#[tokio::test]
async fn tautulli_sign_in_without_a_key_uses_the_token_of_the_login_page() {
    let tautulli = services::tautulli("made-up-uuid-one", "").await;
    let installs = [install(&tautulli.url(), "/", None)];

    let sessions = tautulli_sessions(
        &outbound(),
        &installs,
        login(Some(PLEX_USERS[1].token)),
        TIMEOUT,
    )
    .await;

    assert_eq!(sessions.len(), 1, "{sessions:?}");
    let seen = tautulli.seen();
    assert_eq!(seen.len(), 2);
    assert_eq!(
        (seen[0].method.as_str(), seen[0].path.as_str()),
        ("GET", "/auth/login")
    );
    assert_eq!(seen[1].path, "/auth/signin");
    assert_eq!(
        seen[1].header("x-csrf-token"),
        Some("made-up-tautulli-csrf-token")
    );
    assert_eq!(
        seen[1].header("cookie"),
        Some("tautulli_session_made-up-uuid-one=made-up-tautulli-browser-session")
    );
    assert_eq!(seen[1].header("x-api-key"), None);
}

/// A key that Tautulli refuses, for example an old one, doesn't end the sign-in: Organizr
/// tries again with the token of the login page.
#[tokio::test]
async fn tautulli_refusing_the_key_gets_the_sign_in_of_the_login_page() {
    let tautulli = services::tautulli("made-up-uuid-one", "").await;
    let installs = [install(
        &tautulli.url(),
        "/",
        Some("a key Tautulli no longer has"),
    )];

    let sessions = tautulli_sessions(
        &outbound(),
        &installs,
        login(Some(PLEX_USERS[1].token)),
        TIMEOUT,
    )
    .await;

    assert_eq!(sessions.len(), 1, "{sessions:?}");
    let paths: Vec<String> = tautulli.seen().into_iter().map(|seen| seen.path).collect();
    assert_eq!(paths, ["/auth/signin", "/auth/login", "/auth/signin"]);
}

/// A Tautulli older than 2.19 has no token on its login page, and takes the sign-in
/// without one, as before.
#[tokio::test]
async fn tautulli_before_the_csrf_check_takes_the_sign_in_without_a_token() {
    let tautulli = services::tautulli_before_csrf("made-up-uuid-one", "").await;
    let installs = [install(&tautulli.url(), "/", None)];

    let sessions = tautulli_sessions(
        &outbound(),
        &installs,
        login(Some(PLEX_USERS[1].token)),
        TIMEOUT,
    )
    .await;

    assert_eq!(sessions.len(), 1, "{sessions:?}");
    let seen = tautulli.seen();
    assert_eq!(
        seen.last().map(|seen| seen.path.as_str()),
        Some("/auth/signin")
    );
    assert_eq!(
        seen.last().and_then(|seen| seen.header("x-csrf-token")),
        None
    );
}

/// Signs in to a real Tautulli, both with its API key and with the token of its login
/// page. Run it with `--ignored`, with `TAUTULLI_LIVE_URL`, `TAUTULLI_LIVE_USER`,
/// `TAUTULLI_LIVE_PASSWORD` and `TAUTULLI_LIVE_KEY` set.
#[tokio::test]
#[ignore = "needs a Tautulli install, named by TAUTULLI_LIVE_URL"]
async fn live_tautulli_signs_in_with_the_key_and_with_the_login_page() {
    let variable = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("{name} is set"));
    let (url, user, password, key) = (
        variable("TAUTULLI_LIVE_URL"),
        variable("TAUTULLI_LIVE_USER"),
        variable("TAUTULLI_LIVE_PASSWORD"),
        variable("TAUTULLI_LIVE_KEY"),
    );
    let who = Login {
        username: &user,
        email: "",
        password: &password,
        plex_token: None,
        client_ip: "203.0.113.9",
        user_agent: Some("Browser/1.0"),
    };
    let http = outbound();
    for api_key in [
        Some(key.as_str()),
        None,
        Some("a key Tautulli does not have"),
    ] {
        let installs = [install(&url, "/", api_key)];
        let sessions = tautulli_sessions(&http, &installs, who, TIMEOUT).await;
        assert_eq!(sessions.len(), 1, "with the key {api_key:?}");
        assert!(!sessions[0].token.is_empty() && !sessions[0].uuid.is_empty());
    }
}
