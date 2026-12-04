//! The Quven item: what plays now on a Quven media server, and the numbers of its libraries.
//! PHP Organizr has no such item (D-228).
//!
//! Quven lets a key make 120 requests a minute. Every browser that shows the item asks
//! this route, so the answers of Quven are kept for a while and shared: the server for five
//! minutes, the statistics for a minute, and what plays now for the time that Quven names
//! in `refreshAfterSeconds` (from 5 to 60 seconds). Only answers are kept, no failures.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{LazyLock, Mutex, PoisonError};
use std::time::{Duration, Instant};

use axum::Extension;
use axum::extract::State;
use axum::http::StatusCode;
use organizr_integrations::http::time_limit;
use organizr_integrations::quven::{Failure, Install, Sessions};
use serde::Serialize;
use serde_json::{Value, json};

use super::{Permissions, no_requests, service_url};
use crate::caller::Caller;
use crate::envelope::Envelope;
use crate::handlers::fields::Refusal;
use crate::state::AppState;

/// What must hold before a caller gets the item.
pub fn permissions() -> Permissions {
    Permissions {
        enabled: vec!["homepageQuvenEnabled".to_owned()],
        auth: vec!["homepageQuvenAuth".to_owned()],
        not_empty: vec!["quvenURL".to_owned(), "quvenToken".to_owned()],
    }
}

/// The text when the address names no Quven, such as a path without an allowed host.
pub const NOT_CONFIGURED: &str = "Quven is not configured";

/// How long the name and the version of the server are kept.
const SERVER_KEPT_FOR: Duration = Duration::from_mins(5);

/// How long the numbers of the libraries are kept.
const STATISTICS_KEPT_FOR: Duration = Duration::from_mins(1);

/// The shortest and the longest time that what plays now is kept.
const SESSIONS_KEPT: (u64, u64) = (5, 60);

/// An answer of Quven: the address, a digest of the key, and the route.
type KeptKey = (String, u64, &'static str);

/// An answer of Quven with when it was read and for how long it is kept.
type Kept = (Instant, Duration, Value);

/// The answers of Quven that were read a moment ago.
static KEPT: LazyLock<Mutex<HashMap<KeptKey, Kept>>> = LazyLock::new(Mutex::default);

/// The key of a kept answer. The integration key is kept only as a digest.
fn kept_key(url: &str, key: &str, route: &'static str) -> KeptKey {
    let mut digest = DefaultHasher::new();
    key.trim().hash(&mut digest);
    (url.to_owned(), digest.finish(), route)
}

/// The answer of a route that was read less than its time ago, or else a new one, which is
/// kept for the time that `kept_for` gives for it.
async fn kept_or<T: Serialize>(
    key: KeptKey,
    kept_for: impl Fn(&T) -> Duration,
    fetch: impl Future<Output = Result<T, Failure>>,
) -> Result<Value, Failure> {
    let is_fresh = |(since, kept_for, _): &Kept| since.elapsed() < *kept_for;
    if let Some((_, _, value)) = KEPT
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(&key)
        .filter(|kept| is_fresh(kept))
    {
        return Ok(value.clone());
    }
    let answer = fetch.await?;
    let duration = kept_for(&answer);
    let value = serde_json::to_value(&answer).map_err(|_| Failure::NotQuven)?;
    let mut kept = KEPT.lock().unwrap_or_else(PoisonError::into_inner);
    kept.retain(|_, entry| is_fresh(entry));
    kept.insert(key, (Instant::now(), duration, value.clone()));
    Ok(value)
}

/// A part of the answer: its value, or `{error}` with the text of the failure.
fn part(result: Result<Value, Failure>) -> Value {
    result.unwrap_or_else(|failure| {
        tracing::warn!(%failure, "Quven gave no answer for a part");
        json!({ "error": failure.to_string() })
    })
}

/// The address that the browser opens: the address of the settings without the path of
/// the API, when it is a web address or a path on this site.
fn link_of(address: &str) -> String {
    let address = address.trim().trim_end_matches('/');
    let address = address
        .strip_suffix(organizr_integrations::quven::API_PATH)
        .unwrap_or(address);
    let is_web = address.starts_with("http://") || address.starts_with("https://");
    let is_path = address.starts_with('/') && !address.starts_with("//");
    if is_web || is_path {
        address.to_owned()
    } else {
        String::new()
    }
}

/// `GET /homepage/quven/data`: the name and the version of the server, what plays now and
/// the numbers of the libraries, each part only when its switch is on, with the address to
/// open Quven and the number on the item (the streams). A failure of the server fails the
/// route; a failure of a part shows as `{error}` in that part.
pub async fn data(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
) -> Result<Envelope<Value>, Refusal> {
    let settings = state.settings();
    permissions().check(&settings, &caller)?;
    let url = service_url(&settings.quven_url);
    if url.is_empty() {
        return Err(Refusal::unprocessable(NOT_CONFIGURED));
    }
    let http = &state
        .outbound_for(settings.quven_use_custom_certificate)
        .ok_or_else(no_requests)?;
    let key = settings.quven_token.as_str();
    let install = Install {
        url: &url,
        key,
        timeout: time_limit(&settings.homepage_quven_refresh.to_string()),
        never_check_certificate: settings.quven_disable_cert_check,
    };

    let server = kept_or(
        kept_key(&url, key, "server"),
        |_| SERVER_KEPT_FOR,
        install.server(http),
    )
    .await
    .map_err(|failure| {
        tracing::warn!(%failure, "Quven gave no server");
        Refusal::Request(StatusCode::INTERNAL_SERVER_ERROR, failure.to_string())
    })?;
    let streams = if settings.homepage_quven_streams {
        part(
            kept_or(
                kept_key(&url, key, "sessions"),
                |sessions: &Sessions| {
                    let (shortest, longest) = SESSIONS_KEPT;
                    Duration::from_secs(
                        sessions
                            .refresh_after_seconds
                            .unwrap_or(shortest)
                            .clamp(shortest, longest),
                    )
                },
                install.sessions(http),
            )
            .await,
        )
    } else {
        Value::Null
    };
    let statistics = if settings.homepage_quven_statistics {
        part(
            kept_or(
                kept_key(&url, key, "statistics"),
                |_| STATISTICS_KEPT_FOR,
                install.statistics(http),
            )
            .await,
        )
    } else {
        Value::Null
    };
    let badge = streams
        .get("items")
        .and_then(Value::as_array)
        .map_or(0, Vec::len);
    let link = link_of(&settings.quven_url);
    Ok(Envelope::success(json!({
        "server": server,
        "link": link,
        "streams": streams,
        "statistics": statistics,
        "badge": badge,
    })))
}

#[cfg(test)]
mod tests {
    use super::link_of;

    #[test]
    fn link_is_the_address_of_the_server() {
        assert_eq!(link_of(" http://quven:5181/ "), "http://quven:5181");
        assert_eq!(
            link_of("https://tv.example/api/integration/v1"),
            "https://tv.example"
        );
        assert_eq!(link_of("/quven"), "/quven");
        assert_eq!(link_of("//elsewhere.example"), "");
        assert_eq!(link_of("javascript:alert(1)"), "");
    }
}
