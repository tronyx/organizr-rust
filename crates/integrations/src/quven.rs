//! Quven: what plays now on a Quven media server, and the size of its libraries. PHP
//! Organizr has no such item (D-228).
//!
//! Quven documents a read-only "Integration API" below `/api/integration/v1`. A key made in
//! Quven (**Settings › Integration keys**, it starts with `qvn_`) goes in the header
//! `X-Quven-Key`. Every route is a `GET`; a key may make 120 requests a minute, and more get
//! `429`. A Quven older than this API answers `404` on every route.
//!
//! The answer to the browser holds only what the item shows: no ids, no poster addresses.
//! The key and the address of the server never appear in an error.

use std::fmt;
use std::time::Duration;

use serde::Serialize;
use serde_json::Value;

use crate::http::{Outbound, without_address};

/// How long Quven has to answer when the settings name no time.
const TIME_LIMIT: Duration = Duration::from_secs(15);

/// The path of the Integration API on the server.
pub const API_PATH: &str = "/api/integration/v1";

/// A Quven server with the key to read it.
pub struct Install<'a> {
    /// The address, complete. It may end with the path of the API.
    pub url: &'a str,
    /// The integration key, `qvn_…`.
    pub key: &'a str,
    /// How long Quven has to answer.
    pub timeout: Option<Duration>,
    /// Whether the certificate of the server is left unchecked.
    pub never_check_certificate: bool,
}

/// Why Quven gave no answer. The texts name no address and no key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    /// The server cannot be reached. Holds the error without the address.
    Unreachable(String),
    /// The server answered `404`: a Quven older than the Integration API, or no Quven.
    NoIntegrationApi,
    /// The server answered with another status that is no success.
    Status(u16),
    /// The answer is not what Quven sends.
    NotQuven,
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreachable(error) => write!(f, "Could not reach Quven: {error}"),
            Self::NoIntegrationApi => {
                f.write_str("This Quven server has no Integration API (update Quven)")
            }
            Self::Status(401) => f.write_str(
                "Quven answered HTTP 401: the integration key is wrong, missing or revoked",
            ),
            Self::Status(403) => {
                f.write_str("Quven answered HTTP 403: the integration key may not read this")
            }
            Self::Status(429) => f.write_str(
                "Quven answered HTTP 429: too many requests with this key (Quven allows 120 a minute)",
            ),
            Self::Status(code) => write!(f, "Quven answered HTTP {code}"),
            Self::NotQuven => f.write_str("The address does not answer as Quven"),
        }
    }
}

/// A change to a dashboard resource. A 304 reuses the previous validated answer.
#[derive(Debug)]
pub enum Update {
    Unchanged,
    Changed(Value, Option<String>),
}

/// The three reads used by the homepage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Resource {
    Server,
    Statistics,
    Sessions,
}

impl Install<'_> {
    /// The address of a route of the API.
    fn address(&self, route: &str) -> String {
        let base = self.url.trim().trim_end_matches('/');
        let base = base.strip_suffix(API_PATH).unwrap_or(base);
        format!("{base}{API_PATH}{route}")
    }

    /// The JSON answer of a route.
    async fn get(
        &self,
        http: &Outbound,
        route: &str,
        tag: Option<&str>,
    ) -> Result<Update, Failure> {
        let url = self.address(route);
        let mut request = http
            .keyed_client(&url, self.never_check_certificate)
            .get(&url)
            .timeout(self.timeout.unwrap_or(TIME_LIMIT));
        let key = self.key.trim();
        if !key.is_empty() {
            request = request.header("X-Quven-Key", key);
        }
        if let Some(tag) = tag {
            request = request.header("If-None-Match", tag);
        }
        let response = request
            .send()
            .await
            .map_err(|error| Failure::Unreachable(without_address(error)))?;
        match response.status().as_u16() {
            304 if tag.is_some() => Ok(Update::Unchanged),
            200..300 => {
                let validator = response
                    .headers()
                    .get("etag")
                    .and_then(|h| h.to_str().ok())
                    .map(str::to_owned);
                Ok(Update::Changed(
                    response.json().await.map_err(|_| Failure::NotQuven)?,
                    validator,
                ))
            }
            404 => Err(Failure::NoIntegrationApi),
            status => Err(Failure::Status(status)),
        }
    }

    /// Revalidate stable resources. Session snapshots carry a fresh timestamp on every read.
    pub async fn update(
        &self,
        http: &Outbound,
        resource: Resource,
        tag: Option<&str>,
    ) -> Result<Update, Failure> {
        let (route, tag) = match resource {
            Resource::Server => ("/server", tag),
            Resource::Statistics => ("/statistics", tag),
            Resource::Sessions => ("/sessions", None),
        };
        let Update::Changed(body, validator) = self.get(http, route, tag).await? else {
            return Ok(Update::Unchanged);
        };
        let value = match resource {
            Resource::Server => serde_json::to_value(server_of(&body)?),
            Resource::Statistics => serde_json::to_value(statistics_of(&body)?),
            Resource::Sessions => serde_json::to_value(sessions_of(&body)?),
        }
        .map_err(|_| Failure::NotQuven)?;
        Ok(Update::Changed(value, validator))
    }

    async fn read(&self, http: &Outbound, route: &str) -> Result<Value, Failure> {
        match self.get(http, route, None).await? {
            Update::Changed(body, _) => Ok(body),
            Update::Unchanged => Err(Failure::NotQuven),
        }
    }

    /// The name and the version of the server.
    pub async fn server(&self, http: &Outbound) -> Result<Server, Failure> {
        server_of(&self.read(http, "/server").await?)
    }

    /// The numbers of the libraries.
    pub async fn statistics(&self, http: &Outbound) -> Result<Statistics, Failure> {
        statistics_of(&self.read(http, "/statistics").await?)
    }

    /// What plays now.
    pub async fn sessions(&self, http: &Outbound) -> Result<Sessions, Failure> {
        sessions_of(&self.read(http, "/sessions").await?)
    }
}

/// The server, as the item names it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Server {
    pub name: String,
    pub version: String,
}

/// The numbers of the libraries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Statistics {
    pub movies: u64,
    pub shows: u64,
    pub episodes: u64,
    pub files: u64,
    pub storage_bytes: u64,
}

/// A stream, with the fields that the item shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub title: String,
    /// `movie` or `episode`, in lower case, or what else Quven sent.
    pub kind: String,
    pub series_title: Option<String>,
    pub season_number: Option<u64>,
    pub episode_number: Option<u64>,
    pub position_seconds: u64,
    pub duration_seconds: Option<u64>,
    /// How far the stream is, from 0 to 100, when its length is known.
    pub progress: Option<u8>,
    /// `DirectPlay`, `DirectStream` or `Transcode`. Quven 1.5.19 and later send it.
    pub playback_method: Option<String>,
    pub is_transcoding: bool,
    /// Quven 1.5.19 and later send it.
    pub bitrate_kbps: Option<u64>,
    /// The name of the viewer, when the key may see it.
    pub viewer: Option<String>,
    /// The client, the device and the platform, when the key may see them.
    pub client: Option<String>,
    pub device: Option<String>,
    pub platform: Option<String>,
}

/// What plays now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sessions {
    pub items: Vec<Session>,
    /// The bit rates of the streams added up, when Quven sent it.
    pub total_bitrate_kbps: Option<u64>,
    /// The time that Quven asks to wait before the next look, when it sent one.
    pub refresh_after_seconds: Option<u64>,
}

/// A text field of a JSON object, trimmed, or nothing when it is missing or empty.
fn text(object: &Value, name: &str) -> Option<String> {
    object
        .get(name)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(ToOwned::to_owned)
}

/// A whole number of a JSON object that is not negative, also when it came as text.
fn whole(object: &Value, name: &str) -> Option<u64> {
    match object.get(name)? {
        Value::Number(number) => number.as_u64().or_else(|| {
            number
                .as_f64()
                .filter(|value| value.is_finite() && *value >= 0.0)
                .map(|value| {
                    #[expect(
                        clippy::cast_possible_truncation,
                        clippy::cast_sign_loss,
                        reason = "a finite number that is not negative, rounded down"
                    )]
                    let whole = value.floor() as u64;
                    whole
                })
        }),
        Value::String(text) => text.trim().parse().ok(),
        _ => None,
    }
}

/// The server of an answer of `/server`.
pub fn server_of(answer: &Value) -> Result<Server, Failure> {
    if !answer.get("apiVersion").is_some_and(Value::is_number) {
        return Err(Failure::NotQuven);
    }
    Ok(Server {
        name: text(answer, "name").unwrap_or_else(|| "Quven".to_owned()),
        version: text(answer, "version").unwrap_or_default(),
    })
}

/// The numbers of an answer of `/statistics`.
pub fn statistics_of(answer: &Value) -> Result<Statistics, Failure> {
    if !answer.is_object() || answer.get("movieCount").is_none() {
        return Err(Failure::NotQuven);
    }
    let count = |name| whole(answer, name).unwrap_or(0);
    Ok(Statistics {
        movies: count("movieCount"),
        shows: count("showCount"),
        episodes: count("episodeCount"),
        files: count("fileCount"),
        storage_bytes: count("totalStorageBytes"),
    })
}

/// A stream of an answer of `/sessions`.
fn session_of(item: &Value) -> Session {
    let position = whole(item, "positionSeconds").unwrap_or(0);
    let duration = whole(item, "durationSeconds").filter(|seconds| *seconds > 0);
    let progress = duration.map(|duration| {
        let percent = position.saturating_mul(100) / duration;
        u8::try_from(percent.min(100)).unwrap_or(100)
    });
    let viewer = item.get("viewer").unwrap_or(&Value::Null);
    let device = item.get("device").unwrap_or(&Value::Null);
    Session {
        title: text(item, "title").unwrap_or_default(),
        kind: text(item, "kind").unwrap_or_default().to_lowercase(),
        series_title: text(item, "seriesTitle"),
        season_number: whole(item, "seasonNumber"),
        episode_number: whole(item, "episodeNumber"),
        position_seconds: position,
        duration_seconds: duration,
        progress,
        playback_method: text(item, "playbackMethod"),
        is_transcoding: item
            .get("isTranscoding")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        bitrate_kbps: whole(item, "bitrateKbps"),
        viewer: text(viewer, "name"),
        client: text(device, "client"),
        device: text(device, "name"),
        platform: text(device, "platform"),
    }
}

/// What plays now, from an answer of `/sessions`.
pub fn sessions_of(answer: &Value) -> Result<Sessions, Failure> {
    let items = answer
        .get("items")
        .and_then(Value::as_array)
        .ok_or(Failure::NotQuven)?;
    Ok(Sessions {
        items: items
            .iter()
            .filter(|item| item.is_object())
            .map(session_of)
            .collect(),
        total_bitrate_kbps: whole(answer, "totalBitrateKbps"),
        refresh_after_seconds: whole(answer, "refreshAfterSeconds"),
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{Failure, Install, server_of, sessions_of, statistics_of};

    #[test]
    fn address_holds_the_path_of_the_api_once() {
        for url in [
            "http://quven:5181",
            "http://quven:5181/",
            " http://quven:5181/api/integration/v1/ ",
        ] {
            let install = Install {
                url,
                key: "",
                timeout: None,
                never_check_certificate: false,
            };
            assert_eq!(
                install.address("/server"),
                "http://quven:5181/api/integration/v1/server"
            );
        }
    }

    #[test]
    fn sessions_give_the_shown_fields_only() {
        let answer = json!({
            "observedUtc": "2026-12-04T10:00:00Z",
            "refreshAfterSeconds": 15,
            "totalBitrateKbps": 12_000,
            "items": [
                {
                    "mediaId": "6f1c0c55-0000-0000-0000-000000000001", "title": "Pilot",
                    "kind": "Episode", "seriesTitle": "Severance", "seasonNumber": 1,
                    "episodeNumber": 1, "positionSeconds": 1_200, "durationSeconds": 3_300,
                    "playbackMethod": "Transcode", "isTranscoding": true, "bitrateKbps": 8_000,
                    "posterUrl": "https://image.tmdb.org/t/p/w500/x.jpg",
                    "viewer": {"id": "6f1c0c55-0000-0000-0000-000000000002", "name": "Robin"},
                    "device": {"client": "web", "name": "Living room", "platform": "Linux",
                               "isLocalNetwork": true},
                },
                // An older Quven sends no playback method and no bit rate.
                {"title": "Arrival", "kind": "Movie", "positionSeconds": 50, "isTranscoding": false},
            ],
        });
        let sessions = sessions_of(&answer).expect("an answer of Quven");
        assert_eq!(
            serde_json::to_value(&sessions).expect("JSON"),
            json!({
                "items": [
                    {"title": "Pilot", "kind": "episode", "seriesTitle": "Severance",
                     "seasonNumber": 1, "episodeNumber": 1, "positionSeconds": 1_200,
                     "durationSeconds": 3_300, "progress": 36, "playbackMethod": "Transcode",
                     "isTranscoding": true, "bitrateKbps": 8_000, "viewer": "Robin",
                     "client": "web", "device": "Living room", "platform": "Linux"},
                    {"title": "Arrival", "kind": "movie", "seriesTitle": null,
                     "seasonNumber": null, "episodeNumber": null, "positionSeconds": 50,
                     "durationSeconds": null, "progress": null, "playbackMethod": null,
                     "isTranscoding": false, "bitrateKbps": null, "viewer": null,
                     "client": null, "device": null, "platform": null},
                ],
                "totalBitrateKbps": 12_000,
                "refreshAfterSeconds": 15,
            })
        );
        assert_eq!(sessions_of(&json!({"items": {}})), Err(Failure::NotQuven));
    }

    #[test]
    fn progress_stays_within_100() {
        let answer = json!({"items": [{"positionSeconds": 900, "durationSeconds": 600}]});
        let sessions = sessions_of(&answer).expect("an answer");
        assert_eq!(sessions.items[0].progress, Some(100));
    }

    #[test]
    fn server_and_statistics_are_read() {
        let server = server_of(&json!({
            "apiVersion": 1, "name": "Den", "version": "1.5.21",
            "serverId": "x", "startedUtc": "2026-12-01T00:00:00Z",
        }))
        .expect("a server");
        assert_eq!(
            (server.name.as_str(), server.version.as_str()),
            ("Den", "1.5.21")
        );
        assert_eq!(server_of(&json!({"name": "x"})), Err(Failure::NotQuven));

        let statistics = statistics_of(&json!({
            "movieCount": 812, "showCount": 64, "episodeCount": 3_120,
            "fileCount": 4_100, "totalStorageBytes": 21_990_232_555_520_u64,
        }))
        .expect("statistics");
        assert_eq!(statistics.movies, 812);
        assert_eq!(statistics.storage_bytes, 21_990_232_555_520);
        assert_eq!(statistics_of(&json!([])), Err(Failure::NotQuven));
    }

    #[test]
    fn failures_name_no_address() {
        assert_eq!(
            Failure::NoIntegrationApi.to_string(),
            "This Quven server has no Integration API (update Quven)"
        );
        assert!(Failure::Status(401).to_string().contains("integration key"));
        assert!(
            Failure::Status(403)
                .to_string()
                .starts_with("Quven answered HTTP 403")
        );
        assert!(Failure::Status(429).to_string().contains("120 a minute"));
        assert_eq!(Failure::Status(500).to_string(), "Quven answered HTTP 500");
    }
}
