//! `POST /users/import/{type}`: creates an account for each user of the Plex, Jellyfin,
//! Emby or Silo server of the settings who has none yet, for an Admin or a Co-Admin.
//!
//! Each new account gets a random password that nobody is told, so its user logs in
//! through the media server. Jellyfin and Emby name no e-mail address, so an account
//! from there gets a made-up one that ends in `@placeholder.eml`, as in PHP. Only a Silo
//! administrator's address is kept; every other Silo account gets a made-up one (D-232).

use std::time::SystemTime;

use axum::Extension;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use organizr_auth::registration::{NewAccount, RegistrationError, create_account};
use organizr_domain::GroupLevel;
use organizr_integrations::emby::{Kind, Server};
use organizr_integrations::silo;
use serde_json::Value;
use uuid::Uuid;

use crate::caller::{Caller, now_stamp};
use crate::envelope::{Envelope, NoData};
use crate::handlers::fields::Refusal;
use crate::handlers::homepage::service_url;
use crate::state::AppState;

/// A user of a media server: the name and the e-mail address.
type Found = (String, String);

/// A made-up e-mail address, as the PHP application makes one.
fn placeholder_email() -> String {
    let random = Uuid::new_v4().simple().to_string();
    format!("{}@placeholder.eml", random.get(..10).unwrap_or(&random))
}

/// A random password: 32 characters from 122 random bits.
fn random_password() -> String {
    Uuid::new_v4().simple().to_string()
}

/// The friends of the Plex account of the settings, without the managed accounts.
async fn plex_users(state: &AppState) -> Vec<Found> {
    let settings = state.settings();
    if settings.plex_token.is_empty() {
        return Vec::new();
    }
    let Some(plex) = state.plex() else {
        return Vec::new();
    };
    match plex.friends(&settings.plex_token).await {
        Ok(friends) => friends
            .into_iter()
            .filter(|friend| !friend.restricted)
            .map(|friend| (friend.username, friend.email))
            .collect(),
        Err(error) => {
            tracing::error!(%error, "the Plex users could not be listed for an import");
            Vec::new()
        }
    }
}

/// The users of the Jellyfin or the Emby server of the settings.
async fn media_server_users(state: &AppState, kind: Kind) -> Vec<Found> {
    let settings = state.settings();
    let (address, token, never_check) = match kind {
        Kind::Emby => (
            &settings.emby_url,
            &settings.emby_token,
            settings.emby_disable_cert_check,
        ),
        Kind::Jellyfin => (
            &settings.jellyfin_url,
            &settings.jellyfin_token,
            settings.jellyfin_disable_cert_check,
        ),
    };
    if address.is_empty() || token.is_empty() {
        return Vec::new();
    }
    let Some(http) = state.outbound() else {
        return Vec::new();
    };
    let url = service_url(address);
    let server = Server {
        kind,
        url: &url,
        token,
        timeout: None,
        never_check_certificate: never_check,
    };
    match server.users(http).await {
        Ok(Some(Value::Array(users))) => users
            .iter()
            .filter_map(|user| user.get("Name").and_then(Value::as_str))
            .map(|name| (name.to_owned(), placeholder_email()))
            .collect(),
        Ok(_) => Vec::new(),
        Err(error) => {
            tracing::error!(%error, server = kind.name(), "the users could not be listed for an import");
            Vec::new()
        }
    }
}

/// The enabled accounts of the Silo server of the settings, with their e-mail address,
/// or a made-up one when Silo has none (D-232), and whether the list is whole. The list
/// needs the key of an administrator, as the homepage item does. Unlike the other
/// servers, a list that can't be read is an error, not an import of nobody.
async fn silo_users(state: &AppState) -> Result<(Vec<Found>, bool), Refusal> {
    let failed = |text: &str| Refusal::Request(StatusCode::INTERNAL_SERVER_ERROR, text.to_owned());
    let settings = state.settings();
    if settings.silo_url.is_empty() || settings.silo_token.is_empty() {
        return Err(Refusal::unprocessable(
            "Silo URL and API key are not defined",
        ));
    }
    let http = state
        .outbound_for(settings.silo_use_custom_certificate)
        .ok_or_else(|| failed("Requests to other services cannot be sent"))?;
    let url = service_url(&settings.silo_url);
    let server = silo::Server {
        url: &url,
        token: &settings.silo_token,
        timeout: None,
        never_check_certificate: settings.silo_disable_cert_check,
    };
    let users = match server.users(&http).await {
        Ok(Some(users)) => users,
        Ok(None) => {
            return Err(failed(
                "Silo refused the list of its users: the API key must be an administrator's",
            ));
        }
        Err(error) => {
            tracing::error!(%error, "the Silo users could not be listed for an import");
            return Err(failed("The Silo users could not be listed"));
        }
    };
    let found = users
        .accounts
        .iter()
        .filter(|user| user.get("enabled") != Some(&Value::Bool(false)))
        .filter_map(|user| {
            let name = user.get("username").and_then(Value::as_str)?;
            // Silo doesn't check the e-mail address of a user who signed up, so only an
            // administrator's is kept (D-232). A login by e-mail address, such as Plex's,
            // must not find an account by an address that someone else chose.
            let is_admin = user.get("role").and_then(Value::as_str) == Some("admin");
            let email = user
                .get("email")
                .and_then(Value::as_str)
                .filter(|_| is_admin)
                .map(silo::real_email)
                .filter(|email| !email.is_empty())
                .unwrap_or_else(placeholder_email);
            Some((name.to_owned(), email))
        })
        .collect();
    Ok((found, users.complete))
}

/// `POST /users/import/{type}`: `type` is `plex`, `jellyfin`, `emby` or `silo`. The answer says
/// how many accounts were created. Another type gets an empty success, as in PHP.
pub async fn import(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
    Path(kind): Path<String>,
) -> Result<Envelope<NoData>, Refusal> {
    caller.require(GroupLevel::CO_ADMIN)?;
    // Whether the server listed every user. Only Silo can stop early.
    let mut complete = true;
    let found = match kind.as_str() {
        "plex" => plex_users(&state).await,
        "jellyfin" => media_server_users(&state, Kind::Jellyfin).await,
        "emby" => media_server_users(&state, Kind::Emby).await,
        "silo" => {
            let (found, whole) = silo_users(&state).await?;
            complete = whole;
            found
        }
        _ => return Ok(Envelope::success(NoData)),
    };
    let mut imported = 0_usize;
    for (username, email) in found {
        if username.is_empty() || email.is_empty() {
            continue;
        }
        let account = NewAccount {
            username,
            password: random_password(),
            email,
        };
        match create_account(state.database(), account, now_stamp(SystemTime::now())).await {
            Ok(user) => {
                tracing::info!(user = %user.username, id = %user.id, source = %kind, "a user was imported");
                imported += 1;
            }
            // The user has an account already.
            Err(RegistrationError::Taken { .. }) => {}
            Err(error) => {
                tracing::warn!(%error, "An error occurred during user import");
            }
        }
    }
    let message = if complete {
        format!("Imported {imported} users")
    } else {
        format!("Imported {imported} users; Silo has more users than one import reads")
    };
    Ok(Envelope::success(NoData).with_message(message))
}
