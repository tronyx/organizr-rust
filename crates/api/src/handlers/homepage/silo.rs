//! Silo on the homepage: what plays now, what was added, the details of an item, and the
//! pictures of the server (D-229).
//!
//! Silo is no server of the PHP application. Its items have the form of the items of
//! Plex, Emby and Jellyfin, so the interface shows them with the same cards.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use axum::Extension;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::Response;
use organizr_integrations::emby::picture_name;
use organizr_integrations::http::{Outbound, time_limit};
use organizr_integrations::silo::{self, ItemContext, PICTURE_TYPES, SOURCE, Server, SiloError};
use organizr_settings::Settings;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::plex::{LARGEST_SIDE, PICTURE_LIMIT};
use super::{Permissions, no_requests, service_url};
use crate::api_data::ApiData;
use crate::caller::Caller;
use crate::envelope::Envelope;
use crate::handlers::fields::Refusal;
use crate::picture_cache;
use crate::state::AppState;

/// How long the server has to answer the question for the details of an item.
const DETAILS_TIME_LIMIT: Duration = Duration::from_secs(60);

/// The name of the server in texts.
const NAME: &str = "Silo";

/// One of the parts of the server on the homepage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// What plays now.
    Streams,
    /// What was added.
    Recent,
    /// The details of one item, and the pictures.
    Metadata,
}

/// What must hold before a caller gets a part.
pub fn permissions(part: Part) -> Permissions {
    let more = match part {
        Part::Streams => Some(("homepageSiloStreams", "homepageSiloStreamsAuth")),
        Part::Recent => Some(("homepageSiloRecent", "homepageSiloRecentAuth")),
        Part::Metadata => None,
    };
    let mut enabled = vec!["homepageSiloEnabled".to_owned()];
    let mut auth = vec!["homepageSiloAuth".to_owned()];
    if let Some((switch, level)) = more {
        enabled.push(switch.to_owned());
        auth.push(level.to_owned());
    }
    Permissions {
        enabled,
        auth,
        not_empty: vec!["siloURL".to_owned(), "siloToken".to_owned()],
    }
}

/// The server of the settings, at its full address.
pub(crate) fn server<'a>(
    settings: &'a Settings,
    url: &'a str,
    timeout: Option<Duration>,
) -> Server<'a> {
    Server {
        url,
        token: &settings.silo_token,
        timeout,
        never_check_certificate: settings.silo_disable_cert_check,
    }
}

/// What a request for a part needs: the server, and what the caller sees.
struct Asked {
    settings: Arc<Settings>,
    url: String,
    show_names: bool,
    fresh: String,
}

impl Asked {
    fn new(state: &AppState, caller: &Caller, part: Part) -> Result<Self, Refusal> {
        let settings = state.settings();
        permissions(part).check(&settings, caller)?;
        let show_names = settings.homepage_show_stream_names
            && u32::from(caller.level().get()) <= settings.homepage_show_stream_names_auth;
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_secs());
        Ok(Self {
            url: service_url(&settings.silo_url),
            show_names,
            // The time makes the address of a picture new, so it is fetched again.
            fresh: format!("{now:x}"),
            settings,
        })
    }

    fn server(&self, timeout: Option<Duration>) -> Server<'_> {
        server(&self.settings, &self.url, timeout)
    }

    fn context(&self) -> ItemContext<'_> {
        let scale = self.settings.cache_image_size;
        ItemContext {
            show_names: self.show_names,
            link: &self.settings.homepage_silo_link,
            open_tab: false,
            tab_name: "",
            poster: (200 * scale, 300 * scale),
            wide: (1200 * scale, 675 * scale),
            fresh: &self.fresh,
        }
    }

    /// The answer when the server refused a request.
    fn refused() -> Refusal {
        Refusal::Request(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("{NAME} Error Occurred"),
        )
    }

    /// The answer when the server cannot be reached. The text names no address.
    fn unreachable(error: &SiloError) -> Refusal {
        tracing::warn!(%error, "the Silo server gave no answer");
        Refusal::Request(StatusCode::INTERNAL_SERVER_ERROR, error.to_string())
    }

    /// The client for the requests to the server.
    fn http(&self, state: &AppState) -> Result<Outbound, Refusal> {
        state
            .outbound_for(self.settings.silo_use_custom_certificate)
            .ok_or_else(no_requests)
    }

    /// The primary profile of the account of the key, whose eyes the catalog uses.
    async fn profile(
        state: &AppState,
        http: &Outbound,
        server: &Server<'_>,
    ) -> Result<String, Refusal> {
        primary_profile(state, http, server)
            .await
            .map_err(|error| Self::unreachable(&error))?
            .ok_or_else(Self::refused)
    }
}

/// The primary profile of the account of the key, as Silo named it in the last five
/// minutes, or else as it names it now. A homepage asks for many pictures at once, and
/// each needs the profile.
async fn primary_profile(
    state: &AppState,
    http: &Outbound,
    server: &Server<'_>,
) -> Result<Option<String>, SiloError> {
    let memo = state.silo_memo();
    let which = format!("{}\n{}", server.url, server.token);
    if let Some(profile) = memo.profile(&which, Instant::now()) {
        return Ok(Some(profile));
    }
    let profile = server.primary_profile(http).await?;
    if let Some(profile) = &profile {
        memo.keep_profile(&which, profile, Instant::now());
    } else {
        memo.forget_profile(&which);
    }
    Ok(profile)
}

fn artwork_prefix(server: &Server<'_>, profile: &str) -> String {
    let scope = Sha256::digest(format!("{}\n{}\n{}", server.url, server.token, profile));
    format!("{SOURCE}-{}-", hex::encode(scope))
}

/// Login backgrounds can only come from the last known profile of the configured key.
pub(crate) fn login_prefix(state: &AppState, settings: &Settings) -> Option<String> {
    if !settings.homepage_silo_enabled || !settings.use_random_media_image {
        return None;
    }
    let url = service_url(&settings.silo_url);
    let server = server(settings, &url, None);
    let profile = state
        .silo_memo()
        .last_profile(&format!("{}\n{}", server.url, server.token))?;
    Some(artwork_prefix(&server, &profile))
}

/// The answer around the items, as for the other media servers.
fn answer(items: &[Value]) -> Envelope<Value> {
    Envelope::success(json!({ "content": items }))
}

/// `GET /homepage/silo/streams`: what plays on the Silo server now, and who watches live
/// TV (D-254).
pub async fn streams(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
) -> Result<Envelope<Value>, Refusal> {
    let asked = Asked::new(&state, &caller, Part::Streams)?;
    let http = &asked.http(&state)?;
    let timeout = time_limit(&asked.settings.homepage_stream_refresh.to_string());
    let server = asked.server(timeout);
    let (sessions, viewers) = tokio::join!(server.sessions(http), server.live_viewers(http));
    let sessions = sessions
        .map_err(|error| Asked::unreachable(&error))?
        .ok_or_else(Asked::refused)?;
    let which = format!("{}\n{}", server.url, server.token);
    let viewers = state
        .silo_memo()
        .keep_viewers(&which, viewers, Instant::now());
    let context = asked.context();
    let mut items = silo::session_items(&sessions, &context);
    items.extend(silo::live_items(&viewers, &context));
    Ok(answer(&items))
}

/// `GET /homepage/silo/recent`: the items that were added to the Silo server last, as
/// the primary profile of the key sees them.
pub async fn recent(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
) -> Result<Envelope<Value>, Refusal> {
    let asked = Asked::new(&state, &caller, Part::Recent)?;
    let http = &asked.http(&state)?;
    let timeout = time_limit(&asked.settings.homepage_recent_refresh.to_string());
    let server = asked.server(timeout);
    let profile = Asked::profile(&state, http, &server).await?;
    let added = server
        .recently_added(http, &profile, asked.settings.homepage_recent_limit)
        .await
        .map_err(|error| Asked::unreachable(&error))?
        .ok_or_else(Asked::refused)?;
    Ok(answer(&silo::catalog_items(&added, &asked.context())))
}

/// `POST /homepage/silo/metadata`: the details of the item whose key the body names.
pub async fn metadata(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
    data: ApiData,
) -> Result<Envelope<Value>, Refusal> {
    let asked = Asked::new(&state, &caller, Part::Metadata)?;
    let key = match data.field("key") {
        Some(Value::String(key)) => key.clone(),
        Some(Value::Number(key)) => key.to_string(),
        _ => String::new(),
    };
    // The key is the id of an item. Anything else could name another path.
    if !silo::is_id(&key) {
        return Err(Refusal::unprocessable(&format!(
            "{NAME} Metadata key is not defined"
        )));
    }
    let http = &asked.http(&state)?;
    let server = asked.server(Some(DETAILS_TIME_LIMIT));
    let profile = Asked::profile(&state, http, &server).await?;
    let context = asked.context();
    let details = server
        .details(http, &profile, &key, (context.poster.0, context.wide.0))
        .await
        .map_err(|error| Asked::unreachable(&error))?
        .ok_or_else(Asked::refused)?;
    let item = silo::catalog_item(&details, &context);
    Ok(answer(item.as_slice()))
}

/// `GET /homepage/image` with the source `silo`: a picture of an item of the Silo
/// server, at most as large as the given size. The server keeps the picture for a week.
///
/// The query names the id of the item (`img`), the type of the picture (`type`:
/// `Primary` for the poster, `Backdrop` for the wide picture; for `Logo` see [`logo`]), the size (`width`,
/// `height`) and the key of the picture in the cache (`key`). A `$` in the key asks for
/// the picture anew.
///
/// Silo gives its pictures at signed paths that expire, so a picture that the cache does
/// not hold takes the details of the item first, for a path that is valid now.
pub async fn image(
    state: &AppState,
    caller: &Caller,
    query: &HashMap<String, String>,
    not_found: &(dyn Fn() -> Refusal + Sync),
) -> Result<Response, Refusal> {
    let field = |name: &str| query.get(name).map_or_default(String::as_str);
    let (key, refresh) = match field("key").split_once('$') {
        Some((key, _)) => (key, true),
        None => (field("key"), false),
    };
    let side = |name: &str| {
        field(name)
            .parse::<u32>()
            .ok()
            .filter(|side| (1..=LARGEST_SIDE).contains(side))
    };
    let (item, picture) = (field("img"), field("type"));
    if let (silo::LOGO, Some(width), Some(height)) = (picture, side("width"), side("height")) {
        return logo(state, caller, (item, (width, height), refresh), not_found).await;
    }
    let (true, Some(width), Some(height)) = (
        silo::is_id(item) && PICTURE_TYPES.contains(&picture),
        side("width"),
        side("height"),
    ) else {
        return Err(not_found());
    };
    // The name in the cache comes from the picture that is fetched, not from the key
    // alone, so one picture cannot take the place of another (D-153).
    let name = picture_name(item, picture, (width, height), key)
        .filter(|name| picture_cache::is_cache_name(name))
        .ok_or_else(not_found)?;
    let asked = Asked::new(state, caller, Part::Metadata)?;
    let cache = state.picture_cache().ok_or_else(not_found)?;
    let http = &asked.http(state)?;
    let server = asked.server(None);
    let failed = |error: SiloError| {
        tracing::warn!(%error, "a picture of the Silo server could not be loaded");
        not_found()
    };
    let (profile, offline) = match primary_profile(state, http, &server).await {
        Ok(Some(profile)) => (profile, false),
        Ok(None) => return Err(not_found()),
        Err(error) if refresh => return Err(failed(error)),
        Err(error) => {
            let which = format!("{}\n{}", server.url, server.token);
            let last = state
                .silo_memo()
                .last_profile(&which)
                .ok_or_else(|| failed(error))?;
            (last, true)
        }
    };
    let name = format!("{}{name}", artwork_prefix(&server, &profile));
    if !refresh
        && cache.is_fresh(&name)
        && let Some(content) = cache.read(&name).await
    {
        return picture_cache::picture_response(content).ok_or_else(not_found);
    }
    // A poster that stands in for a wide picture that Silo has not stored yet, for an
    // hour, so each homepage does not ask Silo for it again.
    if !refresh && let Some(content) = state.silo_memo().stand_in(&name, Instant::now()) {
        return picture_cache::picture_response(content.to_vec()).ok_or_else(not_found);
    }
    if offline {
        return Err(not_found());
    }
    let (path, keep) = picture_on_server(&profile, &server, http, item, picture, width)
        .await
        .map_err(failed)?
        .ok_or_else(not_found)?;
    let content = server
        .picture(http, &path, PICTURE_LIMIT)
        .await
        .map_err(failed)?
        .filter(|content| picture_cache::picture_type(content).is_some())
        .ok_or_else(not_found)?;
    if keep {
        if let Err(error) = cache.keep(&name, &content).await {
            tracing::warn!(%error, "a picture of the Silo server could not be kept");
        }
    } else {
        state
            .silo_memo()
            .keep_stand_in(&name, content.clone(), Instant::now());
    }
    picture_cache::picture_response(content).ok_or_else(not_found)
}

/// The logo of a live TV channel, at most as large as the given size, while someone
/// watches the channel (D-254). The server keeps the logo for a week.
///
/// The logo says that someone watches the channel, so it needs the level of the streams,
/// and who watches is checked before the cache is read. The name in the cache comes from
/// the path of the logo, so a new logo shows at once, and never from the request: a name of
/// a wide picture could become the background of the login page, which everybody sees.
async fn logo(
    state: &AppState,
    caller: &Caller,
    (channel, size, refresh): (&str, (u32, u32), bool),
    not_found: &(dyn Fn() -> Refusal + Sync),
) -> Result<Response, Refusal> {
    let asked = Asked::new(state, caller, Part::Streams)?;
    let cache = state.picture_cache().ok_or_else(not_found)?;
    let http = &asked.http(state)?;
    let server = asked.server(None);
    let which = format!("{}\n{}", server.url, server.token);
    let now = Instant::now();
    let viewers = if let Some(viewers) = state.silo_memo().viewers(&which, now) {
        viewers
    } else {
        let viewers = server.live_viewers(http).await;
        state.silo_memo().keep_viewers(&which, viewers, now)
    };
    let path = silo::logo_path(&viewers, channel).ok_or_else(not_found)?;
    let name = picture_name(silo::logo_version(path), silo::LOGO, size, "logo-list")
        .map(|name| format!("{}{name}", artwork_prefix(&server, "live-tv")))
        .filter(|name| picture_cache::is_cache_name(name))
        .ok_or_else(not_found)?;
    if !refresh
        && cache.is_fresh(&name)
        && let Some(content) = cache.read(&name).await
    {
        return picture_cache::picture_response(content).ok_or_else(not_found);
    }
    let content = server
        .picture(http, path, PICTURE_LIMIT)
        .await
        .map_err(|error| {
            tracing::warn!(%error, "the logo of a Silo channel could not be loaded");
            not_found()
        })?
        .filter(|content| picture_cache::picture_type(content).is_some())
        .ok_or_else(not_found)?;
    if let Err(error) = cache.keep(&name, &content).await {
        tracing::warn!(%error, "the logo of a Silo channel could not be kept");
    }
    picture_cache::picture_response(content).ok_or_else(not_found)
}

/// The path on the Silo server of a picture of an item as it is now, and whether the
/// cache may keep what it gives. Nothing when the item has no such picture on Silo, or
/// when the primary profile cannot see the item.
///
/// The administrator's catalog always gives a poster as a path on the server, also for
/// art in a store or at a metadata provider. The regular catalog may give those
/// addresses, which Organizr does not fetch, so it serves only what the other lacks: the
/// wide picture, and posters of what the administrator's catalog doesn't list. That
/// poster is used only after the primary profile has listed the item, so an item hidden
/// from the main profile has no picture here. A wide picture that Silo has not stored
/// yet is an address Organizr does not fetch; the poster stands in for it and is not
/// kept in the cache, only in memory for an hour, so the wide picture shows once Silo has
/// stored it.
async fn picture_on_server(
    profile: &str,
    server: &Server<'_>,
    http: &Outbound,
    item: &str,
    picture: &str,
    width: u32,
) -> Result<Option<(String, bool)>, SiloError> {
    // The primary profile is the list everyone sees. An item it does not list stays
    // hidden, including its poster in the administrator's catalog.
    let Some(details) = server.details(http, profile, item, (width, width)).await? else {
        return Ok(None);
    };
    let admin_poster = async || {
        let found = server.admin_item(http, item).await?;
        Ok::<_, SiloError>(
            found
                .as_ref()
                .and_then(|found| silo::picture_path(found, "Primary"))
                .map(str::to_owned),
        )
    };
    if picture == "Primary"
        && let Some(path) = admin_poster().await?
    {
        return Ok(Some((path, true)));
    }
    if let Some(path) = silo::picture_path(&details, picture) {
        return Ok(Some((path.to_owned(), true)));
    }
    if picture == "Backdrop" {
        return Ok(admin_poster().await?.map(|path| (path, false)));
    }
    Ok(None)
}
