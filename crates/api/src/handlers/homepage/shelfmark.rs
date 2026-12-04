//! The Shelfmark item: the downloads and the book requests of a Shelfmark install. PHP
//! Organizr has no such item (D-227).

use axum::Extension;
use axum::extract::State;
use axum::http::StatusCode;
use organizr_integrations::http::time_limit;
use organizr_integrations::shelfmark::Install;
use serde_json::{Value, json};

use super::{Permissions, no_requests, service_url};
use crate::caller::Caller;
use crate::envelope::Envelope;
use crate::handlers::fields::Refusal;
use crate::state::AppState;

/// What must hold before a caller gets the item. The key may be empty: a Shelfmark without
/// authentication needs none.
pub fn permissions() -> Permissions {
    Permissions {
        enabled: vec!["homepageShelfmarkEnabled".to_owned()],
        auth: vec!["homepageShelfmarkAuth".to_owned()],
        not_empty: vec!["shelfmarkURL".to_owned()],
    }
}

/// The text when the address names no Shelfmark, such as a path without an allowed host.
pub const NOT_CONFIGURED: &str = "Shelfmark is not configured";

/// `GET /homepage/shelfmark/activity`: the downloads, the newest first, and the requests of
/// Shelfmark, with only the fields that the item shows, and the number on the item.
pub async fn activity(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
) -> Result<Envelope<Value>, Refusal> {
    let settings = state.settings();
    permissions().check(&settings, &caller)?;
    let url = service_url(&settings.shelfmark_url);
    if url.is_empty() {
        return Err(Refusal::unprocessable(NOT_CONFIGURED));
    }
    let http = &state
        .outbound_for(settings.shelfmark_use_custom_certificate)
        .ok_or_else(no_requests)?;
    let install = Install {
        url: &url,
        key: &settings.shelfmark_token,
        timeout: time_limit(&settings.homepage_shelfmark_refresh.to_string()),
        never_check_certificate: settings.shelfmark_disable_cert_check,
    };
    let activity = install.activity(http).await.map_err(|failure| {
        tracing::warn!(%failure, "Shelfmark gave no activity");
        Refusal::Request(StatusCode::INTERNAL_SERVER_ERROR, failure.to_string())
    })?;
    let show_type = settings.homepage_shelfmark_show_type;
    // The type of a request goes to the browser only when the item shows it.
    let requests: Vec<Value> = activity
        .requests
        .iter()
        .map(|request| {
            let mut shown = json!(request);
            if let (false, Some(fields)) = (show_type, shown.as_object_mut()) {
                fields.remove("type");
            }
            shown
        })
        .collect();
    Ok(Envelope::success(json!({
        "downloads": activity.downloads,
        "requests": requests,
        "badge": activity.badge,
        "showType": show_type,
    })))
}
