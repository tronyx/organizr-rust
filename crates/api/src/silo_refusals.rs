//! The users for whom Silo refused the login of single sign-on (D-231).
//!
//! Each login of single sign-on spends one of the ten sign-in attempts that Silo allows
//! a name, so a user whose Silo password is not the Organizr password would spend one
//! at each Organizr login, until Silo locks the name. After a refusal, single sign-on
//! to Silo is skipped for that user while the Organizr password stays the same.
//!
//! A mark applies to the account, the Silo server and the stored password hash. A
//! refusal from the login back end `silo` sets the mark too when the same name and
//! password pass the local login, so single sign-on does not spend another attempt.
//! A login that the Silo back end accepts clears the marks for that name. A restart
//! clears all marks.

use std::collections::HashSet;
use std::sync::Mutex;

/// The most marks that are kept. Past it, all are forgotten, so the set cannot grow
/// without end.
const MOST_MARKS: usize = 10_000;

/// The marks pair a lowercase user name with the server address and stored password hash.
#[derive(Debug, Default)]
pub struct SiloRefusals {
    marks: Mutex<HashSet<(String, String)>>,
}

impl SiloRefusals {
    fn marks(&self) -> std::sync::MutexGuard<'_, HashSet<(String, String)>> {
        // A thread that panicked with the lock leaves a set that is still whole.
        self.marks
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Whether Silo refused the user with this password hash before.
    pub fn is_refused(&self, username: &str, password_hash: &str) -> bool {
        self.marks()
            .contains(&(username.to_lowercase(), password_hash.to_owned()))
    }

    /// Notes that Silo refused the user with this password hash.
    pub fn refuse(&self, username: &str, password_hash: &str) {
        let mut marks = self.marks();
        if marks.len() >= MOST_MARKS {
            marks.clear();
        }
        marks.insert((username.to_lowercase(), password_hash.to_owned()));
    }

    /// Forgets the marks of a user name, whatever the password hash.
    pub fn clear(&self, username: &str) {
        let username = username.to_lowercase();
        self.marks().retain(|(name, _)| *name != username);
    }
}

#[cfg(test)]
mod tests {
    use super::SiloRefusals;

    #[test]
    fn a_mark_holds_for_one_password_hash_and_any_letter_case() {
        let refusals = SiloRefusals::default();
        refusals.refuse("Robin", "hash-one");
        assert!(refusals.is_refused("robin", "hash-one"));
        // A new password is a new chance.
        assert!(!refusals.is_refused("robin", "hash-two"));
        assert!(!refusals.is_refused("pat", "hash-one"));
        refusals.clear("ROBIN");
        assert!(!refusals.is_refused("robin", "hash-one"));
    }
}
