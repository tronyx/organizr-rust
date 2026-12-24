//! The Radarr Recommendations item of the homepage: the films that Radarr recommends,
//! and the actions that add a film to Radarr or exclude it from the lists.
//!
//! The PHP application has no such item. The films come from one install of Radarr,
//! the one that the settings choose.

use axum::Extension;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use organizr_integrations::arr::{ArrError, Install, Kind, Recommendation};
use organizr_integrations::http::Outbound;
use organizr_settings::Settings;
use serde_json::{Value, json};

use super::arr::{recommendations_action_permissions, recommendations_permissions};
use super::{no_requests, service_url};
use crate::caller::Caller;
use crate::envelope::{Envelope, NoData};
use crate::handlers::fields::Refusal;
use crate::picture_cache::Source;
use crate::state::AppState;

/// The most films that the item shows, whatever the setting holds.
const MOST: u32 = 100;

fn failed(message: &str) -> Refusal {
    Refusal::Request(StatusCode::INTERNAL_SERVER_ERROR, message.to_owned())
}

/// The answer when Radarr gave no usable answer. The log gets the reason without the
/// address, which can hold a name and a password.
fn unreachable(error: ArrError) -> Refusal {
    let reason = match error {
        ArrError::Unreachable(error) | ArrError::Unreadable(error) => {
            error.without_url().to_string()
        }
        ArrError::Status(status) | ArrError::Refused(status, _) => {
            format!("Radarr answered with the status {status}")
        }
    };
    tracing::warn!(reason, "Radarr gave no usable answer");
    failed("Radarr cannot be reached")
}

/// The answer when Radarr did not take what was sent: the reason that Radarr gives.
fn refused(error: ArrError) -> Refusal {
    match error {
        ArrError::Refused(_, text) if !text.is_empty() => failed(&text),
        ArrError::Refused(..) => failed("Radarr refused the film"),
        other => unreachable(other),
    }
}

/// The address and the key of the install that the recommendations come from: the
/// first install without a choice, else the first one whose address is the one of the
/// setting. The addresses and the keys of the settings come with commas between them,
/// and each address goes with the key at the same place.
///
/// A choice that the settings of Radarr no longer have is refused. Another install
/// would add the film where the Admin does not want it.
pub(crate) fn chosen_install(settings: &Settings) -> Result<(String, String), Refusal> {
    let chosen = settings.homepage_radarr_recommendations_install.trim();
    let keys: Vec<&str> = settings.radarr_token.split(',').collect();
    settings
        .radarr_url
        .split(',')
        .enumerate()
        .find(|(_, url)| chosen.is_empty() || url.trim() == chosen)
        .and_then(|(index, url)| {
            let key = keys.get(index).filter(|key| !key.trim().is_empty())?;
            Some((service_url(url), (*key).to_owned()))
        })
        .ok_or_else(|| {
            Refusal::conflict(
                "The install chosen for the recommendations is no longer in the Radarr settings",
            )
        })
}

/// The id of a film in a path: a whole number above zero. Another text gets `422`
/// before anything is sent to Radarr.
fn film_id(text: &str) -> Result<u64, Refusal> {
    Some(text)
        .filter(|text| text.len() <= 12 && text.chars().all(|digit| digit.is_ascii_digit()))
        .and_then(|text| text.parse().ok())
        .filter(|id| *id > 0)
        .ok_or_else(|| Refusal::unprocessable("Id was not supplied"))
}

/// The name of the poster of a film in the cache of pictures.
fn poster_name(tmdb_id: u64) -> String {
    format!("poster-movie-{tmdb_id}")
}

pub(crate) fn install<'a>(settings: &Settings, url: &'a str, key: &'a str) -> Install<'a> {
    Install {
        kind: Kind::Radarr,
        url,
        key,
        timeout: None,
        never_check_certificate: settings.radarr_disable_cert_check,
    }
}

pub(crate) fn outbound(state: &AppState, settings: &Settings) -> Result<Outbound, Refusal> {
    state
        .outbound_for(settings.radarr_use_custom_certificate)
        .ok_or_else(no_requests)
}

/// `GET /homepage/radarr/recommendations`: the films that Radarr recommends, at most
/// as many as the settings say, and whether the caller may add or exclude one.
pub async fn list(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
) -> Result<Envelope<Value>, Refusal> {
    let settings = state.settings();
    recommendations_permissions().check(&settings, &caller)?;
    let (url, key) = chosen_install(&settings)?;
    let http = &outbound(&state, &settings)?;
    let mut films = install(&settings, &url, &key)
        .recommendations(http)
        .await
        .map_err(unreachable)?;
    let limit = settings
        .homepage_radarr_recommendations_limit
        .clamp(1, MOST);
    films.truncate(usize::try_from(limit).unwrap_or(usize::MAX));

    let cache = state.picture_cache();
    let movies: Vec<Value> = films
        .into_iter()
        .map(|film| {
            let Recommendation {
                tmdb_id,
                title,
                year,
                runtime,
                rating,
                genres,
                overview,
                poster,
            } = film;
            let poster = poster.map(|address| {
                let name = poster_name(tmdb_id);
                if let Some(cache) = cache {
                    let source = Source {
                        url: address,
                        key: None,
                        never_check_certificate: false,
                    };
                    cache.fetch_later(http, &name, source);
                }
                format!("data/cache/{name}.jpg")
            });
            json!({
                "tmdbId": tmdb_id,
                "title": title,
                "year": year,
                "runtime": runtime,
                "rating": rating,
                "genres": genres,
                "overview": overview,
                "poster": poster,
            })
        })
        .collect();
    Ok(Envelope::success(json!({
        "movies": movies,
        "canAct": recommendations_action_permissions().allow(&settings, &caller),
    })))
}

/// The title of a film as Radarr gives it.
fn title_of(movie: &Value) -> &str {
    movie
        .get("title")
        .and_then(Value::as_str)
        .unwrap_or_default()
}

/// The root folder of a new film: the one of the settings, which Radarr must still
/// have, else the first one of Radarr.
fn root_folder(settings: &Settings, folders: Vec<String>) -> Result<String, Refusal> {
    let wanted = settings.homepage_radarr_recommendations_root_folder.trim();
    folders
        .into_iter()
        .find(|folder| wanted.is_empty() || folder == wanted)
        .ok_or_else(|| Refusal::conflict("The root folder of the settings is no longer in Radarr"))
}

/// The quality profile of a new film: the one of the settings, which Radarr must still
/// have, else the first one of Radarr.
fn quality_profile(settings: &Settings, profiles: &[(u64, String)]) -> Result<u64, Refusal> {
    let wanted = settings
        .homepage_radarr_recommendations_quality_profile
        .trim();
    let wanted_id = wanted.parse::<u64>().ok();
    profiles
        .iter()
        .map(|(id, _)| *id)
        .find(|id| wanted.is_empty() || Some(*id) == wanted_id)
        .ok_or_else(|| {
            Refusal::conflict("The quality profile of the settings is no longer in Radarr")
        })
}

/// `POST /homepage/radarr/recommendations/{tmdbId}/add`: adds a recommended film to
/// Radarr, with the folder, the profile and the search of the settings.
pub async fn add(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
    Path(id): Path<String>,
) -> Result<Envelope<NoData>, Refusal> {
    let settings = state.settings();
    recommendations_action_permissions().check(&settings, &caller)?;
    let id = film_id(&id)?;
    let (url, key) = chosen_install(&settings)?;
    let http = &outbound(&state, &settings)?;
    let install = install(&settings, &url, &key);

    let mut movie = install.lookup_tmdb(http, id).await.map_err(unreachable)?;
    let folders = install.root_folders(http).await.map_err(unreachable)?;
    let folder = root_folder(&settings, folders)?;
    let profiles = install.quality_profiles(http).await.map_err(unreachable)?;
    let profile = quality_profile(&settings, &profiles)?;
    let title = title_of(&movie).to_owned();
    let Some(fields) = movie.as_object_mut() else {
        tracing::warn!("Radarr gave no film for an id");
        return Err(failed("Radarr cannot be reached"));
    };
    let has_availability = fields
        .get("minimumAvailability")
        .and_then(Value::as_str)
        .is_some_and(|availability| !availability.is_empty());
    if !has_availability {
        fields.insert("minimumAvailability".to_owned(), json!("released"));
    }
    fields.insert("qualityProfileId".to_owned(), json!(profile));
    fields.insert("rootFolderPath".to_owned(), json!(folder));
    fields.insert("monitored".to_owned(), json!(true));
    fields.insert(
        "addOptions".to_owned(),
        json!({ "searchForMovie": settings.homepage_radarr_recommendations_search }),
    );

    install.add_movie(http, movie).await.map_err(refused)?;
    Ok(Envelope::success(NoData).with_message(format!("{title} was added to Radarr")))
}

/// `POST /homepage/radarr/recommendations/{tmdbId}/exclude`: excludes a film from the
/// lists of Radarr, so Radarr recommends it no more.
pub async fn exclude(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
    Path(id): Path<String>,
) -> Result<Envelope<NoData>, Refusal> {
    let settings = state.settings();
    recommendations_action_permissions().check(&settings, &caller)?;
    let id = film_id(&id)?;
    let (url, key) = chosen_install(&settings)?;
    let http = &outbound(&state, &settings)?;
    let install = install(&settings, &url, &key);

    let movie = install.lookup_tmdb(http, id).await.map_err(unreachable)?;
    let title = title_of(&movie);
    let year = movie.get("year").and_then(Value::as_i64).unwrap_or(0);
    install
        .add_exclusion(http, id, title, year)
        .await
        .map_err(refused)?;
    Ok(Envelope::success(NoData).with_message(format!("{title} was excluded")))
}

#[cfg(test)]
mod tests {
    use super::film_id;

    #[test]
    fn film_id_is_a_whole_number_above_zero() {
        assert_eq!(film_id("603").ok(), Some(603));
        assert_eq!(film_id("123456789012").ok(), Some(123_456_789_012));
        for text in ["", "0", "000", "-1", "+1", "abc", "6.5", "1234567890123"] {
            assert!(film_id(text).is_err(), "{text}");
        }
    }
}
