//! A Silo server: what plays now, what was added, the details of an item, and pictures.
//!
//! Silo (<https://siloserver.org>) is a media server with an API of its own under
//! `/api/v2`. It also answers the requests of Jellyfin clients, but this module uses
//! only its own API (D-229). [`session_item`] and [`catalog_item`] turn its answers into
//! the form that the homepage reads for Plex, Emby and Jellyfin, so the same cards show
//! all four servers.
//!
//! The key is an API key of Silo (`sa_...`), sent as a bearer token. The list of the
//! sessions is for administrators, so the key must belong to an administrator account.
//! The lists of the catalog answer for one profile, named in `X-Profile-Id`: this
//! module uses the primary profile of the account, which an account key may act as
//! without its PIN.
//!
//! [`sign_in`] and [`sign_out`] open and close a login session with a name and a
//! password, for the login back end `silo` (D-230) and its single sign-on (D-231).
//! [`Server::users`] lists the accounts, for the user import (D-232).

use std::net::IpAddr;
use std::time::Duration;

use serde_json::{Map, Value, json};

use crate::emby::picture_name;
use crate::http::{Outbound, body_within, without_address};

/// How long the server has to answer when the settings name no time.
const TIME_LIMIT: Duration = Duration::from_secs(30);

/// The name of the server in addresses, and at the start of the names of cached
/// pictures.
pub const SOURCE: &str = "silo";

/// The most sessions that one page lists. Silo allows at most 200.
const SESSION_LIMIT: &str = "200";

/// The most pages of sessions that are read: 1,000 streams.
const MOST_SESSION_PAGES: usize = 5;

/// The most items of the list of what was added. Silo allows at most 50.
const RECENT_LIMIT: usize = 50;

/// The type of the logo of a live TV channel, whose id stands in place of an item's.
pub const LOGO: &str = "Logo";

/// The two pictures of an item that the homepage shows: the poster, and the wide picture.
pub const PICTURE_TYPES: [&str; 2] = ["Primary", "Backdrop"];

/// How long the server has to list the viewers of live TV, so that a slow list does not
/// hold up the other streams.
const LIVE_TIME_LIMIT: Duration = Duration::from_secs(5);

/// How long a login or a log-out may take.
const SIGN_IN_TIME: Duration = Duration::from_secs(10);

/// The accounts that one page of the user list holds. Silo allows at most 200.
const USERS_PER_PAGE: &str = "200";

/// The most pages of the user list that are read: 10,000 accounts. A server that names
/// a next page for ever cannot keep the import going.
const MOST_USER_PAGES: usize = 50;

/// The device of a login session that Organizr opens, as Silo lists it among the
/// sessions of the account: its id and its name.
#[derive(Debug, Clone, Copy)]
pub struct Device<'a> {
    /// A stable id of the device (`X-Silo-Device-Id`).
    pub id: &'a str,
    /// The name of the device (`X-Silo-Device-Name`).
    pub name: &'a str,
    /// The address of the browser that logs in, when it is known. Silo limits the
    /// sign-ins of each address, and reads this one from `X-Forwarded-For` when it trusts
    /// the address of Organizr. It would otherwise count the logins of all users of
    /// Organizr together.
    pub address: Option<IpAddr>,
}

/// The id and the name of the device of the login check of the back end `silo`, whose
/// session ends at once.
const CHECK_DEVICE: (&str, &str) = ("organizr-auth", "Organizr Auth");

/// The name of the device of a session of single sign-on, which the browser keeps.
pub const SSO_DEVICE_NAME: &str = "Organizr SSO";

/// The longest device id that Silo records; it drops a longer one.
const MOST_DEVICE_ID_LENGTH: usize = 128;

/// Whether the text is a device id that Silo records: at most 128 letters, digits,
/// `.`, `_`, `:` and `-`.
pub fn is_device_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MOST_DEVICE_ID_LENGTH
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._:-".contains(&byte))
}

/// The accounts of the server, as [`Server::users`] read them.
#[derive(Debug, Clone, PartialEq)]
pub struct Users {
    /// The accounts, as Silo lists them.
    pub accounts: Vec<Value>,
    /// Whether every page was read. False when the server named more pages than
    /// [`MOST_USER_PAGES`].
    pub complete: bool,
}

/// A login session that Silo opened.
#[derive(Clone, PartialEq, Eq)]
pub struct Session {
    /// The access token, short-lived.
    pub access_token: String,
    /// The refresh token, with which the web client of Silo starts.
    pub refresh_token: String,
    /// The e-mail address of the account, or nothing when Silo has a placeholder.
    pub email: String,
    /// The user name of the account, which a login with its e-mail address does not
    /// name.
    pub username: String,
    /// Whether the account is an administrator of Silo (`role` `admin`).
    pub is_admin: bool,
    /// Whether the password is a temporary one that the account must change first
    /// (`password_change_required`).
    pub temporary_password: bool,
    /// The id of the account at Silo, when Silo named one of digits.
    pub account_id: Option<String>,
    /// The id of the login session, as the access token names it (`session_id`). The
    /// session keeps it when the refresh token is used, so an administrator can end it
    /// later with [`Server::end_login_session`].
    pub session_id: Option<String>,
}

impl std::fmt::Debug for Session {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // The tokens are secrets.
        f.debug_struct("Session")
            .field("email", &self.email)
            .field("is_admin", &self.is_admin)
            .field("temporary_password", &self.temporary_password)
            .finish_non_exhaustive()
    }
}

/// Why the server gave no answer.
#[derive(Debug, thiserror::Error)]
pub enum SiloError {
    /// The server cannot be reached, or it did not answer in time.
    #[error("the server cannot be reached: {0}")]
    Unreachable(String),
}

/// A Silo server, and how it is asked.
#[derive(Debug, Clone, Copy)]
pub struct Server<'a> {
    /// The address, complete.
    pub url: &'a str,
    /// The API key.
    pub token: &'a str,
    /// How long the server has to answer.
    pub timeout: Option<Duration>,
    /// Whether the certificate of the server is left unchecked.
    pub never_check_certificate: bool,
}

/// Whether the text can be the id of an item or a profile of Silo, such as
/// `movie:heat-1995` or `42`: letters, digits, `-`, `_` and `:` only. An id goes into the
/// path of a request, so it must not hold a slash, a dot or a `%`.
pub fn is_id(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= 128
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | ':'))
}

/// Whether the address of a picture that the server sent is a path on that server under
/// `/api/v2/`, and not an address of another host. Organizr fetches it with no key, but
/// it must still not be sent to a place that the server chooses (D-153). An encoded dot,
/// slash or backslash is refused too, because an address reads `%2e%2e` as `..`.
pub fn is_server_path(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    path.starts_with("/api/v2/")
        && !["%2e", "%2f", "%5c"]
            .iter()
            .any(|code| lower.contains(code))
        && !path.contains("..")
        && !path.contains('\\')
        && !path.contains("//")
        && !path.chars().any(|c| c.is_whitespace() || c.is_control())
}

impl Server<'_> {
    fn address(&self, path: &str) -> String {
        format!("{}{path}", self.url.trim_end_matches('/'))
    }

    /// The JSON at a path of the server. Nothing when the server refused the request. An
    /// answer that is no JSON reads as `null`.
    async fn json(
        &self,
        http: &Outbound,
        path: &str,
        query: &[(&str, &str)],
        profile: Option<&str>,
    ) -> Result<Option<Value>, SiloError> {
        let url = self.address(path);
        let request = http
            .keyed_client(&url, self.never_check_certificate)
            .get(&url)
            .query(query);
        self.answer(request, path, profile).await
    }

    /// The JSON that the server answers to a request of the keyed client, as for
    /// [`Server::json`]. `path` is for the log.
    async fn answer(
        &self,
        request: reqwest::RequestBuilder,
        path: &str,
        profile: Option<&str>,
    ) -> Result<Option<Value>, SiloError> {
        // The key goes in a header, so it is in no address and in no log. The keyed
        // client follows no redirect to another host, so the key goes nowhere else.
        let mut request = request
            .timeout(self.timeout.unwrap_or(TIME_LIMIT))
            .bearer_auth(self.token);
        if let Some(profile) = profile {
            request = request.header("X-Profile-Id", profile);
        }
        let response = request
            .send()
            .await
            .map_err(|error| SiloError::Unreachable(without_address(error)))?;
        if !response.status().is_success() {
            tracing::warn!(status = %response.status(), path, "the Silo server refused the request");
            return Ok(None);
        }
        let text = response
            .text()
            .await
            .map_err(|error| SiloError::Unreachable(without_address(error)))?;
        Ok(Some(serde_json::from_str(&text).unwrap_or(Value::Null)))
    }

    /// The build of the server, which only an administrator may read. The connection
    /// test asks for it, because the list of the sessions needs the same rights.
    pub async fn build(&self, http: &Outbound) -> Result<Option<Value>, SiloError> {
        self.json(http, "/api/v2/admin/system/build", &[], None)
            .await
    }

    /// What plays now: the `items` of every page of the live sessions, up to
    /// [`MOST_SESSION_PAGES`] pages.
    pub async fn sessions(&self, http: &Outbound) -> Result<Option<Value>, SiloError> {
        let mut sessions = Vec::new();
        let mut cursor: Option<String> = None;
        for _ in 0..MOST_SESSION_PAGES {
            let mut query = vec![("limit", SESSION_LIMIT)];
            if let Some(cursor) = cursor.as_deref() {
                query.push(("cursor", cursor));
            }
            let Some(page) = self
                .json(http, "/api/v2/admin/sessions", &query, None)
                .await?
            else {
                return Ok(None);
            };
            sessions.extend(
                page.get("items")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .cloned(),
            );
            let next = page
                .pointer("/page/next_cursor")
                .and_then(Value::as_str)
                .filter(|next| !next.is_empty());
            match next {
                Some(next) if page.pointer("/page/has_more") == Some(&Value::Bool(true)) => {
                    cursor = Some(next.to_owned());
                }
                _ => break,
            }
        }
        Ok(Some(Value::Array(sessions)))
    }

    /// Who watches live TV now: the `viewers` of `GET /api/v2/admin/tv/streams`. Silo does
    /// not list them among its sessions.
    ///
    /// Empty when the server gives no such list, because it is older than live TV
    /// (December 2026), has it turned off, or failed: the other streams still show.
    pub async fn live_viewers(&self, http: &Outbound) -> Vec<Value> {
        let url = self.address("/api/v2/admin/tv/streams");
        let answer = http
            .keyed_client(&url, self.never_check_certificate)
            .get(&url)
            .timeout(self.timeout.unwrap_or(TIME_LIMIT).min(LIVE_TIME_LIMIT))
            .bearer_auth(self.token)
            .send()
            .await
            .and_then(reqwest::Response::error_for_status);
        let answer = match answer {
            Ok(answer) => answer.json::<Value>().await,
            Err(error) => Err(error),
        };
        match answer {
            Ok(mut answer) => {
                let Some(Value::Array(mut viewers)) = answer.get_mut("viewers").map(Value::take)
                else {
                    return Vec::new();
                };
                add_playback(&mut viewers, answer.get("ingests"));
                viewers
            }
            Err(error) => {
                let error = without_address(error);
                tracing::debug!(%error, "the Silo server gave no list of live TV viewers");
                Vec::new()
            }
        }
    }

    /// The id of the primary profile of the account of the key. Nothing when the server
    /// refused the request or names no such profile.
    pub async fn primary_profile(&self, http: &Outbound) -> Result<Option<String>, SiloError> {
        let Some(answer) = self.json(http, "/api/v2/profiles", &[], None).await? else {
            return Ok(None);
        };
        let profiles = answer.get("items").and_then(Value::as_array);
        // A profile key lists only its own profile, which then stands for the account.
        let chosen = profiles.and_then(|profiles| {
            profiles
                .iter()
                .find(|profile| profile.get("is_primary") == Some(&Value::Bool(true)))
                .or_else(|| profiles.first().filter(|_| profiles.len() == 1))
        });
        Ok(chosen
            .and_then(|profile| profile.get("id"))
            .map(|id| text(Some(id)))
            .filter(|id| is_id(id)))
    }

    /// The films, series and episodes that were added last, as the profile sees them, in
    /// Silo's order: one new episode of a series is an episode, several that came together are
    /// the series.
    ///
    /// They are the row "Recently Added" of Silo's home page, which an administrator may
    /// preview with any settings. Silo's other list (`/recommendations/recently-added`)
    /// leaves out what the profile has watched or marked as not interesting, which would
    /// hide a title from everybody once the owner of the key saw it.
    ///
    /// The profile must go along: without one, the preview also shows what is hidden from
    /// the profile. So must the libraries that it may see: a Silo from before December 2026
    /// can otherwise list films of a library that the account may not see.
    pub async fn recently_added(
        &self,
        http: &Outbound,
        profile: &str,
        limit: u32,
    ) -> Result<Option<Value>, SiloError> {
        if !is_id(profile) {
            return Ok(None);
        }
        let Some(libraries) = self.libraries(http, profile).await? else {
            return Ok(None);
        };
        // Silo takes an empty list for all libraries.
        if libraries.is_empty() {
            return Ok(Some(json!([])));
        }
        let path = "/api/v2/admin/sections/preview";
        let url = self.address(path);
        let request = http
            .keyed_client(&url, self.never_check_certificate)
            .post(&url)
            .json(&json!({
                "section_type": "recently_added",
                "config": {"media_scope": "video"},
                "library_ids": libraries,
                // All that Silo gives, because some are left out below.
                "item_limit": RECENT_LIMIT,
            }));
        let Some(mut row) = self.answer(request, path, Some(profile)).await? else {
            return Ok(None);
        };
        let Some(Value::Array(mut items)) = row.get_mut("items").map(Value::take) else {
            return Err(SiloError::Unreachable(
                "the server sent no list of what was added".to_owned(),
            ));
        };
        // A file that Silo could not identify has only the name of the file as its title.
        items.retain(|item| item.get("status").and_then(Value::as_str) == Some("matched"));
        let limit = usize::try_from(limit).unwrap_or(RECENT_LIMIT);
        items.truncate(limit.clamp(1, RECENT_LIMIT));
        self.name_episodes(http, &mut items).await;
        Ok(Some(Value::Array(items)))
    }

    /// The ids of the libraries that the profile sees. Nothing when the server refused the
    /// request.
    async fn libraries(
        &self,
        http: &Outbound,
        profile: &str,
    ) -> Result<Option<Vec<String>>, SiloError> {
        let Some(answer) = self
            .json(http, "/api/v2/user/libraries", &[], Some(profile))
            .await?
        else {
            return Ok(None);
        };
        let libraries = answer
            .get("items")
            .and_then(Value::as_array)
            .ok_or_else(|| {
                SiloError::Unreachable("the server sent no list of libraries".to_owned())
            })?;
        Ok(Some(
            libraries
                .iter()
                .map(|library| text(library.get("id")))
                .filter(|id| !id.is_empty())
                .collect(),
        ))
    }

    /// Adds the name of the series and the numbers to the episodes of a list, which the
    /// preview of a row leaves out. An episode that Silo does not name keeps its own title.
    async fn name_episodes(&self, http: &Outbound, items: &mut [Value]) {
        let ids: Vec<String> = items
            .iter()
            .filter(|item| item.get("type").and_then(Value::as_str) == Some("episode"))
            .map(|item| text(item.get("content_id")))
            .filter(|id| is_id(id))
            .collect();
        if ids.is_empty() {
            return;
        }
        let limit = ids.len().to_string();
        let mut query: Vec<(&str, &str)> = ids.iter().map(|id| ("content_ids", &**id)).collect();
        query.push(("limit", &limit));
        let answer = self
            .json(http, "/api/v2/admin/catalog/items", &query, None)
            .await;
        let named = match answer {
            Ok(answer) => answer.unwrap_or_default(),
            Err(error) => {
                tracing::warn!(%error, "the series of the new episodes could not be read");
                return;
            }
        };
        let named = named.get("items").and_then(Value::as_array);
        for item in items {
            let id = item.get("content_id");
            let Some(episode) = named
                .into_iter()
                .flatten()
                .find(|episode| id.is_some() && episode.get("content_id") == id)
            else {
                continue;
            };
            let fields = ["series_title", "season_number", "episode_number"]
                .map(|field| (field, episode.get(field).cloned()));
            if let Some(item) = item.as_object_mut() {
                for (field, value) in fields {
                    if let Some(value) = value {
                        item.insert(field.to_owned(), value);
                    }
                }
            }
        }
    }

    /// One item of the catalog, as the profile sees it, with pictures of about the
    /// given widths. Nothing when the answer does not name the requested item.
    pub async fn details(
        &self,
        http: &Outbound,
        profile: &str,
        item: &str,
        (poster_width, backdrop_width): (u32, u32),
    ) -> Result<Option<Value>, SiloError> {
        if !is_id(profile) || !is_id(item) {
            return Ok(None);
        }
        let (poster, backdrop) = (poster_width.to_string(), backdrop_width.to_string());
        let details = self
            .json(
                http,
                &format!("/api/v2/catalog/items/{item}"),
                &[
                    ("poster_width", poster.as_str()),
                    ("backdrop_width", backdrop.as_str()),
                ],
                Some(profile),
            )
            .await?;
        Ok(details.filter(|details| text(details.get("content_id")) == item))
    }

    /// The accounts of the server, which only an administrator may list: the pages of
    /// `GET /api/v2/admin/users`. Nothing when the server refused a request. An error
    /// when a page is not a page of accounts, so a broken answer never reads as a whole
    /// list.
    pub async fn users(&self, http: &Outbound) -> Result<Option<Users>, SiloError> {
        let malformed = || SiloError::Unreachable("the server sent no page of users".to_owned());
        let mut accounts = Vec::new();
        let mut cursor: Option<String> = None;
        for _ in 0..MOST_USER_PAGES {
            let mut query = vec![("limit", USERS_PER_PAGE)];
            if let Some(cursor) = cursor.as_deref() {
                query.push(("cursor", cursor));
            }
            let Some(page) = self.json(http, "/api/v2/admin/users", &query, None).await? else {
                return Ok(None);
            };
            let items = page
                .get("items")
                .and_then(Value::as_array)
                .ok_or_else(malformed)?;
            accounts.extend(items.iter().cloned());
            if page.pointer("/page/has_more") != Some(&Value::Bool(true)) {
                return Ok(Some(Users {
                    accounts,
                    complete: true,
                }));
            }
            let next = page
                .pointer("/page/next_cursor")
                .and_then(Value::as_str)
                .filter(|next| !next.is_empty())
                .ok_or_else(malformed)?;
            cursor = Some(next.to_owned());
        }
        tracing::warn!(
            pages = MOST_USER_PAGES,
            "the Silo server named more pages of users than are read"
        );
        Ok(Some(Users {
            accounts,
            complete: false,
        }))
    }

    /// One item as the administrator's catalog lists it, whose `poster_url` is always a
    /// path on the server, unlike the one of the regular catalog, which can be the address
    /// of a store or of a metadata provider. Nothing when the server refused the request
    /// or does not list the item (Silo lists films, series and episodes there).
    pub async fn admin_item(
        &self,
        http: &Outbound,
        item: &str,
    ) -> Result<Option<Value>, SiloError> {
        if !is_id(item) {
            return Ok(None);
        }
        let answer = self
            .json(
                http,
                "/api/v2/admin/catalog/items",
                &[("content_ids", item), ("limit", "1")],
                None,
            )
            .await?;
        Ok(answer
            .as_ref()
            .and_then(|answer| answer.pointer("/items/0"))
            .filter(|found| found.get("content_id").and_then(Value::as_str) == Some(item))
            .cloned())
    }

    /// Ends one login session of an account, with the key of an administrator:
    /// `DELETE /api/v2/admin/users/{account}/login-sessions/{session}`. Whether the
    /// session is gone: Silo ended it, or it was gone already (404). False when Silo
    /// refused the request, or for ids that do not have the form that Silo gives.
    pub async fn end_login_session(
        &self,
        http: &Outbound,
        account: &str,
        session: &str,
    ) -> Result<bool, SiloError> {
        if account.is_empty()
            || !account.bytes().all(|byte| byte.is_ascii_digit())
            || !is_session_id(session)
        {
            return Ok(false);
        }
        let url = self.address(&format!(
            "/api/v2/admin/users/{account}/login-sessions/{session}"
        ));
        let response = http
            .keyed_client(&url, self.never_check_certificate)
            .delete(&url)
            .timeout(self.timeout.unwrap_or(TIME_LIMIT))
            .bearer_auth(self.token)
            .send()
            .await
            .map_err(|error| SiloError::Unreachable(without_address(error)))?;
        let status = response.status();
        if status.is_success() || status == reqwest::StatusCode::NOT_FOUND {
            return Ok(true);
        }
        tracing::warn!(%status, "the Silo server did not end the login session");
        Ok(false)
    }

    /// The picture at a signed path of the server, at most `limit` bytes. Nothing when
    /// the path is not one of the server, or the server refused the request or sent
    /// more.
    ///
    /// A signed path needs no key, so the request carries none, and it follows no
    /// redirect.
    pub async fn picture(
        &self,
        http: &Outbound,
        path: &str,
        limit: usize,
    ) -> Result<Option<Vec<u8>>, SiloError> {
        if !is_server_path(path) {
            return Ok(None);
        }
        let url = self.address(path);
        let response = http
            .direct_client(&url, self.never_check_certificate)
            .get(&url)
            .timeout(self.timeout.unwrap_or(TIME_LIMIT))
            .send()
            .await
            .map_err(|error| SiloError::Unreachable(without_address(error)))?;
        if !response.status().is_success() {
            return Ok(None);
        }
        body_within(response, limit)
            .await
            .map_err(|error| SiloError::Unreachable(without_address(error)))
    }
}

/// The e-mail address of a Silo account, or nothing for the placeholder that Silo gives
/// an account without one (`<name>@plugin-<id>.invalid`).
pub fn real_email(email: &str) -> String {
    let email = email.trim();
    let is_real = email.contains('@') && !email.to_ascii_lowercase().ends_with(".invalid");
    if is_real {
        email.to_owned()
    } else {
        String::new()
    }
}

/// Opens a login session at the Silo server at `url` (complete, without a slash at the
/// end) with a name and a password: `POST /api/v2/auth/login`.
///
/// `Ok(None)` when Silo refused the name or the password, or the account may not log in
/// with a password: 401 and 403. An error for any other answer that is no success (a
/// proxy's 404, a 429, a 5xx), when Silo could not be reached, or when it sent no
/// tokens: the password may still be right. The request checks the certificate of the
/// server whatever the settings of the homepage item say, because it carries a
/// password, as the login of Jellyfin does.
pub async fn sign_in(
    http: &Outbound,
    url: &str,
    (username, password): (&str, &str),
    device: Device<'_>,
) -> Result<Option<Session>, SiloError> {
    let address = format!("{url}/api/v2/auth/login");
    let mut request = http
        .keyed_client_for(&address)
        .post(&address)
        .timeout(SIGN_IN_TIME)
        .header("X-Silo-Device-Id", device.id)
        .header("X-Silo-Device-Name", device.name);
    if let Some(address) = device.address {
        request = request.header("X-Forwarded-For", address.to_string());
    }
    let response = request
        .json(&json!({"username": username, "password": password}))
        .send()
        .await
        .map_err(|error| SiloError::Unreachable(without_address(error)))?;
    let status = response.status();
    if status == reqwest::StatusCode::UNAUTHORIZED || status == reqwest::StatusCode::FORBIDDEN {
        tracing::info!(%status, "Silo refused the login");
        return Ok(None);
    }
    if !status.is_success() {
        return Err(SiloError::Unreachable(format!(
            "the server answered the login with {status}"
        )));
    }
    let answer: Value = response
        .json()
        .await
        .map_err(|error| SiloError::Unreachable(without_address(error)))?;
    let token = |name: &str| {
        answer
            .get(name)
            .and_then(Value::as_str)
            .filter(|token| !token.is_empty())
            .map(str::to_owned)
    };
    let (Some(access_token), Some(refresh_token)) = (token("access_token"), token("refresh_token"))
    else {
        return Err(SiloError::Unreachable(
            "the server sent no tokens for the login".to_owned(),
        ));
    };
    let email = answer
        .pointer("/user/email")
        .and_then(Value::as_str)
        .map_or_else(String::new, real_email);
    let Some(account_name) = answer
        .pointer("/user/username")
        .and_then(Value::as_str)
        .filter(|name| !name.is_empty())
    else {
        return Err(SiloError::Unreachable(
            "the server named no account for the login".to_owned(),
        ));
    };
    let is_admin = answer.pointer("/user/role").and_then(Value::as_str) == Some("admin");
    let temporary_password =
        answer.pointer("/user/password_change_required") == Some(&Value::Bool(true));
    let account_id = match answer.pointer("/user/id") {
        Some(Value::String(id)) => Some(id.clone()),
        Some(Value::Number(id)) => Some(id.to_string()),
        _ => None,
    }
    .filter(|id| !id.is_empty() && id.len() <= 20 && id.bytes().all(|byte| byte.is_ascii_digit()));
    let session_id = token_session_id(&access_token);
    Ok(Some(Session {
        access_token,
        refresh_token,
        email,
        username: account_name.to_owned(),
        is_admin,
        temporary_password,
        account_id,
        session_id,
    }))
}

/// The id of the login session that an access token of Silo names: the claim
/// `session_id` of the JSON Web Token, when it has the form of a UUID. The token comes
/// from Silo itself, over the request that carried the password, so its signature is not
/// checked here; the id only says which session to end.
pub fn token_session_id(access_token: &str) -> Option<String> {
    use base64::Engine as _;
    let payload = access_token.split('.').nth(1)?;
    let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(payload.trim_end_matches('='))
        .ok()?;
    let claims: Value = serde_json::from_slice(&bytes).ok()?;
    let id = claims.get("session_id")?.as_str()?;
    is_session_id(id).then(|| id.to_owned())
}

/// Whether the text has the form of the id of a login session of Silo: a UUID.
pub fn is_session_id(id: &str) -> bool {
    let groups: Vec<&str> = id.split('-').collect();
    groups.len() == 5
        && groups.iter().zip([8, 4, 4, 4, 12]).all(|(group, length)| {
            group.len() == length && group.bytes().all(|byte| byte.is_ascii_hexdigit())
        })
}

/// Ends the login session of an access token: `POST /api/v2/auth/logout`. Whether Silo
/// ended it.
pub async fn sign_out(http: &Outbound, url: &str, access_token: &str) -> Result<bool, SiloError> {
    let address = format!("{url}/api/v2/auth/logout");
    let response = http
        .keyed_client_for(&address)
        .post(&address)
        .timeout(SIGN_IN_TIME)
        .bearer_auth(access_token)
        .send()
        .await
        .map_err(|error| SiloError::Unreachable(without_address(error)))?;
    Ok(response.status().is_success())
}

/// An account of Silo that took a name and a password.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checked {
    /// The user name of the account at Silo.
    pub username: String,
    /// The e-mail address of the account, possibly empty.
    pub email: String,
    /// Whether the account is an administrator of Silo.
    pub is_admin: bool,
}

/// What a password check with Silo decided.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoginVerdict {
    /// Silo took the password, the session was ended, and the password is not temporary.
    Accepted(Checked),
    /// Silo refused the name or the password: 401 or 403.
    Refused,
    /// The password was not refused, but the login does not count. The session could not
    /// be ended, or the password is temporary and must be changed in Silo first.
    NotCounted,
}

/// Checks a name and a password with the Silo server at `url`, for the login back end
/// `silo`: a login, and a log-out of that session at once. The login counts only when
/// the log-out succeeds, as for Jellyfin, so Organizr keeps no session of Silo open.
///
/// A temporary password, which the account must change in Silo first, does not count:
/// it would become the Organizr password and keep working there after Silo replaced it.
/// A refusal ([`LoginVerdict::Refused`]) is the only answer that means the password is
/// wrong. The other answers that do not count leave the password unjudged.
pub async fn check_password(
    http: &Outbound,
    url: &str,
    username: &str,
    password: &str,
    address: Option<IpAddr>,
) -> Result<LoginVerdict, SiloError> {
    let (id, name) = CHECK_DEVICE;
    let device = Device { id, name, address };
    let Some(session) = sign_in(http, url, (username, password), device).await? else {
        return Ok(LoginVerdict::Refused);
    };
    if !sign_out(http, url, &session.access_token).await? {
        tracing::warn!(
            "Silo took the login, but did not end the session; the login does not count"
        );
        return Ok(LoginVerdict::NotCounted);
    }
    if session.temporary_password {
        tracing::info!(
            "Silo took a temporary password, which must be changed in Silo first; the login does not count"
        );
        return Ok(LoginVerdict::NotCounted);
    }
    Ok(LoginVerdict::Accepted(Checked {
        username: session.username,
        email: session.email,
        is_admin: session.is_admin,
    }))
}

/// The signed path of a picture in the details of an item: the poster for `Primary`,
/// and for `Backdrop` the wide picture of the item, or else the one of its series.
pub fn picture_path<'a>(details: &'a Value, picture: &str) -> Option<&'a str> {
    let fields: &[&str] = match picture {
        "Primary" => &["poster_url"],
        "Backdrop" => &["backdrop_url", "series_backdrop_url"],
        _ => &[],
    };
    fields.iter().find_map(|name| {
        details
            .get(*name)
            .and_then(Value::as_str)
            .filter(|path| is_server_path(path))
    })
}

/// What the items of one answer share: the settings, and who asks.
#[derive(Clone)]
pub struct ItemContext<'a> {
    /// Whether the caller sees who plays, and from which address.
    pub show_names: bool,
    /// The address of an item in the web interface of the server, with `{id}` where the
    /// id goes.
    pub link: &'a str,
    /// Whether an item opens in a tab of Organizr.
    pub open_tab: bool,
    /// The name of that tab.
    pub tab_name: &'a str,
    /// The width and the height of a poster.
    pub poster: (u32, u32),
    /// The width and the height of a wide picture.
    pub wide: (u32, u32),
    /// A text that changes with each answer. It makes the address of a picture new,
    /// so the server fetches the picture again.
    pub fresh: &'a str,
}

impl std::fmt::Debug for ItemContext<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ItemContext")
            .field("show_names", &self.show_names)
            .finish_non_exhaustive()
    }
}

/// A value as a text: a text, or a number written out. Anything else is empty.
fn text(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Number(number)) => number.to_string(),
        _ => String::new(),
    }
}

/// The type of a Silo item as the homepage names it. Nothing for a type that it does not
/// show: books and manga are read, not played.
fn shown_type(silo_type: &str) -> Option<&'static str> {
    match silo_type {
        "movie" => Some("movie"),
        "series" | "season" | "episode" => Some("tv"),
        "audiobook" | "podcast" | "podcast_episode" => Some("music"),
        _ => None,
    }
}

/// How a session is played, in the words of the homepage: `Direct Play`, `Remux`,
/// `Direct Stream` or `Transcode`, one for each method of Silo.
///
/// Silo names the method of the whole session in `effective_play_method`: `direct`
/// (the file as it is), `remux` (the same streams in another container),
/// `direct_stream` (the video copied, the audio converted) or `transcode`. Older rows
/// carry only `play_method`, with the same words. An unknown method reads as
/// `Direct Play`, as for Emby and Jellyfin.
pub fn stream_type(method: &str) -> &'static str {
    match method {
        "transcode" => "Transcode",
        "direct_stream" => "Direct Stream",
        "remux" => "Remux",
        _ => "Direct Play",
    }
}

/// The address of the route that gives a picture of the server.
fn picture_route(picture: &str, id: &str, (width, height): (u32, u32), key: &str) -> String {
    let id = urlencoding(id);
    let key = urlencoding(key);
    format!(
        "api/v2/homepage/image?source={SOURCE}&type={picture}&img={id}&height={height}&width={width}&key={key}"
    )
}

/// A text for a query, with the `:` of a Silo id escaped.
fn urlencoding(text: &str) -> String {
    text.replace(':', "%3A")
}

/// Always use the image handler so it can select the current profile's cache.
fn pictures(id: &str, context: &ItemContext<'_>, out: &mut Map<String, Value>) {
    let key = |ending: &str| format!("{id}-{ending}");
    let mut set = |field: &str, original: &str, picture: &str, size, ending: &str| {
        let key = key(ending);
        let route = picture_route(picture, id, size, &key);
        out.insert(field.to_owned(), json!(route));
        out.insert(
            original.to_owned(),
            json!(format!("{route}${}", context.fresh)),
        );
    };
    set(
        "imageURL",
        "originalImage",
        "Primary",
        context.poster,
        "list",
    );
    set(
        "nowPlayingImageURL",
        "nowPlayingOriginalImage",
        "Backdrop",
        context.wide,
        "np",
    );
    out.insert("thumb".to_owned(), json!(id));
    out.insert("key".to_owned(), json!(key("list")));
    out.insert("nowPlayingThumb".to_owned(), json!(id));
    out.insert("nowPlayingKey".to_owned(), json!(key("np")));
    out.insert("imageType".to_owned(), json!("Primary"));
    out.insert("nowPlayingImageType".to_owned(), json!("Backdrop"));
}

/// The fields that every item has, whatever it comes from.
fn common(
    id: &str,
    shown: &str,
    (title, now_playing_title, bottom): (String, String, Value),
    context: &ItemContext<'_>,
) -> Map<String, Value> {
    let mut out = Map::new();
    out.insert("type".to_owned(), json!(shown));
    out.insert("title".to_owned(), json!(title));
    out.insert("secondaryTitle".to_owned(), json!(""));
    out.insert("summary".to_owned(), json!(""));
    out.insert("ratingKey".to_owned(), json!(id));
    out.insert("metadataKey".to_owned(), json!(id));
    out.insert("uid".to_owned(), json!(id));
    out.insert("nowPlayingTitle".to_owned(), json!(now_playing_title));
    out.insert("nowPlayingBottom".to_owned(), bottom);
    let address = if context.link.is_empty() {
        Value::Null
    } else {
        json!(context.link.replace("{id}", id))
    };
    out.insert("address".to_owned(), address);
    out.insert("openTab".to_owned(), json!(context.open_tab));
    out.insert("tabName".to_owned(), json!(context.tab_name));
    pictures(id, context, &mut out);
    out
}

/// The titles of an item: the title of the card, the title over the wide picture, and
/// the line under it.
fn titles(
    silo_type: &str,
    title: String,
    series: Option<String>,
    (season, episode): (Option<&Value>, Option<&Value>),
    year: Option<&Value>,
) -> (String, String, Value) {
    match (silo_type, series) {
        ("episode", Some(series)) => (
            series.clone(),
            format!("{series} - {title}"),
            json!(format!("S{} · E{}", text(season), text(episode))),
        ),
        _ => (
            title.clone(),
            title,
            year.filter(|year| !year.is_null())
                .cloned()
                .unwrap_or_else(|| json!("")),
        ),
    }
}

/// How a session plays: the player, and the codecs before and after the server. The
/// video line says how the whole session plays; the audio line says `Transcode` when
/// Silo converts the audio, as a direct stream does.
fn user_stream(row: &Value, decision: &str) -> Value {
    let field = |name: &str| text(row.get(name));
    let platform = row
        .get("device_platform")
        .and_then(Value::as_str)
        .filter(|platform| !platform.is_empty())
        .map_or_else(|| field("client_name"), str::to_owned);
    let audio =
        if decision == "Direct Stream" || row.get("transcode_audio") == Some(&Value::Bool(true)) {
            "Transcode"
        } else {
            decision
        };
    json!({
        "platform": platform,
        "product": field("client_name"),
        "device": field("client_label"),
        "stream": decision,
        "videoResolution": field("source_video_resolution"),
        "throttled": false,
        "sourceVideoCodec": field("source_video_codec"),
        "videoCodec": field("target_video_codec"),
        "audioCodec": field("target_audio_codec"),
        "sourceAudioCodec": field("source_audio_codec"),
        "videoDecision": decision,
        "audioDecision": audio,
        "container": field("source_container"),
        "audioChannels": row.get("target_audio_channels").cloned().unwrap_or(Value::Null),
    })
}

/// One live session of `GET /api/v2/admin/sessions` in the form of the homepage.
/// Nothing for a session of a type that the homepage does not show, or without an id.
pub fn session_item(row: &Value, context: &ItemContext<'_>) -> Option<Value> {
    let id = text(row.get("media_item_id"));
    let silo_type = text(row.get("media_type"));
    let shown = shown_type(&silo_type)?;
    if !is_id(&id) {
        return None;
    }
    let series = row
        .get("series_title")
        .and_then(Value::as_str)
        .filter(|series| !series.is_empty())
        .map(str::to_owned);
    let names = titles(
        &silo_type,
        text(row.get("media_title")),
        series,
        (row.get("season_number"), row.get("episode_number")),
        None,
    );
    let mut out = common(&id, shown, names, context);

    let position = row.get("position_seconds").and_then(Value::as_f64);
    let duration = row.get("file_duration").and_then(Value::as_f64);
    let watched = match (position, duration) {
        (Some(position), Some(duration)) if duration > 0.0 => {
            (position * 100.0 / duration).clamp(0.0, 100.0).floor()
        }
        _ => 0.0,
    };
    let method = row
        .get("effective_play_method")
        .and_then(Value::as_str)
        .filter(|method| !method.is_empty())
        .or_else(|| row.get("play_method").and_then(Value::as_str))
        .unwrap_or_default();
    let decision = stream_type(method);
    let paused = row.get("is_paused") == Some(&Value::Bool(true));
    let (user, address) = if context.show_names {
        (
            text(row.get("username")),
            row.get("client_ip")
                .and_then(Value::as_str)
                .filter(|ip| !ip.is_empty())
                .unwrap_or("x.x.x.x")
                .to_owned(),
        )
    } else {
        (String::new(), "x.x.x.x".to_owned())
    };
    let local = row.get("stream_location").and_then(Value::as_str) == Some("local");

    out.insert("elapsed".to_owned(), json!(position.map(f64::floor)));
    out.insert("duration".to_owned(), json!(duration));
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the number is a whole percentage between 0 and 100"
    )]
    out.insert("watched".to_owned(), json!(watched as i64));
    out.insert("transcoded".to_owned(), json!(100));
    out.insert("stream".to_owned(), json!(method));
    out.insert("id".to_owned(), json!(""));
    out.insert("session".to_owned(), json!(text(row.get("session_id"))));
    out.insert(
        "bandwidth".to_owned(),
        row.get("stream_bitrate_kbps")
            .filter(|rate| !rate.is_null())
            .cloned()
            .unwrap_or_else(|| json!("")),
    );
    out.insert(
        "bandwidthType".to_owned(),
        json!(if local { "lan" } else { "wan" }),
    );
    out.insert(
        "sessionType".to_owned(),
        // A direct stream converts the audio, so it is encoded again in part.
        json!(if matches!(decision, "Transcode" | "Direct Stream") {
            "Transcoding"
        } else {
            "Direct Playing"
        }),
    );
    out.insert(
        "state".to_owned(),
        json!(if paused { "pause" } else { "play" }),
    );
    out.insert("user".to_owned(), json!(user));
    out.insert("userThumb".to_owned(), json!(""));
    out.insert("userAddress".to_owned(), json!(address));
    out.insert("userStream".to_owned(), user_stream(row, decision));
    // A session names no plot or actors; the details pop-up asks for them.
    out.insert("metadata".to_owned(), metadata_of(&json!({}), &id));
    Some(Value::Object(out))
}

/// Gives each viewer of live TV without a `playback` the one of the channel's stream. The
/// first Silo with live TV (before 2026-12-28) named it only there.
fn add_playback(viewers: &mut [Value], ingests: Option<&Value>) {
    let ingests = ingests.and_then(Value::as_array);
    for viewer in viewers {
        let id = text(viewer.get("ingest_id"));
        if id.is_empty() || viewer.get("playback").is_some_and(Value::is_object) {
            continue;
        }
        let playback = ingests
            .into_iter()
            .flatten()
            .find(|ingest| text(ingest.get("id")) == id)
            .and_then(|ingest| ingest.get("playback"));
        if let (Some(playback), Some(viewer)) = (playback, viewer.as_object_mut()) {
            viewer.insert("playback".to_owned(), playback.clone());
        }
    }
}

/// Whether a viewer of live TV still watches.
fn is_watching(viewer: &Value) -> bool {
    viewer.get("state").and_then(Value::as_str) != Some("ended")
}

/// The path on the server of the logo of a channel that someone watches now.
pub fn logo_path<'a>(viewers: &'a [Value], channel: &str) -> Option<&'a str> {
    viewers
        .iter()
        .find(|viewer| is_watching(viewer) && text(viewer.get("channel_id")) == channel)?
        .get("channel_logo_url")
        .and_then(Value::as_str)
        .filter(|path| is_server_path(path))
}

/// The path of a logo without its signature, which changes while the logo stays the same.
/// Silo gives another logo another path.
pub fn logo_version(path: &str) -> &str {
    path.split('?').next().unwrap_or(path)
}

/// The bandwidth of a viewer of live TV, or an empty text. Silo measures what it sends only
/// for a stream that it packages; a player that gets the stream of the source as it is
/// receives what comes in.
fn live_bandwidth(viewer: &Value) -> Value {
    let copies = viewer.pointer("/playback/method").and_then(Value::as_str) == Some("copy");
    viewer
        .pointer("/playback/health/output_bitrate_kbps")
        .or_else(|| {
            viewer
                .pointer("/playback/source/bitrate_kbps")
                .filter(|_| copies)
        })
        .filter(|rate| rate.is_number())
        .cloned()
        .unwrap_or_else(|| json!(""))
}

/// One viewer of `GET /api/v2/admin/tv/streams` in the form of the homepage. Nothing for a
/// session that has ended.
///
/// The card names the program and the channel, and shows the logo of the channel. A
/// channel is no item of the catalog, so it has no details and no link, and a live stream
/// has no length (`live`). Silo names the profile that watches, not the account, and no
/// address.
pub fn live_item(viewer: &Value, context: &ItemContext<'_>) -> Option<Value> {
    if !is_watching(viewer) {
        return None;
    }
    let field = |name: &str| text(viewer.get(name));
    let play = |path: &str| text(viewer.pointer(&format!("/playback/{path}")));
    let channel = [field("channel_number"), field("channel_name")]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    let program = field("program_title");
    let (title, bottom) = match (program.is_empty(), channel.is_empty()) {
        (false, false) => (program, format!("Live · {channel}")),
        (false, true) => (program, "Live TV".to_owned()),
        (true, false) => (channel, "Live TV".to_owned()),
        (true, true) => ("Live TV".to_owned(), String::new()),
    };
    let method = play("method");
    let decision = stream_type(&method);
    // Silo names no method until the stream plays, and a stream that has lost its source
    // stands still.
    let waiting = match field("state").as_str() {
        "starting" => Some("Starting"),
        "reconnecting" => Some("Reconnecting"),
        _ if method.is_empty() => Some("Live"),
        _ => None,
    };
    let platform = field("device_platform");
    let product = field("client_name");
    let id = field("channel_id");
    let path = logo_path(std::slice::from_ref(viewer), &id).filter(|_| is_id(&id));
    let (logo, new_logo) = path.map_or((json!(""), Value::Null), |path| {
        // Another logo gets another address, so the browser asks for it.
        let version = logo_version(path);
        let name = picture_name(version, LOGO, context.poster, "logo-list").unwrap_or_default();
        let logo = picture_route(LOGO, &id, context.poster, &format!("{id}-{name}"));
        (json!(logo), json!(format!("{logo}${}", context.fresh)))
    });
    let resolution = viewer
        .pointer("/playback/video/height")
        .and_then(Value::as_i64)
        .map_or_else(String::new, |height| format!("{height}p"));
    let encodes = matches!(decision, "Transcode" | "Direct Stream");
    let paused = viewer.get("paused") == Some(&Value::Bool(true));
    Some(json!({
        "type": "tv",
        "live": true,
        "title": title,
        "secondaryTitle": "",
        "summary": "",
        "uid": field("session_id"),
        "session": field("session_id"),
        "nowPlayingTitle": title,
        "nowPlayingBottom": bottom,
        "imageURL": logo,
        "originalImage": new_logo,
        "nowPlayingImageURL": logo,
        "nowPlayingOriginalImage": new_logo,
        "address": null,
        "openTab": false,
        "tabName": "",
        "watched": 0,
        "stream": method,
        "bandwidth": live_bandwidth(viewer),
        "bandwidthType": null,
        "sessionType": waiting.unwrap_or(if encodes { "Transcoding" } else { "Direct Playing" }),
        "state": match waiting {
            _ if paused => "pause",
            Some("Starting" | "Reconnecting") => "wait",
            _ => "play",
        },
        "user": if context.show_names { field("profile_name") } else { String::new() },
        "userThumb": "",
        "userAddress": "",
        "userStream": {
            "platform": if platform.is_empty() { product.clone() } else { platform },
            "product": product,
            "device": field("device_platform"),
            "stream": decision,
            "videoResolution": resolution,
            "throttled": false,
            "sourceVideoCodec": play("source/video_codec"),
            "videoCodec": play("video/codec"),
            "sourceAudioCodec": play("source/audio_codec"),
            "audioCodec": play("audio/codec"),
            "videoDecision": decision,
            // Empty for a channel without audio, and while nothing is known.
            "audioDecision": match play("audio/action").as_str() {
                "copy" if encodes => "Direct Play",
                "copy" => decision,
                "transcode" => "Transcode",
                _ => "",
            },
            "container": play("source/input"),
            "audioChannels": viewer.pointer("/playback/audio/channels"),
        },
    }))
}

/// The plot, the genres and the actors of an item of the catalog.
fn metadata_of(item: &Value, id: &str) -> Value {
    let genres = item
        .get("genres")
        .and_then(Value::as_array)
        .map_or_else(|| json!(""), |genres| json!(genres));
    // Silo's photos of actors are short-lived links of its own, so the details show the
    // names and the roles only.
    let actors = item.get("cast").and_then(Value::as_array).map_or_else(
        || json!(""),
        |cast| {
            json!(
                cast.iter()
                    .filter(|person| !text(person.get("character")).is_empty())
                    .map(|person| json!({
                        "name": text(person.get("name")),
                        "role": text(person.get("character")),
                        "thumb": "",
                    }))
                    .collect::<Vec<_>>()
            )
        },
    );
    let runtime = item
        .get("runtime")
        .and_then(Value::as_i64)
        .map_or_else(String::new, |minutes| (minutes * 60_000).to_string());
    json!({
        "guid": id,
        "summary": text(item.get("overview")),
        "rating": text(item.get("rating_tmdb")),
        "duration": runtime,
        "originallyAvailableAt": text(item.get("release_date")),
        "year": item.get("year").filter(|year| !year.is_null()).cloned().unwrap_or_else(|| json!("")),
        "tagline": text(item.get("tagline")),
        "genres": genres,
        "actors": actors,
    })
}

/// One item of the catalog (`CatalogItem` or `CatalogItemDetail`) in the form of the
/// homepage. Nothing for an item of a type that the homepage does not show.
pub fn catalog_item(item: &Value, context: &ItemContext<'_>) -> Option<Value> {
    let id = text(item.get("content_id"));
    let silo_type = text(item.get("type"));
    let shown = shown_type(&silo_type)?;
    if !is_id(&id) {
        return None;
    }
    let series = item
        .get("series_title")
        .and_then(Value::as_str)
        .filter(|series| !series.is_empty())
        .map(str::to_owned);
    let names = titles(
        &silo_type,
        text(item.get("title")),
        series,
        (item.get("season_number"), item.get("episode_number")),
        item.get("year"),
    );
    let mut out = common(&id, shown, names, context);
    out.insert("summary".to_owned(), json!(text(item.get("overview"))));
    out.insert("metadata".to_owned(), metadata_of(item, &id));
    Some(Value::Object(out))
}

/// The entries of a list of sessions that the homepage shows.
pub fn session_items(list: &Value, context: &ItemContext<'_>) -> Vec<Value> {
    list.as_array()
        .into_iter()
        .flatten()
        .filter_map(|row| session_item(row, context))
        .collect()
}

/// The entries of a list of live TV viewers that the homepage shows.
pub fn live_items(viewers: &[Value], context: &ItemContext<'_>) -> Vec<Value> {
    viewers
        .iter()
        .filter_map(|viewer| live_item(viewer, context))
        .collect()
}

/// The entries of a list of the catalog that the homepage shows.
pub fn catalog_items(list: &Value, context: &ItemContext<'_>) -> Vec<Value> {
    list.as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| catalog_item(item, context))
        .collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{
        ItemContext, catalog_item, catalog_items, is_device_id, is_id, is_server_path,
        is_session_id, live_item, picture_path, session_item, session_items, token_session_id,
    };

    /// An access token with the given claims, in the form of Silo's.
    fn token(claims: &serde_json::Value) -> String {
        use base64::Engine as _;
        let claims = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(claims.to_string());
        format!("eyJhbGciOiJIUzI1NiJ9.{claims}.signature")
    }

    #[test]
    fn the_access_token_names_its_login_session() {
        let id = "6f1c2a1e-8d3b-4f0e-9a7c-2b5d8e1f3a4c";
        assert_eq!(
            token_session_id(&token(&json!({"user_id": 4, "session_id": id}))).as_deref(),
            Some(id)
        );
        // Something that is no UUID could name another path at Silo.
        assert_eq!(
            token_session_id(&token(&json!({"session_id": "../users/1"}))),
            None
        );
        assert_eq!(token_session_id(&token(&json!({"user_id": 4}))), None);
        assert_eq!(token_session_id("no-token"), None);
        assert_eq!(token_session_id("a.!!!.c"), None);
    }

    #[test]
    fn session_ids_are_uuids() {
        assert!(is_session_id("6f1c2a1e-8d3b-4f0e-9a7c-2b5d8e1f3a4c"));
        assert!(!is_session_id("6f1c2a1e-8d3b-4f0e-9a7c-2b5d8e1f3a4"));
        assert!(!is_session_id("6f1c2a1e-8d3b-4f0e-9a7c-2b5d8e1f3a4g"));
        assert!(!is_session_id("6f1c2a1e8d3b4f0e9a7c2b5d8e1f3a4c"));
    }

    #[test]
    fn device_ids_have_the_form_that_silo_records() {
        assert!(is_device_id(
            "organizr-1b4e28ba-2fa1-41d2-883f-0016d3cca427"
        ));
        assert!(is_device_id("a.b_c:d"));
        assert!(!is_device_id(""));
        assert!(!is_device_id("two words"));
        assert!(!is_device_id("a,b"));
        assert!(!is_device_id(&"a".repeat(129)));
    }

    fn context() -> ItemContext<'static> {
        ItemContext {
            show_names: true,
            link: "https://silo.example.com/item/{id}",
            open_tab: false,
            tab_name: "",
            poster: (200, 300),
            wide: (1200, 675),
            fresh: "f",
        }
    }

    #[test]
    fn a_stream_of_the_source_as_it_is_has_the_bandwidth_of_the_source() {
        let viewer = json!({
            "session_id": "1", "channel_id": "7", "channel_name": "News", "state": "ready",
            "delivery": "direct", "device_platform": "tvOS",
            "playback": {
                "method": "copy", "health": {},
                "source": {"bitrate_kbps": 8000, "video_codec": "h264"},
                "video": {"action": "copy", "codec": "h264"}, "audio": {"action": "copy"},
            },
        });
        let item = live_item(&viewer, &context()).expect("an item");
        assert_eq!(item["bandwidth"], 8000);
        assert_eq!(item["sessionType"], "Direct Playing");
        assert_eq!(item["userStream"]["stream"], "Direct Play");
        assert_eq!(item["userStream"]["audioDecision"], "Direct Play");
        assert_eq!(item["userStream"]["device"], "tvOS");
    }

    #[test]
    fn a_viewer_without_playback_gets_the_one_of_the_channel() {
        let mut viewers = [
            json!({"ingest_id": "i-1", "channel_id": "7", "state": "ready"}),
            json!({"ingest_id": "i-1", "channel_id": "7", "playback": {"method": "copy"}}),
            json!({"channel_id": "8", "state": "starting"}),
        ];
        let ingests = json!([{"id": "i-1", "playback": {
            "method": "transcode", "audio": {"action": "none"},
        }}]);
        super::add_playback(&mut viewers, Some(&ingests));
        assert_eq!(viewers[1]["playback"]["method"], "copy");
        assert!(viewers[2].get("playback").is_none());

        let item = live_item(&viewers[0], &context()).expect("an item");
        assert_eq!(item["sessionType"], "Transcoding");
        // The channel has no audio.
        assert_eq!(item["userStream"]["audioDecision"], "");
    }

    fn episode_session() -> serde_json::Value {
        json!({
            "session_id": "s1", "username": "robin", "client_ip": "192.0.2.50",
            "client_name": "Silo Web", "client_label": "Chrome on Mac",
            "media_item_id": "episode-1", "media_type": "episode",
            "media_title": "The One", "series_title": "The Show",
            "season_number": 2, "episode_number": 3,
            "position_seconds": 600.5, "file_duration": 2400,
            "is_paused": true, "effective_play_method": "transcode",
            "stream_bitrate_kbps": 4000, "stream_location": "remote",
            "source_video_codec": "hevc", "target_video_codec": "h264",
        })
    }

    #[test]
    fn ids_hold_no_path() {
        assert!(is_id("movie:heat-1995"));
        assert!(is_id("series-tvdb-81189"));
        assert!(is_id("42"));
        for bad in ["", "a/b", "..", "a.b", "a%2Fb", "a b", &"x".repeat(129)] {
            assert!(!is_id(bad), "{bad}");
        }
    }

    #[test]
    fn only_paths_of_the_server_are_fetched() {
        assert!(is_server_path("/api/v2/item-posters/movie:1?sig=abc&exp=1"));
        assert!(is_server_path("/api/v2/artwork/ab/cd.jpg?sig=x"));
        assert!(is_server_path("/api/v2/item-posters/movie%3A1?sig=a%2Bb"));
        for bad in [
            "/api/v2/%2e%2e/%2E%2E/admin",
            "/api/v2/x%2f..%2fadmin",
            "/api/v2/x%5cadmin",
            "https://other.example.com/api/v2/artwork/x",
            "//other.example.com/api/v2/x",
            "/api/v2/../admin",
            "/api/v1/downloads/1",
            "/api/v2//x",
            "/api/v2/a\\b",
        ] {
            assert!(!is_server_path(bad), "{bad}");
        }
    }

    #[test]
    fn a_session_of_an_episode_reads_as_the_show() {
        let item = session_item(&episode_session(), &context()).expect("an item");
        assert_eq!(item["type"], "tv");
        assert_eq!(item["title"], "The Show");
        assert_eq!(item["nowPlayingTitle"], "The Show - The One");
        assert_eq!(item["nowPlayingBottom"], "S2 · E3");
        assert_eq!(item["state"], "pause");
        assert_eq!(item["watched"], 25);
        assert_eq!(item["bandwidth"], 4000);
        assert_eq!(item["bandwidthType"], "wan");
        assert_eq!(item["user"], "robin");
        assert_eq!(item["userAddress"], "192.0.2.50");
        assert_eq!(item["address"], "https://silo.example.com/item/episode-1");
        assert_eq!(item["key"], "episode-1-list");
        assert_eq!(
            item["nowPlayingImageURL"],
            "api/v2/homepage/image?source=silo&type=Backdrop&img=episode-1&height=675&width=1200&key=episode-1-np"
        );
        assert_eq!(item["userStream"]["sourceVideoCodec"], "hevc");
    }

    #[test]
    fn each_play_method_has_its_own_word() {
        for (method, word) in [
            ("direct", "Direct Play"),
            ("remux", "Remux"),
            ("direct_stream", "Direct Stream"),
            ("transcode", "Transcode"),
            ("", "Direct Play"),
            ("something_new", "Direct Play"),
        ] {
            assert_eq!(super::stream_type(method), word, "{method}");
        }
        let mut remux = episode_session();
        remux["effective_play_method"] = json!("remux");
        let item = session_item(&remux, &context()).expect("an item");
        // Nothing is encoded again, so the session plays directly.
        assert_eq!(item["sessionType"], "Direct Playing");
        assert_eq!(item["userStream"]["videoDecision"], "Remux");
        let item = session_item(&episode_session(), &context()).expect("an item");
        assert_eq!(item["sessionType"], "Transcoding");
        assert_eq!(item["userStream"]["videoDecision"], "Transcode");
        // A direct stream copies the video and converts the audio.
        let mut direct_stream = episode_session();
        direct_stream["effective_play_method"] = json!("direct_stream");
        let item = session_item(&direct_stream, &context()).expect("an item");
        assert_eq!(item["sessionType"], "Transcoding");
        assert_eq!(item["userStream"]["stream"], "Direct Stream");
        assert_eq!(item["userStream"]["videoDecision"], "Direct Stream");
        assert_eq!(item["userStream"]["audioDecision"], "Transcode");
    }

    #[test]
    fn names_and_addresses_are_hidden_without_the_level() {
        let mut hidden = context();
        hidden.show_names = false;
        let item = session_item(&episode_session(), &hidden).expect("an item");
        assert_eq!(item["user"], "");
        assert_eq!(item["userAddress"], "x.x.x.x");
    }

    #[test]
    fn pictures_always_use_the_profile_aware_route() {
        let item = session_item(&episode_session(), &context()).expect("an item");
        let url = item["imageURL"].as_str().expect("a text");
        assert!(
            url.starts_with("api/v2/homepage/image?source=silo&"),
            "{url}"
        );
    }

    #[test]
    fn colons_of_ids_are_escaped_in_picture_addresses() {
        let film = json!({"content_id": "movie:heat-1995", "type": "movie", "title": "Heat", "year": 1995});
        let item = catalog_item(&film, &context()).expect("an item");
        assert_eq!(item["nowPlayingBottom"], 1995);
        assert_eq!(
            item["imageURL"],
            "api/v2/homepage/image?source=silo&type=Primary&img=movie%3Aheat-1995&height=300&width=200&key=movie%3Aheat-1995-list"
        );
    }

    #[test]
    fn books_and_unknown_types_are_left_out() {
        let list = json!([
            {"content_id": "b1", "type": "ebook", "title": "A Book"},
            {"content_id": "m1", "type": "movie", "title": "A Film", "genres": ["Drama"],
             "cast": [{"name": "An Actor", "character": "The Hero", "order": 0}]},
            {"content_id": "bad/id", "type": "movie", "title": "Broken"},
        ]);
        let items = catalog_items(&list, &context());
        assert_eq!(items.len(), 1);
        assert_eq!(items[0]["metadata"]["genres"], json!(["Drama"]));
        assert_eq!(items[0]["metadata"]["actors"][0]["role"], "The Hero");
        let sessions = session_items(
            &json!([{"media_item_id": "x", "media_type": "ebook"}]),
            &context(),
        );
        assert_eq!(sessions, Vec::<serde_json::Value>::new());
    }

    #[test]
    fn the_wide_picture_falls_back_to_the_series() {
        let details = json!({
            "poster_url": "/api/v2/item-posters/e1?sig=a",
            "series_backdrop_url": "/api/v2/artwork/s.jpg?sig=b",
            "backdrop_url": "https://cdn.example.com/elsewhere.jpg",
        });
        assert_eq!(
            picture_path(&details, "Primary"),
            Some("/api/v2/item-posters/e1?sig=a")
        );
        // A wide picture on another host is not fetched; the series' one is.
        assert_eq!(
            picture_path(&details, "Backdrop"),
            Some("/api/v2/artwork/s.jpg?sig=b")
        );
        let elsewhere = json!({"backdrop_url": "https://cdn.example.com/x.jpg"});
        assert_eq!(picture_path(&elsewhere, "Backdrop"), None);
        assert_eq!(picture_path(&details, "Logo"), None);
    }
}
