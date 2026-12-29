//! `POST /login`: logging in with a name and a password.

use std::net::IpAddr;
use std::time::{Duration, Instant, SystemTime};

use axum::Extension;
use axum::extract::State;
use axum::http::{HeaderMap, HeaderValue, header};
use axum::response::{IntoResponse, Response};
use organizr_auth::SessionToken;
use organizr_auth::external::{self, ExternalAccount};
use organizr_auth::login::{self, Device, LoggedIn, LoginError, SecondFactor};
use organizr_auth::login_limit::{Attempt, LimitPolicy, has_hidden_characters};
use organizr_domain::{GroupLevel, Timestamp, User};
use organizr_integrations::plex::PlexAccount;
use organizr_settings::{AuthType, Settings};

use crate::api_data::ApiData;
use crate::caller::{MOST_SESSION_COOKIES, now_stamp, session_cookie_name};
use crate::client::{Client, LocalNetworks};
use crate::cookies;
use crate::envelope::{Envelope, NoData};
use crate::error::ApiError;
use crate::handlers::external_login::{self, HandOff};
use crate::handlers::login_backends;
use crate::handlers::mail;
use crate::state::AppState;

/// How long a login lasts when the user did not ask to be remembered.
const ONE_DAY: Duration = Duration::from_hours(24);

/// The longest a login lasts, in days, whatever the setting says.
const MOST_DAYS: u32 = 365;

/// Logs a refused login with the texts of PHP: filters of fail2ban look for "Wrong
/// Password" (issue #13). The typed name goes in the `username` field of the line, as in PHP.
fn log_failed_login(error: &LoginError, name: &str, client: &Client) {
    if matches!(error, LoginError::WrongCredentials) {
        tracing::warn!(user = %name, client = %client.address, "Wrong Password");
    } else {
        tracing::warn!(user = %name, client = %client.address, "Incorrect 2FA");
    }
}

/// `POST /login`: checks a name, or an e-mail address, and a password. When they fit,
/// the answer sets the session cookie.
///
/// Fields of the body: `username`, `password` and, to stay logged in for the number of
/// days of the `rememberMeDays` setting instead of one day, `remember` with any value.
///
/// Failed logins are counted by the address of the client and by the name. When either
/// count reaches the `loginAttempts` setting, the answer is `403 "User is locked out"`,
/// for that login and for every login in the next `loginLockout` milliseconds, whatever
/// the password. The field `loginAttempts` of the body, in which the browser of the PHP
/// application sent its own count, is not read.
pub async fn login(
    State(state): State<AppState>,
    Extension(client): Extension<Client>,
    headers: HeaderMap,
    data: ApiData,
) -> Result<Response, ApiError> {
    let settings = state.settings();
    // A missing field counts as an empty text, as in the PHP application.
    let name = data.text("username").unwrap_or_default();
    let password = data.text("password").unwrap_or_default();
    let lifetime = if data.is_set("remember") {
        ONE_DAY * settings.remember_me_days.min(MOST_DAYS)
    } else {
        ONE_DAY
    };

    let limiter = state.login_limiter();
    // The name and the e-mail address of an account share one count. The account is
    // the one that the login with a password finds.
    let attempt = match state.database().users().find_by_login(&name).await? {
        Some(account) => Attempt::for_account(client.address, account.id),
        None => Attempt::new(client.address, &name),
    };
    let policy = LimitPolicy {
        failures: settings.login_attempts,
        lockout: Duration::from_millis(settings.login_lockout),
    };
    // The attempt counts before the check, so logins at the same time cannot all be
    // checked before the first failure counts (D-139).
    let pending = match limiter.begin(&attempt, policy, Instant::now()) {
        Ok(pending) => pending,
        Err(retry_after) => {
            tracing::warn!(name = %name, client = %client.address, "a login was refused during a lock-out");
            return Err(ApiError::LockedOut { retry_after });
        }
    };

    let now = SystemTime::now();

    // The code of the second factor. With the `ignoreTFALocal` setting, a login from
    // the local network needs none.
    let code = data.text("tfaCode").unwrap_or_default();
    let second_factor = SecondFactor {
        code: &code,
        secrets: state.secrets(),
        skip: settings.ignore_tfa_local
            && LocalNetworks::from_setting(&settings.local_ip_list).contains(&client),
    };
    let request = Attempted {
        name: &name,
        password: &password,
        plex_token: data.text("oAuth").filter(|token| !token.is_empty()),
        kind_of_token: data.text("oAuthType"),
        second_factor,
        device: device_of(&client, &headers),
        address: client.own_address(),
        now: now_stamp(now),
        lifetime,
    };
    let result = check_login(&state, &settings, request).await;
    let outcome = match result {
        Ok(outcome) => outcome,
        // A wrong code counts as a failed login, as a wrong password does.
        Err(error @ (LoginError::WrongCredentials | LoginError::WrongSecondFactor)) => {
            log_failed_login(&error, &name, &client);
            // The failure that reaches the limit already gets the lock-out answer.
            return Err(match pending.failed() {
                Some(retry_after) => {
                    tracing::warn!(
                        name = %name,
                        client = %client.address,
                        seconds = retry_after.as_secs(),
                        "too many logins failed; the client and the name are locked out"
                    );
                    ApiError::LockedOut { retry_after }
                }
                None => error.into(),
            });
        }
        Err(error) => return Err(error.into()),
    };
    pending.succeeded();
    let logged_in = &outcome.logged_in;
    tracing::info!(user = %logged_in.user.username, client = %client.address, "a user logged in");
    if outcome.created {
        let site = mail::site_address(&settings);
        let user = &logged_in.user;
        mail::welcome(&state, &site, &user.username, user.email.as_deref());
        crate::handlers::homepage::ombi::import_users_later(&state, &settings);
    }
    tell_about_a_new_device(&state, &client, logged_in, now_stamp(now)).await?;
    end_earlier_session(&state, &settings, &headers).await?;

    let scope = state.cookie_scope(&headers, client.https);
    let session_cookie = scope.set_session(
        &session_cookie_name(&settings),
        logged_in.token.expose(),
        now + lifetime,
    )?;
    // The PHP application leaves the text of the code check in the answer.
    let answer = if logged_in.second_factor_checked {
        Envelope::success(NoData).with_message("Verification code verified")
    } else {
        Envelope::success(NoData)
    };
    let mut response = answer.into_response();
    cookies::append(&mut response, session_cookie);
    if outcome.with_plex_token {
        // The PHP application marks a login with a Plex token for its interface.
        cookies::append(&mut response, scope.set("oAuth", "true", now + lifetime)?);
    }

    let level = level_after_login(&state, &headers, &client, &outcome.logged_in.user).await?;

    let expires = now + ONE_DAY * settings.remember_me_days.min(MOST_DAYS);
    let sessions = single_sign_on(
        &state, &headers, &client, &outcome, &password, level, expires,
    )
    .await?;
    cookies::append(&mut response, sessions);
    Ok(response)
}

/// Ends the session of the cookie that the browser sent with its login. The new session
/// takes its place, so the old token cannot be used any more, for example by somebody
/// who saw it.
///
/// This runs after the check for a new device, which counts the sessions of the
/// browser.
async fn end_earlier_session(
    state: &AppState,
    settings: &Settings,
    headers: &HeaderMap,
) -> Result<(), ApiError> {
    // After a login, the key file of an import of the set-up wizard can no longer be
    // downloaded: it is downloaded before the first login, or not at all (D-211).
    state.forget_key_download();
    let cookie_name = session_cookie_name(settings);
    let tokens = cookies::cookie_values(headers, &cookie_name)
        .take(MOST_SESSION_COOKIES)
        .filter_map(SessionToken::parse);
    for token in tokens {
        state
            .database()
            .sessions()
            .delete_by_token(&token.hash())
            .await?;
    }
    Ok(())
}

/// The level of the user who logged in. The login of an Admin stores the address of the
/// site for e-mails, when none is stored yet (D-138).
async fn level_after_login(
    state: &AppState,
    headers: &HeaderMap,
    client: &Client,
    user: &User,
) -> Result<GroupLevel, ApiError> {
    let level = state
        .database()
        .groups()
        .find(user.group)
        .await?
        .map_or(GroupLevel::GUEST, |group| group.level);
    if level == GroupLevel::ADMIN {
        mail::remember_site(state, headers, client).await;
        super::trusted_hosts::remember_host(state, headers).await;
    }
    Ok(level)
}

/// Gets the user a session of each application of single sign-on, and returns the
/// cookies for the browser. They last as long as a login with "remember me" does.
async fn single_sign_on(
    state: &AppState,
    headers: &HeaderMap,
    client: &Client,
    outcome: &Outcome,
    password: &str,
    level: GroupLevel,
    expires: SystemTime,
) -> Result<Vec<HeaderValue>, ApiError> {
    let user = &outcome.logged_in.user;
    let token_hash = outcome.logged_in.token.hash();
    let hand_off = HandOff {
        user,
        level,
        password,
        plex_token: outcome.plex_token.as_deref(),
        plex_email: outcome.plex_email.as_deref(),
        expires,
        token_hash: token_hash.as_str(),
    };
    Ok(external_login::hand_off(state, headers, client, hand_off).await)
}

/// What a login brings.
struct Attempted<'a> {
    name: &'a str,
    password: &'a str,
    /// The token of the field `oAuth`.
    plex_token: Option<String>,
    /// The field `oAuthType`.
    kind_of_token: Option<String>,
    second_factor: SecondFactor<'a>,
    device: Device,
    /// The address of the browser, when it is known.
    address: Option<IpAddr>,
    now: Timestamp,
    lifetime: Duration,
}

/// A login that passed.
struct Outcome {
    logged_in: LoggedIn,
    /// Whether the login made the account.
    created: bool,
    /// The Plex token of the user, when Plex checked the login.
    plex_token: Option<String>,
    /// The e-mail address of the Plex account, which plex.tv vouches for, when Plex
    /// checked the login (D-150).
    plex_email: Option<String>,
    /// Whether the login came with a Plex token and no password.
    with_plex_token: bool,
}

/// Who vouched for a login.
enum Vouched {
    /// Plex, with the account that it describes.
    Plex(PlexAccount),
    /// One of the other back ends of `authBackend`.
    Server(login_backends::Vouched),
}

/// Checks a login: with Plex or the other back end of `authBackend` when the request or
/// the settings ask for that, and with the stored password when the settings allow it.
async fn check_login(
    state: &AppState,
    settings: &Settings,
    request: Attempted<'_>,
) -> Result<Outcome, LoginError> {
    // A name with a character that shows nothing is no real name, and a login server
    // could take it for another one, so no server is asked; it fails as a wrong password
    // (D-199).
    if has_hidden_characters(request.name) {
        return Err(LoginError::WrongCredentials);
    }
    let database = state.database();
    let with_plex_token = request.plex_token.is_some();
    let vouched = if let Some(token) = &request.plex_token {
        if request.kind_of_token.as_deref() != Some(external_login::PLEX_BACKEND) {
            return Err(LoginError::UnknownTokenKind);
        }
        if !settings.plex_oauth {
            return Err(LoginError::TokenLoginIsOff);
        }
        match external_login::by_plex_token(state, settings, token).await {
            Some(account) => Ok(Some(Vouched::Plex(account))),
            None => return Err(LoginError::WrongCredentials),
        }
    } else if settings.auth_type == AuthType::Internal {
        Ok(None)
    } else if settings.auth_backend == external_login::PLEX_BACKEND {
        let account =
            external_login::by_plex_password(state, settings, request.name, request.password).await;
        Ok(account.map(Vouched::Plex))
    } else if login_backends::is_password_backend(&settings.auth_backend) {
        let who = (request.name, request.password, request.address);
        let account = login_backends::check(state, settings, who).await;
        account.map(|account| account.map(Vouched::Server))
    } else {
        Ok(None)
    };

    let Ok(Some(vouched)) = vouched else {
        // Only the service counts with `external`. Every other setting takes the stored
        // password, also after the service said no or could not be reached.
        if settings.auth_type == AuthType::External {
            return Err(LoginError::WrongCredentials);
        }
        let logged_in = login::with_password(
            database,
            request.name,
            request.password,
            request.second_factor,
            request.device,
            request.now,
            request.lifetime,
        )
        .await?;
        if let Err(refusal) = vouched {
            refusal.remember(state, request.name, &logged_in.user);
        }
        return Ok(Outcome {
            logged_in,
            created: false,
            plex_token: None,
            plex_email: None,
            with_plex_token: false,
        });
    };

    let second_factor = SecondFactor {
        // With the `ignoreTFAIfPlexOAuth` setting, Plex is the second factor.
        skip: request.second_factor.skip || (with_plex_token && settings.ignore_tfa_if_plex_o_auth),
        ..request.second_factor
    };
    let account = match &vouched {
        Vouched::Plex(account) => ExternalAccount {
            username: &account.username,
            email: &account.email,
            password: (!with_plex_token).then_some(request.password),
            plex_token: Some(&account.token),
            found_by: None,
            may_open_privileged: external_login::is_plex_owner(settings, account),
        },
        Vouched::Server(account) => ExternalAccount {
            username: &account.username,
            email: &account.email,
            password: Some(request.password),
            plex_token: None,
            found_by: Some(&account.typed),
            may_open_privileged: !account.open,
        },
    };
    let done = external::log_in(
        database,
        account,
        second_factor,
        request.device,
        request.now,
        request.lifetime,
    )
    .await?;
    Ok(Outcome {
        logged_in: done.logged_in,
        created: done.created,
        plex_email: match &vouched {
            Vouched::Plex(account) => Some(account.email.clone()).filter(|email| !email.is_empty()),
            Vouched::Server(_) => None,
        },
        plex_token: match vouched {
            Vouched::Plex(account) => Some(account.token),
            Vouched::Server(_) => None,
        },
        with_plex_token,
    })
}

/// The device that a request comes from: the address of the client and the name that
/// the browser gives itself.
pub fn device_of(client: &Client, headers: &HeaderMap) -> Device {
    Device {
        ip: client.address,
        user_agent: headers
            .get(header::USER_AGENT)
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned),
    }
}

/// Sends the user an e-mail when this login is the first session of the account from
/// this browser. The mail plugin must be on, and the account must have an address.
async fn tell_about_a_new_device(
    state: &AppState,
    client: &Client,
    logged_in: &LoggedIn,
    now: Timestamp,
) -> Result<(), ApiError> {
    let settings = state.settings();
    if !settings.mailer_enabled {
        return Ok(());
    }
    let (Some(address), Some(browser)) = (
        logged_in.user.email.as_deref(),
        logged_in.session.user_agent.as_deref(),
    ) else {
        return Ok(());
    };
    let sessions = state
        .database()
        .sessions()
        .list_valid_of_user(logged_in.user.id, now)
        .await?;
    let from_this_browser = sessions
        .iter()
        .filter(|session| session.user_agent.as_deref() == Some(browser))
        .count();
    if from_this_browser <= 1 {
        let site = mail::site_address(&settings);
        let device = mail::NewDevice {
            username: &logged_in.user.username,
            address,
            ip: client.address,
            browser,
        };
        mail::new_device(state, &site, device);
    }
    Ok(())
}
