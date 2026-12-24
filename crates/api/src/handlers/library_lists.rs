//! The lists of the libraries that the settings forms offer (issue #7, D-221): the
//! libraries of the Plex server, from plex.tv as PHP reads them, and those of Tautulli.
//! PHP builds these lists into its settings form; here a route gives each one. A list
//! that cannot be read is empty, and the message of the answer says why. A service that
//! is not set up gives an empty list without a message.

use std::time::Duration;

use axum::Extension;
use axum::extract::State;
use organizr_domain::GroupLevel;
use organizr_integrations::arr::ArrError;
use organizr_integrations::http::Outbound;
use organizr_integrations::plex::{PlexError, ServerLibrary};
use organizr_integrations::tautulli::Install;
use organizr_settings::Settings;
use serde_json::Value;

use crate::caller::Caller;
use crate::envelope::Envelope;
use crate::handlers::choice::Choice;
use crate::handlers::fields::Refusal;
use crate::handlers::homepage::radarr_recommendations::{chosen_install, install, outbound};
use crate::handlers::homepage::service_url;
use crate::state::AppState;

/// Who may read the lists: those who change the settings of the items and plugins.
const MANAGER: GroupLevel = GroupLevel::CO_ADMIN;

/// How long a service has to answer for a list.
const LIST_TIME: Duration = Duration::from_secs(10);

/// A list, or why it cannot be read.
pub(crate) type Listed = Result<Vec<Choice>, String>;

/// The answer of a list route: the choices, or none and the reason as the message.
pub(crate) fn answer(listed: Listed) -> Envelope<Vec<Choice>> {
    match listed {
        Ok(choices) => Envelope::success(choices),
        Err(reason) => Envelope::success(Vec::new()).with_message(reason),
    }
}

/// Why plex.tv gave no libraries, in words for the Admin.
fn plex_reason(error: &PlexError) -> String {
    match error {
        PlexError::Status(401) => "plex.tv refused the Plex token".to_owned(),
        PlexError::Status(404) => {
            "plex.tv does not know the Plex Machine ID of the settings".to_owned()
        }
        other => other.to_string(),
    }
}

/// The libraries of the Plex server of the settings (`plexID`), read at plex.tv with the
/// token of the owner (`plexToken`), as PHP's `plexLibraryList()` reads them. Empty when
/// Plex is not set up.
pub(crate) async fn plex_server_libraries(
    state: &AppState,
    settings: &Settings,
) -> Result<Vec<ServerLibrary>, String> {
    if settings.plex_token.is_empty() || settings.plex_id.is_empty() {
        return Ok(Vec::new());
    }
    let Some(plex) = state.plex() else {
        return Ok(Vec::new());
    };
    plex.server_libraries(&settings.plex_token, &settings.plex_id)
        .await
        .map_err(|error| {
            tracing::warn!(%error, "the libraries of the Plex server cannot be read");
            plex_reason(&error)
        })
}

/// The libraries of the Plex server as choices: by their id at plex.tv, which a share
/// names, or by their key on the server, which its items name.
pub(crate) async fn plex_choices(state: &AppState, settings: &Settings, by_key: bool) -> Listed {
    Ok(plex_server_libraries(state, settings)
        .await?
        .into_iter()
        .map(|library| Choice {
            label: library.title,
            value: if by_key { library.key } else { library.id },
        })
        .collect())
}

/// `GET /homepage/plex/libraries`: the libraries of the Plex server by their key, for the
/// settings `homepagePlex{Streams,Recent,Search}Exclude`. For Admins and Co-Admins.
pub async fn plex_homepage(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
) -> Result<Envelope<Vec<Choice>>, Refusal> {
    caller.require(MANAGER)?;
    let settings = state.settings();
    Ok(answer(plex_choices(&state, &settings, true).await))
}

/// `GET /plugins/invites/plex/libraries`: the libraries of the Plex server by their id at
/// plex.tv, for the setting `INVITES-plexLibraries`. For Admins and Co-Admins.
pub async fn plex_invites(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
) -> Result<Envelope<Vec<Choice>>, Refusal> {
    caller.require(MANAGER)?;
    let settings = state.settings();
    Ok(answer(plex_choices(&state, &settings, false).await))
}

/// A field of Tautulli as text: it sends ids as numbers or as text.
fn text_of(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

/// The libraries of the Tautulli of the settings, by their section id, as PHP's
/// `tautulliLibraryList()` reads them. Empty when Tautulli is not set up.
async fn tautulli_choices(state: &AppState, settings: &Settings) -> Listed {
    // The setting can hold more than one address, for single sign-on. The first counts.
    let address = settings.tautulli_url.split(',').next().unwrap_or_default();
    let url = service_url(address);
    if url.is_empty() || settings.tautulli_apikey.is_empty() {
        return Ok(Vec::new());
    }
    let Some(http) = state.outbound_for(settings.tautulli_use_custom_certificate) else {
        return Ok(Vec::new());
    };
    let install = Install {
        url: &url,
        key: &settings.tautulli_apikey,
        timeout: Some(LIST_TIME),
        never_check_certificate: settings.tautulli_disable_cert_check,
    };
    let response = install
        .command(&http, "get_libraries", &[])
        .await
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "Tautulli refused the request. Check the API key".to_owned())?;
    let Some(libraries) = response.get("data").and_then(Value::as_array) else {
        return Err(response.get("message").and_then(Value::as_str).map_or_else(
            || "Tautulli sent no list of libraries".to_owned(),
            str::to_owned,
        ));
    };
    Ok(libraries
        .iter()
        .filter_map(|library| {
            Some(Choice {
                label: library.get("section_name").and_then(text_of)?,
                value: library.get("section_id").and_then(text_of)?,
            })
        })
        .collect())
}

/// `GET /homepage/tautulli/libraries`: the libraries of Tautulli by their section id, for
/// the settings `homepageTautulli{LibraryStats,ViewingStats}Exclude`. For Admins and
/// Co-Admins.
pub async fn tautulli(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
) -> Result<Envelope<Vec<Choice>>, Refusal> {
    caller.require(MANAGER)?;
    let settings = state.settings();
    Ok(answer(tautulli_choices(&state, &settings).await))
}

/// Why a list of Radarr cannot be read, in words for the Admin and without the address.
fn radarr_reason(refusal: Refusal) -> String {
    match refusal {
        Refusal::Request(_, message) => message,
        _ => "Radarr cannot be reached".to_owned(),
    }
}

/// The address, the key and the client for a list of Radarr, from the install that the
/// recommendations come from. `None` when Radarr is not set up, and the reason when the
/// install is refused.
fn radarr_ready(
    state: &AppState,
    settings: &Settings,
) -> Result<Option<(String, String, Outbound)>, String> {
    if settings.radarr_url.trim().is_empty() {
        return Ok(None);
    }
    let (url, key) = chosen_install(settings).map_err(radarr_reason)?;
    let http = outbound(state, settings).map_err(radarr_reason)?;
    Ok(Some((url, key, http)))
}

/// The reason for the Admin when Radarr gave no list. The log gets the reason without the
/// address, which can hold a name and a password.
fn radarr_failed(error: ArrError) -> String {
    let reason = match error {
        ArrError::Unreachable(error) | ArrError::Unreadable(error) => {
            error.without_url().to_string()
        }
        ArrError::Status(status) | ArrError::Refused(status, _) => {
            format!("Radarr answered with the status {status}")
        }
    };
    tracing::warn!(reason, "the list of Radarr cannot be read");
    "Radarr cannot be reached".to_owned()
}

/// `GET /homepage/radarr/root-folders`: the root folders of Radarr by their path, for the
/// setting `homepageRadarrRecommendationsRootFolder`. For Admins and Co-Admins.
pub async fn radarr_root_folders(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
) -> Result<Envelope<Vec<Choice>>, Refusal> {
    caller.require(MANAGER)?;
    let settings = state.settings();
    let listed: Listed = match radarr_ready(&state, &settings) {
        Ok(None) => Ok(Vec::new()),
        Ok(Some((url, key, http))) => {
            let mut radarr = install(&settings, &url, &key);
            radarr.timeout = Some(LIST_TIME);
            radarr
                .root_folders(&http)
                .await
                .map(|paths| {
                    paths
                        .into_iter()
                        .map(|path| Choice {
                            label: path.clone(),
                            value: path,
                        })
                        .collect()
                })
                .map_err(radarr_failed)
        }
        Err(reason) => Err(reason),
    };
    Ok(answer(listed))
}

/// `GET /homepage/radarr/quality-profiles`: the quality profiles of Radarr by their id, for
/// the setting `homepageRadarrRecommendationsQualityProfile`. For Admins and Co-Admins.
pub async fn radarr_quality_profiles(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
) -> Result<Envelope<Vec<Choice>>, Refusal> {
    caller.require(MANAGER)?;
    let settings = state.settings();
    let listed: Listed = match radarr_ready(&state, &settings) {
        Ok(None) => Ok(Vec::new()),
        Ok(Some((url, key, http))) => {
            let mut radarr = install(&settings, &url, &key);
            radarr.timeout = Some(LIST_TIME);
            radarr
                .quality_profiles(&http)
                .await
                .map(|profiles| {
                    profiles
                        .into_iter()
                        .map(|(id, name)| Choice {
                            label: name,
                            value: id.to_string(),
                        })
                        .collect()
                })
                .map_err(radarr_failed)
        }
        Err(reason) => Err(reason),
    };
    Ok(answer(listed))
}
