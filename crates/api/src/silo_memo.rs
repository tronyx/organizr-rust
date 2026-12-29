//! What Organizr remembers of a Silo server for a short time, in memory (D-229): the
//! primary profile of the key, and the posters that stand in for wide pictures that Silo
//! has not stored yet. Also who watches live TV, so that the logos of the channels need
//! no list of their own (D-254).
//!
//! The picture cache on disk keeps a picture for a week, which is too long for a stand-in:
//! the wide picture should show once Silo has stored it. Without this memory, each
//! homepage asked Silo again for each such card: the profile, the details of the item,
//! its poster and the picture.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde_json::Value;

/// How long a poster stands in for a wide picture before Silo is asked again.
pub const STAND_IN_TIME: Duration = Duration::from_hours(1);

/// How long the primary profile of a key is remembered.
pub const PROFILE_TIME: Duration = Duration::from_mins(5);

/// How long the viewers of live TV are remembered.
pub const VIEWERS_TIME: Duration = Duration::from_secs(30);

/// Bound both the number of posters and their combined allocation.
const MOST_STAND_INS: usize = 200;
const MAX_POSTER_BYTES: usize = 32 * 1024 * 1024;

/// The stand-in posters by their cache name, with the time each was fetched.
type StandIns = HashMap<String, (Instant, Arc<Vec<u8>>)>;

/// The server and the key, and the viewers of live TV with the time they were read.
type Viewers = (String, Instant, Arc<Vec<Value>>);

/// The memory of one install.
#[derive(Debug, Default)]
pub struct SiloMemo {
    stand_ins: Mutex<StandIns>,
    /// The server and the key, and the profile with the time it was read.
    profile: Mutex<Option<(String, Instant, String)>>,
    viewers: Mutex<Option<Viewers>>,
}

impl SiloMemo {
    /// The poster that stands in for the wide picture with the given cache name, when it
    /// was fetched less than [`STAND_IN_TIME`] ago.
    pub fn stand_in(&self, name: &str, now: Instant) -> Option<Arc<Vec<u8>>> {
        let stand_ins = self
            .stand_ins
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        stand_ins
            .get(name)
            .filter(|(since, _)| now.saturating_duration_since(*since) < STAND_IN_TIME)
            .map(|(_, content)| Arc::clone(content))
    }

    /// Remembers the poster that stands in for a wide picture. When the memory is full,
    /// stand-ins that expired go first, then the oldest one.
    pub fn keep_stand_in(&self, name: &str, content: Vec<u8>, now: Instant) {
        if content.capacity() > MAX_POSTER_BYTES {
            return;
        }
        let mut stand_ins = self
            .stand_ins
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        stand_ins.remove(name);
        stand_ins.retain(|_, (since, _)| now.saturating_duration_since(*since) < STAND_IN_TIME);
        let mut bytes = content.capacity()
            + stand_ins
                .values()
                .map(|(_, poster)| poster.capacity())
                .sum::<usize>();
        while stand_ins.len() >= MOST_STAND_INS || bytes > MAX_POSTER_BYTES {
            let Some(oldest) = stand_ins
                .iter()
                .min_by_key(|(_, (since, _))| *since)
                .map(|(name, _)| name.clone())
            else {
                break;
            };
            if let Some((_, poster)) = stand_ins.remove(&oldest) {
                bytes -= poster.capacity();
            }
        }
        stand_ins.insert(name.to_owned(), (now, Arc::new(content)));
    }

    /// The primary profile of the key at the server, when it was read less than
    /// [`PROFILE_TIME`] ago for the same server and key.
    pub fn profile(&self, server: &str, now: Instant) -> Option<String> {
        let profile = self.profile.lock().unwrap_or_else(PoisonError::into_inner);
        profile
            .as_ref()
            .filter(|(of, since, _)| {
                of == server && now.saturating_duration_since(*since) < PROFILE_TIME
            })
            .map(|(_, _, id)| id.clone())
    }

    /// For cached artwork only. Never use an expired profile to ask for new data.
    pub fn last_profile(&self, server: &str) -> Option<String> {
        self.profile
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
            .filter(|(of, _, _)| of == server)
            .map(|(_, _, id)| id.clone())
    }

    /// A refusal invalidates the fallback too.
    pub fn forget_profile(&self, server: &str) {
        let mut profile = self.profile.lock().unwrap_or_else(PoisonError::into_inner);
        if profile.as_ref().is_some_and(|(of, _, _)| of == server) {
            *profile = None;
        }
    }

    /// Remembers the primary profile of the key at the server. `server` names the server
    /// and the key together.
    pub fn keep_profile(&self, server: &str, id: &str, now: Instant) {
        let mut profile = self.profile.lock().unwrap_or_else(PoisonError::into_inner);
        *profile = Some((server.to_owned(), now, id.to_owned()));
    }

    /// The viewers of live TV at the server, when they were read less than
    /// [`VIEWERS_TIME`] ago for the same server and key.
    pub fn viewers(&self, server: &str, now: Instant) -> Option<Arc<Vec<Value>>> {
        self.viewers
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
            .filter(|(of, since, _)| {
                of == server && now.saturating_duration_since(*since) < VIEWERS_TIME
            })
            .map(|(_, _, viewers)| Arc::clone(viewers))
    }

    /// Remembers the viewers of live TV at the server.
    pub fn keep_viewers(&self, server: &str, viewers: Vec<Value>, now: Instant) -> Arc<Vec<Value>> {
        let viewers = Arc::new(viewers);
        *self.viewers.lock().unwrap_or_else(PoisonError::into_inner) =
            Some((server.to_owned(), now, Arc::clone(&viewers)));
        viewers
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::{
        MAX_POSTER_BYTES, MOST_STAND_INS, PROFILE_TIME, STAND_IN_TIME, SiloMemo, VIEWERS_TIME,
    };

    #[test]
    fn a_stand_in_is_remembered_for_an_hour() {
        let memo = SiloMemo::default();
        let start = Instant::now();
        memo.keep_stand_in("silo-a", b"poster".to_vec(), start);

        assert_eq!(
            memo.stand_in("silo-a", start + Duration::from_mins(59))
                .as_deref(),
            Some(&b"poster".to_vec())
        );
        assert_eq!(memo.stand_in("silo-a", start + STAND_IN_TIME), None);
        assert_eq!(memo.stand_in("silo-b", start), None);
    }

    #[test]
    fn viewers_are_remembered_shortly_for_their_server_and_key_only() {
        let memo = SiloMemo::default();
        let start = Instant::now();
        memo.keep_viewers("https://silo\nkey", vec![serde_json::json!({})], start);

        assert!(memo.viewers("https://silo\nkey", start).is_some());
        assert!(memo.viewers("https://silo\nother", start).is_none());
        assert!(
            memo.viewers("https://silo\nkey", start + VIEWERS_TIME)
                .is_none()
        );
    }

    #[test]
    fn a_full_memory_lets_the_oldest_stand_in_go() {
        let memo = SiloMemo::default();
        let start = Instant::now();
        for number in 0..MOST_STAND_INS {
            let since = start + Duration::from_secs(u64::try_from(number).expect("small"));
            memo.keep_stand_in(&format!("silo-{number}"), vec![1], since);
        }
        let later = start + Duration::from_secs(1000);
        memo.keep_stand_in("silo-new", vec![2], later);

        assert_eq!(memo.stand_in("silo-0", later), None);
        assert!(memo.stand_in("silo-1", later).is_some());
        assert!(memo.stand_in("silo-new", later).is_some());
    }

    #[test]
    fn the_byte_budget_counts_replacements_and_evicts_as_many_posters_as_needed() {
        let memo = SiloMemo::default();
        let start = Instant::now();
        let later = start + Duration::from_secs(1);
        let quarter = MAX_POSTER_BYTES / 4;
        memo.keep_stand_in("a", Vec::with_capacity(quarter), start);
        memo.keep_stand_in("b", Vec::with_capacity(quarter), start);
        memo.keep_stand_in("c", Vec::with_capacity(quarter), later);
        memo.keep_stand_in("c", Vec::with_capacity(2 * quarter), later);
        assert!(memo.stand_in("a", later).is_some());
        assert!(memo.stand_in("b", later).is_some());

        memo.keep_stand_in("d", Vec::with_capacity(2 * quarter), later);
        assert!(memo.stand_in("a", later).is_none());
        assert!(memo.stand_in("b", later).is_none());
        assert!(memo.stand_in("c", later).is_some());
        assert!(memo.stand_in("d", later).is_some());
        memo.keep_stand_in("too-big", Vec::with_capacity(MAX_POSTER_BYTES + 1), later);
        assert!(memo.stand_in("too-big", later).is_none());
        assert!(memo.stand_in("d", later).is_some());
    }

    #[test]
    fn the_profile_is_remembered_for_its_server_and_key_only() {
        let memo = SiloMemo::default();
        let start = Instant::now();
        memo.keep_profile("https://silo\nkey", "3", start);

        assert_eq!(
            memo.profile("https://silo\nkey", start).as_deref(),
            Some("3")
        );
        assert_eq!(memo.profile("https://silo\nother", start), None);
        assert_eq!(memo.last_profile("https://silo\nother"), None);
        assert_eq!(memo.last_profile("https://silo\nkey").as_deref(), Some("3"));
        memo.forget_profile("https://silo\nother");
        assert_eq!(
            memo.profile("https://silo\nkey", start + PROFILE_TIME),
            None
        );
        memo.forget_profile("https://silo\nkey");
        assert_eq!(memo.last_profile("https://silo\nkey"), None);
    }
}
