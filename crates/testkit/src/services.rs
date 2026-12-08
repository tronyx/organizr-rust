//! Stand-ins for the services that Organizr talks to: the account service of Plex, Ombi,
//! Seerr and Tautulli.
//!
//! Each stand-in is a small web server on a port of this machine. It answers the
//! requests that Organizr sends in the form of the real service, as its API documents
//! and the PHP application describe it, and it keeps every request for the test. All
//! accounts and tokens are made up.

#![allow(
    clippy::indexing_slicing,
    clippy::format_push_string,
    reason = "a stand-in for a test reads JSON by key and builds its answers as text"
)]

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::body::Bytes;
use axum::extract::{Path, Request, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use serde_json::{Value, json};
use tokio::net::TcpListener;

/// One request that a stand-in got.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seen {
    /// The method.
    pub method: String,
    /// The path, with the query.
    pub path: String,
    /// The headers, with their names in lower case.
    pub headers: HashMap<String, String>,
    /// The body as text.
    pub body: String,
}

impl Seen {
    /// A header of the request.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.get(name).map(String::as_str)
    }

    /// The body as JSON.
    pub fn json(&self) -> Value {
        serde_json::from_str(&self.body).unwrap_or(Value::Null)
    }

    /// The body as the fields of a form.
    pub fn form(&self) -> HashMap<String, String> {
        form_urlencoded_pairs(&self.body)
    }
}

fn form_urlencoded_pairs(body: &str) -> HashMap<String, String> {
    body.split('&')
        .filter_map(|pair| pair.split_once('='))
        .map(|(name, value)| (decoded(name), decoded(value)))
        .collect()
}

/// Decodes a part of a form: `+` is a space, and `%xx` is a byte.
fn decoded(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut result = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while let Some(byte) = bytes.get(index) {
        let hex = bytes
            .get(index + 1..index + 3)
            .and_then(|pair| std::str::from_utf8(pair).ok())
            .and_then(|pair| u8::from_str_radix(pair, 16).ok());
        match (byte, hex) {
            (b'%', Some(value)) => {
                result.push(value);
                index += 3;
            }
            (b'+', _) => {
                result.push(b' ');
                index += 1;
            }
            _ => {
                result.push(*byte);
                index += 1;
            }
        }
    }
    String::from_utf8_lossy(&result).into_owned()
}

type Log = Arc<Mutex<Vec<Seen>>>;

/// A running stand-in. It stops when the value is dropped.
#[derive(Debug)]
pub struct StandIn {
    address: SocketAddr,
    seen: Log,
    task: tokio::task::JoinHandle<()>,
}

impl StandIn {
    /// Starts a server with the given routes.
    pub async fn start(routes: Router) -> Self {
        Self::start_on(routes, None).await
    }

    /// Starts a server with the given routes over HTTPS, with the certificate of
    /// [`crate::tls::LOCALHOST_CERTIFICATE`] for the name `localhost`, which the
    /// authority of [`crate::tls::AUTHORITY`] signed. [`StandIn::https_url`] is its
    /// address.
    pub async fn start_tls(routes: Router) -> Self {
        Self::start_on(routes, Some(crate::tls::acceptor())).await
    }

    async fn start_on(routes: Router, tls: Option<tokio_rustls::TlsAcceptor>) -> Self {
        let seen = Log::default();
        let log = Arc::clone(&seen);
        let app = routes.layer(axum::middleware::from_fn(
            move |request: Request, next: Next| {
                let log = Arc::clone(&log);
                async move {
                    let (parts, body) = request.into_parts();
                    let bytes = axum::body::to_bytes(body, 1024 * 1024)
                        .await
                        .unwrap_or_default();
                    let headers = parts
                        .headers
                        .iter()
                        .map(|(name, value)| {
                            (
                                name.as_str().to_owned(),
                                value.to_str().unwrap_or_default().to_owned(),
                            )
                        })
                        .collect();
                    log.lock().expect("the log can be locked").push(Seen {
                        method: parts.method.to_string(),
                        path: parts
                            .uri
                            .path_and_query()
                            .map_or_else(String::new, ToString::to_string),
                        headers,
                        body: String::from_utf8_lossy(&bytes).into_owned(),
                    });
                    next.run(Request::from_parts(parts, axum::body::Body::from(bytes)))
                        .await
                }
            },
        ));
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("a local port can be opened");
        let address = listener.local_addr().expect("the port has an address");
        let task = tokio::spawn(async move {
            match tls {
                Some(acceptor) => {
                    let _ =
                        axum::serve(crate::tls::TlsListener::new(listener, acceptor), app).await;
                }
                None => {
                    let _ = axum::serve(listener, app).await;
                }
            }
        });
        Self {
            address,
            seen,
            task,
        }
    }

    /// The address of the stand-in, without a slash at the end.
    pub fn url(&self) -> String {
        format!("http://{}", self.address)
    }

    /// The address of a stand-in over HTTPS, by the name `localhost`, without a slash at
    /// the end.
    pub fn https_url(&self) -> String {
        format!("https://localhost:{}", self.address.port())
    }

    /// The requests so far, oldest first.
    pub fn seen(&self) -> Vec<Seen> {
        self.seen.lock().expect("the log can be locked").clone()
    }
}

impl Drop for StandIn {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// A Plex account of the stand-in for `plex.tv`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlexUser {
    /// The user name.
    pub username: &'static str,
    /// The e-mail address.
    pub email: &'static str,
    /// The password.
    pub password: &'static str,
    /// The token of the account.
    pub token: &'static str,
    /// The servers of the owner that are shared with the account. An account without
    /// any is no friend of the owner.
    pub shared_servers: &'static [&'static str],
}

/// The token of the owner of the Plex server in the stand-in.
pub const OWNER_TOKEN: &str = "made-up-token-of-the-owner";

/// The id of the Plex server of the owner.
pub const SERVER_ID: &str = "made-up-server-one";

/// The accounts of the stand-in: the owner, two friends, a stranger, and a stranger
/// whose account has no e-mail address.
pub const PLEX_USERS: [PlexUser; 5] = [
    PlexUser {
        username: "Owner",
        email: "owner@example.com",
        password: "the password of the owner",
        token: OWNER_TOKEN,
        shared_servers: &[],
    },
    PlexUser {
        username: "Robin",
        email: "robin@example.com",
        password: "the plex password of robin",
        token: "made-up-token-of-robin",
        shared_servers: &[SERVER_ID],
    },
    PlexUser {
        username: "pat",
        email: "Pat@Example.com",
        password: "the plex password of pat",
        token: "made-up-token-of-pat",
        shared_servers: &["made-up-server-two"],
    },
    PlexUser {
        username: "stranger",
        email: "stranger@example.com",
        password: "the plex password of a stranger",
        token: "made-up-token-of-a-stranger",
        shared_servers: &[],
    },
    PlexUser {
        username: "nomail",
        email: "",
        password: "the plex password of nomail",
        token: "made-up-token-of-nomail",
        shared_servers: &[],
    },
];

fn plex_account(user: &PlexUser) -> Value {
    json!({
        "user": {
            "id": 1,
            "uuid": "made-up",
            "username": user.username,
            "title": user.username,
            "email": user.email,
            "thumb": format!("https://plex.tv/users/{}/avatar", user.username.to_lowercase()),
            "authToken": user.token,
            "authentication_token": user.token,
        }
    })
}

async fn plex_sign_in(body: Bytes) -> Response {
    let form = form_urlencoded_pairs(&String::from_utf8_lossy(&body));
    let login = form.get("user[login]").map(|login| login.to_lowercase());
    let password = form.get("user[password]");
    let found = PLEX_USERS.iter().find(|user| {
        let is_user = login.as_deref() == Some(&user.username.to_lowercase())
            || login.as_deref() == Some(&user.email.to_lowercase());
        is_user && password.map(String::as_str) == Some(user.password)
    });
    match found {
        Some(user) => (StatusCode::CREATED, axum::Json(plex_account(user))).into_response(),
        None => (
            StatusCode::UNAUTHORIZED,
            axum::Json(json!({"error": "Invalid email, username, or password."})),
        )
            .into_response(),
    }
}

fn plex_token(headers: &HeaderMap) -> Option<&str> {
    headers
        .get("x-plex-token")
        .and_then(|value| value.to_str().ok())
}

async fn plex_account_of_token(headers: HeaderMap) -> Response {
    match PLEX_USERS
        .iter()
        .find(|user| plex_token(&headers) == Some(user.token))
    {
        Some(user) => axum::Json(plex_account(user)).into_response(),
        None => (
            StatusCode::UNAUTHORIZED,
            axum::Json(json!({"error": "Invalid authentication token."})),
        )
            .into_response(),
    }
}

fn xml(text: String) -> Response {
    ([(header::CONTENT_TYPE, "application/xml")], text).into_response()
}

async fn plex_friends(headers: HeaderMap) -> Response {
    if plex_token(&headers) != Some(OWNER_TOKEN) {
        return (
            StatusCode::UNAUTHORIZED,
            "<errors><error>Invalid token</error></errors>",
        )
            .into_response();
    }
    let mut users = String::new();
    for user in PLEX_USERS
        .iter()
        .filter(|user| !user.shared_servers.is_empty())
    {
        users.push_str(&format!(
            "  <User id=\"1\" title=\"{0}\" username=\"{0}\" email=\"{1}\" home=\"0\">\n",
            user.username, user.email
        ));
        for server in user.shared_servers {
            users.push_str(&format!(
                "    <Server id=\"1\" machineIdentifier=\"{server}\" name=\"Media\" owned=\"0\"/>\n"
            ));
        }
        users.push_str("  </User>\n");
    }
    xml(format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<MediaContainer friendlyName=\"myPlex\" size=\"2\">\n{users}</MediaContainer>\n"
    ))
}

async fn plex_servers(headers: HeaderMap) -> Response {
    if plex_token(&headers) != Some(OWNER_TOKEN) {
        return (
            StatusCode::UNAUTHORIZED,
            "<errors><error>Invalid token</error></errors>",
        )
            .into_response();
    }
    xml(format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<MediaContainer friendlyName=\"myPlex\" size=\"2\">\n  \
         <Server name=\"Media\" address=\"203.0.113.5\" port=\"32400\" machineIdentifier=\"{SERVER_ID}\" owned=\"1\"/>\n  \
         <Server name=\"Shared\" address=\"198.51.100.9\" port=\"32400\" machineIdentifier=\"made-up-server-nine\" owned=\"0\"/>\n\
         </MediaContainer>\n"
    ))
}

/// The share of a server with an account. The stand-in knows the server of the owner,
/// and refuses an account that has that server.
async fn plex_share(
    Path(server): Path<String>,
    headers: HeaderMap,
    axum::Json(body): axum::Json<Value>,
) -> Response {
    if plex_token(&headers) != Some(OWNER_TOKEN) {
        return (StatusCode::UNAUTHORIZED, "Invalid token").into_response();
    }
    let libraries = &body["shared_server"]["library_section_ids"];
    let unknown_library = libraries
        .as_array()
        .is_some_and(|ids| ids.iter().any(|id| id == "404"));
    if server != SERVER_ID || unknown_library {
        return (StatusCode::NOT_FOUND, "Not found").into_response();
    }
    let invited = body["shared_server"]["invited_email"]
        .as_str()
        .unwrap_or_default()
        .to_lowercase();
    if invited == "broken" {
        return (StatusCode::INTERNAL_SERVER_ERROR, "Trouble").into_response();
    }
    // plex.tv refuses an address that is no account with `400`, too.
    if invited == "no-account" {
        return (StatusCode::BAD_REQUEST, "Invalid email").into_response();
    }
    let has_access = PLEX_USERS.iter().any(|user| {
        user.shared_servers.contains(&SERVER_ID)
            && (user.username.to_lowercase() == invited || user.email.to_lowercase() == invited)
    });
    if has_access {
        return (StatusCode::BAD_REQUEST, "Already shared").into_response();
    }
    axum::Json(json!({"id": 7, "invited_email": invited})).into_response()
}

/// Starts a stand-in for `plex.tv` with the accounts of [`PLEX_USERS`].
pub async fn plex_tv() -> StandIn {
    StandIn::start(
        Router::new()
            .route("/users/sign_in.json", post(plex_sign_in))
            .route("/users/account.json", get(plex_account_of_token))
            .route("/api/users", get(plex_friends))
            .route("/pms/servers", get(plex_servers))
            .route("/api/servers/{server}/shared_servers/", post(plex_share))
            .route("/api/invites/requested", get(plex_requested_invites))
            .route("/api/servers/{server}", get(plex_server_libraries))
            .route(
                "/api/servers/{server}/shared_servers",
                get(plex_shared_servers),
            )
            .route(
                "/api/servers/{server}/shared_servers/{share}",
                axum::routing::put(plex_update_share),
            )
            .route("/api/home/users", post(plex_home_invite)),
    )
    .await
}

fn is_owner(headers: &HeaderMap) -> bool {
    headers
        .get("x-plex-token")
        .and_then(|value| value.to_str().ok())
        == Some(OWNER_TOKEN)
}

/// The invites of the owner that wait for an answer: robin's, with the id of robin.
async fn plex_requested_invites(headers: HeaderMap) -> Response {
    if !is_owner(&headers) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    (
        [(header::CONTENT_TYPE, "text/xml")],
        r#"<?xml version="1.0" encoding="UTF-8"?>
<MediaContainer friendlyName="myPlex" identifier="com.plexapp.plugins.myplex" size="1">
  <Invite id="5550001" createdAt="1800000000" friend="1" home="0" server="1" username="Robin" email="robin@example.com" thumb="" friendlyName="Robin"/>
</MediaContainer>"#,
    )
        .into_response()
}

/// The server of the owner with its libraries, each with its id at plex.tv and its key on
/// the server. Photos is in no share.
async fn plex_server_libraries(Path(server): Path<String>, headers: HeaderMap) -> Response {
    if !is_owner(&headers) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    if server != SERVER_ID {
        return StatusCode::NOT_FOUND.into_response();
    }
    (
        [(header::CONTENT_TYPE, "text/xml")],
        r#"<?xml version="1.0" encoding="UTF-8"?>
<MediaContainer friendlyName="myPlex" identifier="com.plexapp.plugins.myplex" machineIdentifier="made-up-server-one" size="1">
  <Server accessToken="secret-of-the-server" name="Home" address="203.0.113.7" port="32400" version="1.40.0" scheme="http" host="203.0.113.7" localAddresses="192.168.1.20" machineIdentifier="made-up-server-one" createdAt="1700000000" updatedAt="1800000000" owned="1" synced="0">
    <Section id="7001" key="1" type="movie" title="Films"/>
    <Section id="7002" key="2" type="show" title="Shows"/>
    <Section id="7003" key="3" type="artist" title="Music"/>
    <Section id="7004" key="4" type="photo" title="Photos"/>
  </Server>
</MediaContainer>"#,
    )
        .into_response()
}

/// The shares of the server of the owner: robin sees Films, pat sees Films and Shows.
async fn plex_shared_servers(Path(server): Path<String>, headers: HeaderMap) -> Response {
    if !is_owner(&headers) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    if server != SERVER_ID {
        return StatusCode::NOT_FOUND.into_response();
    }
    (
        [(header::CONTENT_TYPE, "text/xml")],
        r#"<?xml version="1.0" encoding="UTF-8"?>
<MediaContainer friendlyName="myPlex" identifier="com.plexapp.plugins.myplex" machineIdentifier="made-up-server-one" size="2">
  <SharedServer id="9001" username="Robin" email="robin@example.com" userID="301" accessToken="secret-of-robin" name="Home" acceptedAt="1800000000" invitedAt="1799990000" allowSync="0" owned="0">
    <Section id="7001" key="1" title="Films" type="movie" shared="1"/>
    <Section id="7002" key="2" title="Shows" type="show" shared="0"/>
    <Section id="7003" key="3" title="Music" type="artist" shared="0"/>
  </SharedServer>
  <SharedServer id="9002" username="Pat" email="Pat@Example.com" userID="302" accessToken="secret-of-pat" name="Home" acceptedAt="1800000000" invitedAt="1799990000" allowSync="0" owned="0">
    <Section id="7001" key="1" title="Films" type="movie" shared="1"/>
    <Section id="7002" key="2" title="Shows" type="show" shared="1"/>
    <Section id="7003" key="3" title="Music" type="artist" shared="0"/>
  </SharedServer>
</MediaContainer>"#,
    )
        .into_response()
}

/// Changes the libraries of a share.
async fn plex_update_share(
    Path((server, share)): Path<(String, String)>,
    headers: HeaderMap,
) -> Response {
    if !is_owner(&headers) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    if server != SERVER_ID || !["9001", "9002"].contains(&share.as_str()) {
        return StatusCode::NOT_FOUND.into_response();
    }
    StatusCode::OK.into_response()
}

/// Adds an invited account to the Plex Home of the owner.
async fn plex_home_invite(headers: HeaderMap) -> Response {
    if !is_owner(&headers) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    axum::Json(json!({"id": 5_550_001, "title": "robin@example.com"})).into_response()
}

/// The Plex account of a token that an application of the stand-ins knows. The owner
/// and the friends have an account in each application. The stranger has none.
fn known_by_token(token: Option<&str>) -> Option<&'static PlexUser> {
    PLEX_USERS
        .iter()
        .filter(|user| user.username != "stranger")
        .find(|user| token == Some(user.token))
}

/// The local account of the applications: the name, the e-mail address and the password.
pub const LOCAL_ACCOUNT: (&str, &str, &str) = (
    "fallback",
    "fallback@example.com",
    "the password of the fallback account",
);

fn is_local_account(name: Option<&str>, password: Option<&str>) -> bool {
    (name == Some(LOCAL_ACCOUNT.0) || name == Some(LOCAL_ACCOUNT.1))
        && password == Some(LOCAL_ACCOUNT.2)
}

async fn ombi_login(axum::Json(body): axum::Json<Value>) -> Response {
    if is_local_account(body["username"].as_str(), body["password"].as_str()) {
        axum::Json(
            json!({"access_token": "ombi-token-of-fallback", "expiration": "2031-01-01T00:00:00Z"}),
        )
        .into_response()
    } else {
        StatusCode::UNAUTHORIZED.into_response()
    }
}

async fn ombi_plex_login(axum::Json(body): axum::Json<Value>) -> Response {
    match known_by_token(body["plexToken"].as_str()) {
        Some(user) => axum::Json(json!({
            "access_token": format!("ombi-token-of-{}", user.username.to_lowercase()),
            "expiration": "2031-01-01T00:00:00Z",
        }))
        .into_response(),
        None => StatusCode::UNAUTHORIZED.into_response(),
    }
}

/// Starts a stand-in for Ombi.
pub async fn ombi() -> StandIn {
    StandIn::start(
        Router::new()
            .route("/api/v1/Token", post(ombi_login))
            .route("/api/v1/Token/plextoken", post(ombi_plex_login))
            // The jobs that import the users of a media server answer with no body.
            .route(
                "/api/v1/Job/plexuserimporter",
                post(|| async { StatusCode::OK }),
            )
            .route(
                "/api/v1/Job/embyuserimporter",
                post(|| async { StatusCode::OK }),
            ),
    )
    .await
}

/// The e-mail address and the password of the Komga account of robin.
pub const KOMGA_ROBIN: (&str, &str) = ("robin@example.com", "the password of robin in organizr");

/// The master password of the Komga stand-in: robin's account also takes it.
pub const KOMGA_MASTER_PASSWORD: &str = "the master password of komga";

async fn komga_me(headers: HeaderMap) -> Response {
    use base64::Engine as _;
    let accounts = [
        (KOMGA_ROBIN.0, KOMGA_ROBIN.1, "robin"),
        (KOMGA_ROBIN.0, KOMGA_MASTER_PASSWORD, "robin"),
        (LOCAL_ACCOUNT.1, LOCAL_ACCOUNT.2, "fallback"),
    ];
    let given = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Basic "))
        .and_then(|encoded| {
            base64::engine::general_purpose::STANDARD
                .decode(encoded)
                .ok()
        })
        .and_then(|bytes| String::from_utf8(bytes).ok());
    let Some(given) = given else {
        // Komga asks for Basic authentication.
        return (
            StatusCode::UNAUTHORIZED,
            [(header::WWW_AUTHENTICATE, "Basic realm=\"Realm\"")],
        )
            .into_response();
    };
    match accounts
        .iter()
        .find(|(email, password, _)| given == format!("{email}:{password}"))
    {
        // Komga answers a request with the header X-Auth-Token with the token of its session.
        Some((_, _, name)) if headers.contains_key("x-auth-token") => (
            [("x-auth-token", format!("komga-session-of-{name}"))],
            axum::Json(json!({"email": format!("{name}@example.com")})),
        )
            .into_response(),
        Some(_) => axum::Json(json!({})).into_response(),
        None => StatusCode::UNAUTHORIZED.into_response(),
    }
}

/// The Admin account of the Nextcloud stand-in: the name and the password.
pub const NEXTCLOUD_ADMIN: (&str, &str) = ("admin", "the password of the nextcloud admin");

fn nextcloud_admin(headers: &HeaderMap) -> bool {
    use base64::Engine as _;
    let expected = format!("{}:{}", NEXTCLOUD_ADMIN.0, NEXTCLOUD_ADMIN.1);
    headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Basic "))
        .and_then(|encoded| {
            base64::engine::general_purpose::STANDARD
                .decode(encoded)
                .ok()
        })
        .is_some_and(|bytes| bytes == expected.as_bytes())
}

/// An answer of the OCS API of Nextcloud, version 1: HTTP 200 with the status in `meta`.
fn ocs_answer(statuscode: u16, message: &str, data: &Value) -> Response {
    axum::Json(json!({
        "ocs": {
            "meta": {"status": if statuscode == 100 { "ok" } else { "failure" },
                     "statuscode": statuscode, "message": message},
            "data": data,
        }
    }))
    .into_response()
}

/// Starts a stand-in for Nextcloud: three groups, and accounts made once each.
pub async fn nextcloud() -> StandIn {
    let made: Arc<Mutex<Vec<String>>> = Arc::default();
    StandIn::start(
        Router::new()
            .route(
                "/ocs/v1.php/cloud/groups",
                get(|headers: HeaderMap| async move {
                    if !nextcloud_admin(&headers) {
                        return StatusCode::UNAUTHORIZED.into_response();
                    }
                    ocs_answer(
                        100,
                        "OK",
                        &json!({"groups": ["admin", "family", "friends"]}),
                    )
                }),
            )
            .route(
                "/ocs/v1.php/cloud/users",
                post(move |headers: HeaderMap, body: Bytes| {
                    let made = Arc::clone(&made);
                    async move {
                        if !nextcloud_admin(&headers) {
                            return StatusCode::UNAUTHORIZED.into_response();
                        }
                        let form: Vec<(String, String)> =
                            form_urlencoded::parse(&body).into_owned().collect();
                        let user = form
                            .iter()
                            .find(|(key, _)| key == "userid")
                            .map_or_else(String::new, |(_, value)| value.clone());
                        let mut made = made
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner);
                        if made.contains(&user) {
                            return ocs_answer(102, "User already exists", &json!([]));
                        }
                        made.push(user.clone());
                        ocs_answer(100, "OK", &json!({"id": user}))
                    }
                }),
            ),
    )
    .await
}

/// The API key of the Komga stand-in, for the invites plugin.
pub const KOMGA_API_KEY: &str = "the-api-key-of-komga";

fn komga_keyed(headers: &HeaderMap) -> bool {
    headers
        .get("x-api-key")
        .and_then(|value| value.to_str().ok())
        == Some(KOMGA_API_KEY)
}

/// Starts a stand-in for Komga, which knows robin and the fallback account, and which
/// lists two libraries and makes accounts for the API key [`KOMGA_API_KEY`].
pub async fn komga() -> StandIn {
    StandIn::start(
        Router::new()
            .route("/api/v2/users/me", get(komga_me))
            .route(
                "/api/v1/libraries",
                get(|headers: HeaderMap| async move {
                    if !komga_keyed(&headers) {
                        return StatusCode::UNAUTHORIZED.into_response();
                    }
                    axum::Json(json!([
                        {"id": "0A1B", "name": "Comics"},
                        {"id": "2C3D", "name": "Manga"},
                    ]))
                    .into_response()
                }),
            )
            .route(
                "/api/v2/users",
                post(|headers: HeaderMap| async move {
                    if komga_keyed(&headers) {
                        StatusCode::CREATED
                    } else {
                        StatusCode::UNAUTHORIZED
                    }
                }),
            )
            .route("/api/logout", post(|| async { StatusCode::NO_CONTENT })),
    )
    .await
}

async fn petio_login(axum::Json(body): axum::Json<Value>) -> Response {
    let user = &body["user"];
    if is_local_account(user["username"].as_str(), user["password"].as_str()) {
        axum::Json(json!({"user": {"username": "fallback"}, "token": "petio-token-of-fallback"}))
            .into_response()
    } else {
        StatusCode::UNAUTHORIZED.into_response()
    }
}

async fn petio_plex_login(axum::Json(body): axum::Json<Value>) -> Response {
    match known_by_token(body["token"].as_str()) {
        Some(user) => {
            let name = user.username.to_lowercase();
            axum::Json(
                json!({"user": {"username": name}, "token": format!("petio-token-of-{name}")}),
            )
            .into_response()
        }
        None => StatusCode::UNAUTHORIZED.into_response(),
    }
}

/// Starts a stand-in for Petio.
pub async fn petio() -> StandIn {
    StandIn::start(
        Router::new()
            .route("/api/login", post(petio_login))
            .route("/api/login/plex_login", post(petio_plex_login)),
    )
    .await
}

/// The id of the stand-in Jellyfin server.
pub const JELLYFIN_SERVER_ID: &str = "4f2a-made-up-jellyfin-server";

async fn jellyfin_login(axum::Json(body): axum::Json<Value>) -> Response {
    // Jellyfin compares the name without the letter case.
    let name = body["Username"].as_str().unwrap_or_default().to_lowercase();
    if name != "robin" || body["Pw"].as_str() != Some("the password of robin in organizr") {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    axum::Json(json!({
        "User": {"Name": "Robin", "Id": "jellyfin-user-robin", "ServerId": JELLYFIN_SERVER_ID},
        "SessionInfo": {"Id": "made-up-session"},
        "AccessToken": "jellyfin-token-of-robin",
        "ServerId": JELLYFIN_SERVER_ID,
    }))
    .into_response()
}

/// Starts a stand-in for Jellyfin, which knows the user robin.
pub async fn jellyfin() -> StandIn {
    StandIn::start(Router::new().route("/Users/authenticatebyname", post(jellyfin_login))).await
}

fn seerr_session(name: &str) -> Response {
    // The real application signs its session id. The value holds characters that a
    // cookie writes with `%`.
    let cookie = format!(
        "connect.sid=s%3Aseerr-session-of-{name}.sig%2Bnature; Path=/; Expires=Wed, 01 Jan 2031 00:00:00 GMT; HttpOnly; SameSite=Lax"
    );
    (
        [(header::SET_COOKIE, cookie)],
        axum::Json(json!({"id": 1, "email": format!("{name}@example.com"), "plexUsername": name})),
    )
        .into_response()
}

async fn seerr_plex_login(axum::Json(body): axum::Json<Value>) -> Response {
    match known_by_token(body["authToken"].as_str()) {
        Some(user) => seerr_session(&user.username.to_lowercase()),
        None => (
            StatusCode::FORBIDDEN,
            axum::Json(json!({"message": "Access denied."})),
        )
            .into_response(),
    }
}

async fn seerr_local_login(axum::Json(body): axum::Json<Value>) -> Response {
    if is_local_account(body["email"].as_str(), body["password"].as_str()) {
        seerr_session("fallback")
    } else {
        (
            StatusCode::FORBIDDEN,
            axum::Json(json!({"message": "Access denied."})),
        )
            .into_response()
    }
}

/// Starts a stand-in for Seerr.
pub async fn seerr() -> StandIn {
    StandIn::start(
        Router::new()
            .route("/api/v1/auth/plex", post(seerr_plex_login))
            .route("/api/v1/auth/local", post(seerr_local_login)),
    )
    .await
}

/// The API key of the Tautulli stand-in. Since Tautulli 2.19, a sign-in that carries it in
/// `X-Api-Key` needs no CSRF token: Tautulli allows this for single sign-on.
pub const TAUTULLI_API_KEY: &str = "made-up-tautulli-api-key-0123456";
/// The browser session that the login page of the Tautulli stand-in opens, and the CSRF
/// token that the page holds for it.
const TAUTULLI_SESSION: &str = "made-up-tautulli-browser-session";
const TAUTULLI_CSRF: &str = "made-up-tautulli-csrf-token";

/// How a Tautulli stand-in checks a sign-in.
#[derive(Clone, Copy)]
struct TautulliKind {
    uuid: &'static str,
    /// Tautulli 2.19 and later: a sign-in needs the API key, or the browser session of
    /// the login page with its CSRF token.
    csrf: bool,
}

/// The login page: it opens a browser session, in the cookie `tautulli_session_<id>`, and
/// holds its CSRF token in a `meta` element, as Tautulli 2.19 does. An older Tautulli has
/// no token on the page.
async fn tautulli_login_page(State(kind): State<TautulliKind>) -> Response {
    if !kind.csrf {
        return axum::response::Html("<html><head><title>Tautulli - Login</title></head></html>")
            .into_response();
    }
    let page = format!(
        "<html><head><meta charset=\"utf-8\">
<meta name=\"csrf-token\" content=\"{TAUTULLI_CSRF}\">
<title>Tautulli - Login</title></head></html>"
    );
    (
        [(
            header::SET_COOKIE,
            format!(
                "tautulli_session_{}={TAUTULLI_SESSION}; HttpOnly; Path=/; SameSite=Lax",
                kind.uuid
            ),
        )],
        axum::response::Html(page),
    )
        .into_response()
}

/// Whether a sign-in passes the CSRF check of Tautulli 2.19: the API key, or the session
/// of the login page with its token.
fn tautulli_csrf_passes(kind: TautulliKind, headers: &HeaderMap) -> bool {
    let header = |name: &str| headers.get(name).and_then(|value| value.to_str().ok());
    if header("x-api-key") == Some(TAUTULLI_API_KEY) {
        return true;
    }
    let session = format!("tautulli_session_{}={TAUTULLI_SESSION}", kind.uuid);
    let has_session = header("cookie")
        .is_some_and(|cookies| cookies.split(';').any(|pair| pair.trim() == session));
    has_session && header("x-csrf-token") == Some(TAUTULLI_CSRF)
}

async fn tautulli_login(
    State(kind): State<TautulliKind>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if kind.csrf && !tautulli_csrf_passes(kind, &headers) {
        return (
            StatusCode::FORBIDDEN,
            axum::Json(json!({
                "status": "403 Forbidden",
                "message": "Request forbidden -- authorization will not help",
                "error": true,
            })),
        )
            .into_response();
    }
    let form = form_urlencoded_pairs(&String::from_utf8_lossy(&body));
    let field = |name: &str| {
        form.get(name)
            .map(String::as_str)
            .filter(|text| !text.is_empty())
    };
    let name = match known_by_token(field("token")) {
        Some(user) => Some(user.username.to_lowercase()),
        None if is_local_account(field("username"), field("password")) => {
            Some(LOCAL_ACCOUNT.0.to_owned())
        }
        None => None,
    };
    match name {
        Some(name) => axum::Json(json!({
            "status": "success",
            "token": format!("tautulli-session-of-{name}"),
            "uuid": kind.uuid,
        }))
        .into_response(),
        None => (
            StatusCode::UNAUTHORIZED,
            axum::Json(json!({"status": "error", "message": "Invalid login."})),
        )
            .into_response(),
    }
}

async fn tautulli_stand_in(kind: TautulliKind, prefix: &str) -> StandIn {
    StandIn::start(
        Router::new()
            .route(&format!("{prefix}/auth/login"), get(tautulli_login_page))
            .route(&format!("{prefix}/auth/signin"), post(tautulli_login))
            .with_state(kind),
    )
    .await
}

/// Starts a stand-in for a Tautulli install with the given id, at the path `prefix`
/// (empty for the root of the host). It checks a sign-in as Tautulli 2.19 does: with the
/// API key [`TAUTULLI_API_KEY`], or with the CSRF token of its login page.
pub async fn tautulli(uuid: &'static str, prefix: &str) -> StandIn {
    tautulli_stand_in(TautulliKind { uuid, csrf: true }, prefix).await
}

/// Starts a stand-in for a Tautulli install older than 2.19, which takes a sign-in without
/// a CSRF token and has none on its login page.
pub async fn tautulli_before_csrf(uuid: &'static str, prefix: &str) -> StandIn {
    tautulli_stand_in(TautulliKind { uuid, csrf: false }, prefix).await
}
