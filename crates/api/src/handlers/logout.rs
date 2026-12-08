//! `GET /logout`: ending the session of the browser.

use std::time::SystemTime;

use axum::Extension;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::response::{IntoResponse, Response};
use organizr_auth::SessionToken;

use crate::caller::{MOST_SESSION_COOKIES, session_cookie_name};
use crate::client::Client;
use crate::cookies;
use crate::device_cookie::{DEVICE_COOKIE, new_device_cookie};
use crate::envelope::{Envelope, NoData};
use crate::error::ApiError;
use crate::handlers::external_login::SILO_COOKIE;
use crate::same_origin::FromThisSite;
use crate::silo_session::{SILO_SESSION_COOKIE, SiloLoginSession};
use crate::state::AppState;

/// Cookies of other applications that a login through Organizr can set. A logout drops
/// them: the tokens of Plex, Ombi, Seerr, Petio and Jellyfin.
const SINGLE_SIGN_ON_COOKIES: [&str; 5] = ["mpt", "Auth", "oAuth", "connect.sid", "petio_jwt"];

/// The longest wait for Komga at a logout.
const KOMGA_LOGOUT_TIME: std::time::Duration = std::time::Duration::from_secs(10);

/// Asks Komga to end the session of `token`, as PHP's `clearKomgaToken` does. It runs in
/// the background: the session of Organizr is already gone, so the answer must not wait
/// for a Komga that is slow or out of reach, or the page stays on a tab that no longer
/// works (issue #10).
fn end_komga_session(state: &AppState, token: &str) {
    let settings = state.settings();
    let Some(http) = state.outbound().cloned() else {
        return;
    };
    if settings.komga_url.is_empty() {
        return;
    }
    let url = crate::handlers::homepage::service_url(&settings.komga_url);
    let token = token.to_owned();
    tokio::spawn(async move {
        organizr_integrations::sso::komga_logout(&http, &url, &token, KOMGA_LOGOUT_TIME).await;
    });
}

/// Asks Silo to end the login session that single sign-on opened (D-231), with the key
/// of the homepage item, which belongs to an administrator. Silo replaces the refresh
/// token at each use, so no token of the browser could end it. It runs in the background,
/// as for Komga. Without a key, the session stays until it expires.
fn end_silo_session(state: &AppState, ids: SiloLoginSession) {
    let settings = state.settings();
    if settings.silo_url.is_empty() || settings.silo_token.is_empty() {
        tracing::info!(
            "the session of Silo is not ended at logout: the homepage item of Silo has no key"
        );
        return;
    }
    let Some(http) = state.outbound_for(settings.silo_use_custom_certificate) else {
        return;
    };
    tokio::spawn(async move {
        let url = crate::handlers::homepage::service_url(&settings.silo_url);
        let server =
            crate::handlers::homepage::silo::server(&settings, &url, Some(KOMGA_LOGOUT_TIME));
        match server
            .end_login_session(&http, &ids.account, &ids.session)
            .await
        {
            Ok(true) => tracing::info!("the session of Silo was ended at logout"),
            Ok(false) => tracing::warn!("Silo did not end its session at logout"),
            Err(error) => tracing::warn!(%error, "the session of Silo could not be ended"),
        }
    });
}

/// `GET /logout`: deletes the session of the request and makes the browser drop the
/// session cookie and the cookies of other applications. The browser gets a new device
/// id.
///
/// The answer is the same whether or not the caller was logged in. Because the route
/// changes something with a GET request, it takes requests from the application itself
/// only; see [`FromThisSite`].
pub async fn logout(
    State(state): State<AppState>,
    Extension(client): Extension<Client>,
    _: FromThisSite,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let session_cookie = session_cookie_name(&state.settings());
    // Every session cookie of the name counts, up to a few: another host of the cookie
    // domain could have planted one that comes first (D-145).
    let tokens = cookies::cookie_values(&headers, &session_cookie)
        .take(MOST_SESSION_COOKIES)
        .filter_map(SessionToken::parse);
    let silo_sessions: Vec<&str> = cookies::cookie_values(&headers, SILO_SESSION_COOKIE)
        .take(MOST_SESSION_COOKIES)
        .collect();
    for token in tokens {
        let hash = token.hash();
        let existed = state.database().sessions().delete_by_token(&hash).await?;
        if existed {
            tracing::info!(client = %client.address, "a user logged out");
            // The session of Silo that the login of this session opened. A cookie that
            // was sealed for another session opens to nothing.
            let ids = silo_sessions
                .iter()
                .find_map(|value| SiloLoginSession::open(state.secrets(), hash.as_str(), value));
            if let Some(ids) = ids {
                end_silo_session(&state, ids);
            }
        }
    }

    // The order is the one of the PHP application: the session cookie first.
    let mut dropped: Vec<&str> = SINGLE_SIGN_ON_COOKIES.to_vec();
    let sent = || cookies::request_cookies(&headers).map(|(name, _)| name);
    // Tautulli names its cookies after its own install, Jellyfin after the user.
    dropped.extend(sent().filter(|name| name.contains("tautulli")));
    dropped.extend(sent().filter(|name| name.contains("user-")));
    dropped.push("jellyfin_credentials");
    // The single sign-on cookie of Silo, when the browser still has it: the script on the
    // pages of Silo deletes it once it copied the login (D-231).
    if cookies::cookie_value(&headers, SILO_COOKIE).is_some() {
        dropped.push(SILO_COOKIE);
    }
    if !silo_sessions.is_empty() {
        dropped.push(SILO_SESSION_COOKIE);
    }
    // A session of Komga ends at Komga too, and its cookie is dropped only when the
    // browser sent it, as in PHP.
    if let Some(token) = cookies::cookie_value(&headers, "komga_token") {
        end_komga_session(&state, token);
        dropped.push("komga_token");
        dropped.push(organizr_integrations::sso::KOMGA_SESSION_COOKIE);
    }
    dropped.push(DEVICE_COOKIE);

    let now = SystemTime::now();
    let scope = state.cookie_scope(&headers, client.https);
    let mut response = Envelope::success(NoData).into_response();
    cookies::append(&mut response, scope.delete_session(&session_cookie, now)?);
    for name in dropped {
        match scope.delete(name, now) {
            Ok(values) => cookies::append(&mut response, values),
            // A name that a header cannot carry. The browser keeps that cookie.
            Err(error) => tracing::debug!(%error, "a cookie could not be dropped at logout"),
        }
    }
    // After the deletion above, so the browser ends up with the new id.
    cookies::append(&mut response, new_device_cookie(&scope, now)?);
    Ok(response)
}
