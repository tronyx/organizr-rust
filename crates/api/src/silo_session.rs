//! The login session that single sign-on opened at Silo, which a logout of Organizr
//! ends (D-231).
//!
//! The refresh token of Silo goes to the browser, and Silo replaces it at each use, so
//! Organizr cannot end the session with it later. It keeps, in a sealed cookie that no
//! script reads, the ids of the account and of the session at Silo. The cookie is sealed
//! under the hash of the Organizr session token of the login, so it opens only together
//! with that session: a cookie from another browser ends nothing.

use std::time::SystemTime;

use axum::http::HeaderValue;
use organizr_auth::secrets::{PREFIX, SecretBox};
use serde::{Deserialize, Serialize};

use crate::cookies::{CookieError, CookieScope};

/// The cookie that names the login session at Silo.
pub const SILO_SESSION_COOKIE: &str = "organizr_silo_session";

/// The ids of a login session at Silo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SiloLoginSession {
    /// The id of the account at Silo.
    pub account: String,
    /// The id of the login session at Silo.
    pub session: String,
}

/// The name under which the ids are sealed, for the hash of an Organizr session token.
fn sealed_as(token_hash: &str) -> String {
    format!("silo/login_session/{token_hash}")
}

impl SiloLoginSession {
    /// The value of the cookie: the sealed JSON, as hexadecimal digits.
    pub fn seal(&self, secrets: &SecretBox, token_hash: &str) -> Option<String> {
        let text = serde_json::to_string(self).ok()?;
        let sealed = secrets
            .seal(&sealed_as(token_hash), &text)
            .inspect_err(|error| {
                tracing::error!(%error, "the cookie of the Silo session could not be sealed");
            })
            .ok()?;
        sealed.strip_prefix(PREFIX).map(str::to_owned)
    }

    /// The ids in a cookie value, when it opens for the Organizr session token with the
    /// given hash.
    pub fn open(secrets: &SecretBox, token_hash: &str, value: &str) -> Option<Self> {
        if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return None;
        }
        let text = secrets
            .open(&sealed_as(token_hash), &format!("{PREFIX}{value}"))
            .ok()?;
        serde_json::from_str(&text).ok()
    }
}

/// The `Set-Cookie` values of the cookie, which no script reads, until `expires`.
pub fn session_cookie(
    scope: &CookieScope,
    value: &str,
    expires: SystemTime,
) -> Result<[HeaderValue; 2], CookieError> {
    scope.set_hidden(SILO_SESSION_COOKIE, value, expires)
}

#[cfg(test)]
mod tests {
    use organizr_auth::secrets::SecretBox;

    use super::SiloLoginSession;

    fn ids() -> SiloLoginSession {
        SiloLoginSession {
            account: "12".to_owned(),
            session: "6f1c2a1e-8d3b-4f0e-9a7c-2b5d8e1f3a4c".to_owned(),
        }
    }

    #[test]
    fn the_cookie_opens_only_with_the_session_of_its_login() {
        let secrets = SecretBox::with_random_key().expect("a box");
        let value = ids().seal(&secrets, "hash-a").expect("sealed");

        assert_eq!(
            SiloLoginSession::open(&secrets, "hash-a", &value),
            Some(ids())
        );
        assert_eq!(SiloLoginSession::open(&secrets, "hash-b", &value), None);
        let other = SecretBox::with_random_key().expect("a box");
        assert_eq!(SiloLoginSession::open(&other, "hash-a", &value), None);
    }

    #[test]
    fn a_value_that_is_not_sealed_does_not_open() {
        let secrets = SecretBox::with_random_key().expect("a box");
        let plain = serde_json::to_string(&ids()).expect("JSON");

        assert_eq!(SiloLoginSession::open(&secrets, "hash-a", &plain), None);
        assert_eq!(SiloLoginSession::open(&secrets, "hash-a", ""), None);
    }
}
