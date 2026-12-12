//! The Quven item: what plays now on a Quven media server, and the numbers of its libraries.
//! PHP Organizr has no such item (D-228).
//!
//! Quven lets a key make 120 requests a minute. Every browser that shows the item asks
//! this route, so the answers of Quven are kept for a while and shared: the server for five
//! minutes, the statistics for a minute, and what plays now for the time that Quven names
//! in `refreshAfterSeconds` (five to 60 seconds). A 429 pauses all routes for a minute.

use sha2::{Digest, Sha256};
use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::Mutex;

use axum::Extension;
use axum::extract::State;
use axum::http::StatusCode;
use organizr_integrations::http::time_limit;
use organizr_integrations::quven::{Failure, Install, Resource, Update};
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

#[derive(Debug)]
struct Entry {
    since: Instant,
    duration: Duration,
    value: Value,
    tag: Option<String>,
}

/// A settings change detaches in-flight work from the new server and key.
#[derive(Default, Debug)]
pub(crate) struct Cache {
    scope: [u8; 32],
    current: Arc<Resources>,
}

#[derive(Default, Debug)]
struct Resources {
    server: Mutex<Slot>,
    sessions: Mutex<Slot>,
    statistics: Mutex<Slot>,
    budget: Mutex<Budget>,
}

#[derive(Default, Debug)]
struct Slot {
    entry: Option<Entry>,
    failure: Option<(Instant, Failure)>,
}

#[derive(Default, Debug)]
struct Budget {
    requests: VecDeque<Instant>,
    throttled: Option<Instant>,
}

impl Cache {
    fn select(&mut self, install: &Install<'_>) -> Arc<Resources> {
        let scope: [u8; 32] =
            Sha256::digest(format!("{}\n{}", install.url, install.key.trim())).into();
        if self.scope != scope {
            *self = Self {
                scope,
                ..Self::default()
            };
        }
        Arc::clone(&self.current)
    }
}

impl Budget {
    fn reserve(&mut self, now: Instant) -> Result<(), Failure> {
        let recent = |at: &Instant| now.saturating_duration_since(*at) < Duration::from_mins(1);
        while self.requests.front().is_some_and(|at| !recent(at)) {
            self.requests.pop_front();
        }
        if self.requests.len() >= 120 || self.throttled.as_ref().is_some_and(recent) {
            return Err(Failure::Status(429));
        }
        self.requests.push_back(now);
        Ok(())
    }
}

impl Resources {
    async fn read(
        &self,
        install: &Install<'_>,
        http: &organizr_integrations::http::Outbound,
        resource: Resource,
    ) -> Result<Value, Failure> {
        // Only callers waiting on the same resource share the network wait.
        let mut slot = match resource {
            Resource::Server => &self.server,
            Resource::Sessions => &self.sessions,
            Resource::Statistics => &self.statistics,
        }
        .lock()
        .await;
        if let Some(entry) = &slot.entry
            && entry.since.elapsed() < entry.duration
        {
            return Ok(entry.value.clone());
        }
        if let Some((since, failure)) = &slot.failure
            && since.elapsed() < Duration::from_secs(5)
        {
            return Err(failure.clone());
        }
        self.budget.lock().await.reserve(Instant::now())?;
        let tag = slot.entry.as_ref().and_then(|entry| entry.tag.as_deref());
        match install.update(http, resource, tag).await {
            Ok(Update::Unchanged) => {
                let entry = slot.entry.as_mut().ok_or(Failure::NotQuven)?;
                entry.since = Instant::now();
                Ok(entry.value.clone())
            }
            Ok(Update::Changed(value, tag)) => {
                let duration = match resource {
                    Resource::Server => SERVER_KEPT_FOR,
                    Resource::Statistics => STATISTICS_KEPT_FOR,
                    Resource::Sessions => Duration::from_secs(
                        value
                            .get("refreshAfterSeconds")
                            .and_then(Value::as_u64)
                            .unwrap_or(5)
                            .clamp(5, 60),
                    ),
                };
                slot.entry = Some(Entry {
                    since: Instant::now(),
                    duration,
                    tag,
                    value: value.clone(),
                });
                Ok(value)
            }
            Err(failure) => {
                if failure == Failure::Status(429) {
                    self.budget.lock().await.throttled = Some(Instant::now());
                } else {
                    slot.failure = Some((Instant::now(), failure.clone()));
                }
                Err(failure)
            }
        }
    }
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

    let cache = state.quven.lock().await.select(&install);
    let server = cache
        .read(&install, http, Resource::Server)
        .await
        .map_err(|failure| {
            tracing::warn!(%failure, "Quven gave no server");
            Refusal::Request(StatusCode::INTERNAL_SERVER_ERROR, failure.to_string())
        })?;
    let streams = if settings.homepage_quven_streams {
        part(cache.read(&install, http, Resource::Sessions).await)
    } else {
        Value::Null
    };
    let statistics = if settings.homepage_quven_statistics {
        part(cache.read(&install, http, Resource::Statistics).await)
    } else {
        Value::Null
    };
    drop(cache);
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
    use super::{Budget, Cache, Failure, Install, Resource, link_of};
    use std::time::{Duration, Instant};

    #[test]
    fn the_quven_budget_is_a_rolling_minute() {
        let mut cache = Budget::default();
        let start = Instant::now();
        for _ in 0..120 {
            assert_eq!(cache.reserve(start), Ok(()));
        }
        assert_eq!(
            cache.reserve(start + Duration::from_secs(59)),
            Err(Failure::Status(429))
        );
        assert_eq!(cache.reserve(start + Duration::from_secs(60)), Ok(()));
    }

    #[tokio::test]
    async fn revalidates_expired_server_data_and_reuses_the_body_on_304() {
        use axum::http::{HeaderMap, StatusCode};
        use axum::response::IntoResponse;
        use organizr_integrations::http::Outbound;
        use organizr_testkit::services::StandIn;
        let service = StandIn::start(axum::Router::new().fallback(
            |headers: HeaderMap| async move {
                if headers.contains_key("if-none-match") {
                    return StatusCode::NOT_MODIFIED.into_response();
                }
                (
                    [("etag", "\"v1\"")],
                    axum::Json(
                        serde_json::json!({"apiVersion": 1, "name": "Test", "version": "1"}),
                    ),
                )
                    .into_response()
            },
        ))
        .await;
        let url = service.url();
        let install = Install {
            url: &url,
            key: "test",
            timeout: None,
            never_check_certificate: false,
        };
        let http = Outbound::new().expect("client");
        let cache = Cache::default().select(&install);
        let first = cache
            .read(&install, &http, Resource::Server)
            .await
            .expect("first read");
        cache
            .server
            .lock()
            .await
            .entry
            .as_mut()
            .expect("saved")
            .duration = Duration::ZERO;
        assert_eq!(
            cache.read(&install, &http, Resource::Server).await,
            Ok(first)
        );
        let seen = service.seen();
        assert_eq!(seen.len(), 2);
        assert_eq!(
            seen.last().and_then(|r| r.header("if-none-match")),
            Some("\"v1\"")
        );
    }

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
