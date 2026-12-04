//! Shelfmark: the downloads and the book requests of a Shelfmark install. PHP Organizr has
//! no such item (D-227).
//!
//! Shelfmark shows its activity only to its admin key, `SHELFMARK_API_KEY`, sent in the
//! header `X-Api-Key`. Its read-only key reaches only `/api/stats`. With `AUTH_METHOD=none`
//! Shelfmark needs no key, so an empty key sends no header. Organizr only reads: it sends
//! one `GET /api/activity/snapshot`.
//!
//! The answer to the browser holds only what the item shows. User names, notes and file
//! paths stay on the server, and an address in a status message becomes `[link]`. The key
//! and the address of the install never appear in an error.

use std::fmt;
use std::time::Duration;

use serde::Serialize;
use serde_json::Value;

use crate::http::{Outbound, without_address};

/// How long Shelfmark has to answer when the settings name no time.
const TIME_LIMIT: Duration = Duration::from_secs(15);

/// An install of Shelfmark with the key to read its activity.
pub struct Install<'a> {
    /// The address, complete.
    pub url: &'a str,
    /// The admin key. Empty for a Shelfmark without authentication.
    pub key: &'a str,
    /// How long Shelfmark has to answer.
    pub timeout: Option<Duration>,
    /// Whether the certificate of the install is left unchecked.
    pub never_check_certificate: bool,
}

/// Why Shelfmark gave no answer. The texts name no address and no key.
#[derive(Debug, PartialEq, Eq)]
pub enum Failure {
    /// The install cannot be reached. Holds the error without the address.
    Unreachable(String),
    /// The install answered with a status that is no success.
    Status(u16),
    /// The answer is no snapshot of Shelfmark.
    NotShelfmark,
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreachable(error) => write!(f, "Could not reach Shelfmark: {error}"),
            Self::Status(401) => f.write_str(
                "Shelfmark answered HTTP 401: the API key is wrong or missing. Use the admin key (SHELFMARK_API_KEY); the read-only key cannot see the activity",
            ),
            Self::Status(403) => f.write_str(
                "Shelfmark answered HTTP 403: Shelfmark has no admin user yet, or the key may not see the activity",
            ),
            Self::Status(code) => write!(f, "Shelfmark answered HTTP {code}"),
            Self::NotShelfmark => f.write_str("The address does not answer as Shelfmark"),
        }
    }
}

impl Install<'_> {
    /// The activity of the install: its downloads and its requests, as the item shows them.
    pub async fn activity(&self, http: &Outbound) -> Result<Activity, Failure> {
        Ok(activity_of(&self.snapshot(http).await?))
    }

    /// The snapshot of the activity, as Shelfmark sent it.
    pub async fn snapshot(&self, http: &Outbound) -> Result<Value, Failure> {
        let url = format!(
            "{}/api/activity/snapshot",
            self.url.trim().trim_end_matches('/')
        );
        let mut request = http
            .keyed_client(&url, self.never_check_certificate)
            .get(&url)
            .timeout(self.timeout.unwrap_or(TIME_LIMIT));
        let key = self.key.trim();
        if !key.is_empty() {
            request = request.header("X-Api-Key", key);
        }
        let response = request
            .send()
            .await
            .map_err(|error| Failure::Unreachable(without_address(error)))?;
        let status = response.status().as_u16();
        if !(200..300).contains(&status) {
            return Err(Failure::Status(status));
        }
        let body: Value = response.json().await.map_err(|_| Failure::NotShelfmark)?;
        if body.get("status").is_some_and(Value::is_object) {
            Ok(body)
        } else {
            Err(Failure::NotShelfmark)
        }
    }
}

/// A download, with the fields that the item shows.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Download {
    pub title: String,
    /// The status message, or the status in words.
    pub status: String,
    /// The status as Shelfmark names it, such as `downloading`, `complete` or `error`. It
    /// gives the color of the bar.
    pub state: String,
    /// The size in words, such as "12.3 MB", or empty.
    pub size: String,
    /// The name of the source, such as "Anna's Archive", or empty.
    pub source: String,
    /// How far the download is, from 0 to 100.
    pub progress: u8,
    /// When the download was added, in seconds since 1970, for the order.
    #[serde(skip)]
    added: f64,
}

/// A book request, with the fields that the item shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Request {
    pub title: String,
    pub author: String,
    /// The status as Shelfmark names it, such as `pending` or `rejected`.
    pub status: String,
    /// `ebook` or `audiobook`.
    #[serde(rename = "type")]
    pub kind: String,
}

/// What the item shows of the activity.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Activity {
    /// The downloads, the newest first.
    pub downloads: Vec<Download>,
    pub requests: Vec<Request>,
    /// The number on the item: the downloads that are neither complete nor canceled, or,
    /// when there are none, the requests that wait for a decision.
    pub badge: usize,
}

/// A text field of a JSON object, trimmed, or empty.
fn text(object: &Value, name: &str) -> String {
    object
        .get(name)
        .and_then(Value::as_str)
        .map_or_default(str::trim)
        .to_owned()
}

/// A text with every address in it replaced by `[link]`: each run of characters without
/// white space that holds `://` with something after it. The white space stays.
pub fn without_links(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut word = String::new();
    let flush = |word: &mut String, out: &mut String| {
        let is_link = word
            .match_indices("://")
            .any(|(at, _)| word.len() > at + "://".len());
        if is_link {
            out.push_str("[link]");
        } else {
            out.push_str(word);
        }
        word.clear();
    };
    for character in text.chars() {
        if character.is_whitespace() {
            flush(&mut word, &mut out);
            out.push(character);
        } else {
            word.push(character);
        }
    }
    flush(&mut word, &mut out);
    out
}

/// A text with its first letter in upper case: `downloading` becomes "Downloading".
fn capitalized(text: &str) -> String {
    let mut characters = text.chars();
    characters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(characters).collect()
    })
}

/// A number of bytes in words, in steps of 1000, with one digit after the point.
fn size_text(bytes: f64) -> String {
    const UNITS: [&str; 6] = ["kB", "MB", "GB", "TB", "PB", "EB"];
    if bytes.abs() < 1000.0 {
        return format!("{bytes} B");
    }
    let mut size = bytes;
    let mut unit = "B";
    for next in UNITS {
        if size.abs() < 1000.0 {
            break;
        }
        size /= 1000.0;
        unit = next;
    }
    format!("{size:.1} {unit}")
}

/// The size of a task: a number of bytes in words, or the text that Shelfmark sent.
fn size_of(task: &Value) -> String {
    match task.get("size") {
        Some(Value::Number(number)) => number
            .as_f64()
            .filter(|bytes| bytes.is_finite() && *bytes >= 0.0)
            .map_or_default(size_text),
        Some(Value::String(size)) => size.trim().to_owned(),
        _ => String::new(),
    }
}

/// A number of a task, also when Shelfmark sent it as text.
fn number(task: &Value, name: &str) -> Option<f64> {
    match task.get(name)? {
        Value::Number(number) => number.as_f64(),
        Value::String(text) => text.trim().parse().ok(),
        _ => None,
    }
    .filter(|number: &f64| number.is_finite())
}

/// A download of a bucket. A row of the history has no status and no progress; the bucket
/// gives them.
fn download_of(bucket: &str, task: &Value) -> Download {
    let state = Some(text(task, "status").to_lowercase())
        .filter(|status| !status.is_empty())
        .unwrap_or_else(|| bucket.to_owned());
    let message = without_links(&text(task, "status_message"));
    let status = match (message.trim().is_empty(), state.as_str()) {
        (false, _) => message,
        // Shelfmark's name of the bucket is British; the item writes American English.
        (true, "cancelled") => "Canceled".to_owned(),
        (true, _) => capitalized(&state),
    };
    let progress = if state == "complete" {
        100.0
    } else {
        number(task, "progress").unwrap_or(0.0)
    };
    // The clamp keeps the number between 0 and 100, so it fits a byte.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the number is clamped to 0-100 and rounded down first"
    )]
    let progress = progress.clamp(0.0, 100.0).floor() as u8;
    Download {
        title: text(task, "title"),
        status,
        state,
        size: size_of(task),
        source: text(task, "source_display_name"),
        progress,
        added: number(task, "added_time").unwrap_or(0.0),
    }
}

/// The tasks of a bucket: a map from the id to a task, or a list of tasks.
fn tasks_of(bucket: &Value) -> Vec<&Value> {
    match bucket {
        Value::Object(tasks) => tasks.values().filter(|task| task.is_object()).collect(),
        Value::Array(tasks) => tasks.iter().filter(|task| task.is_object()).collect(),
        _ => Vec::new(),
    }
}

/// What the item shows of a snapshot of Shelfmark.
pub fn activity_of(snapshot: &Value) -> Activity {
    let mut downloads: Vec<Download> = snapshot
        .get("status")
        .and_then(Value::as_object)
        .map_or_default(|buckets| {
            buckets
                .iter()
                .flat_map(|(bucket, tasks)| {
                    let bucket = bucket.to_lowercase();
                    tasks_of(tasks)
                        .into_iter()
                        .map(move |task| download_of(&bucket, task))
                })
                .collect()
        });
    // The newest first. A download without a time stands last.
    downloads.sort_by(|one, other| other.added.total_cmp(&one.added));

    let requests: Vec<Request> = snapshot
        .get("requests")
        .and_then(Value::as_array)
        .map_or_default(|requests| {
            requests
                .iter()
                .filter(|request| request.is_object())
                .map(|request| {
                    let book = request.get("book_data").unwrap_or(&Value::Null);
                    Request {
                        title: text(book, "title"),
                        author: text(book, "author"),
                        status: text(request, "status").to_lowercase(),
                        kind: text(request, "content_type").to_lowercase(),
                    }
                })
                .collect()
        });

    let active = downloads
        .iter()
        .filter(|download| !matches!(download.state.as_str(), "complete" | "cancelled"))
        .count();
    let badge = if active > 0 {
        active
    } else {
        requests
            .iter()
            .filter(|request| request.status == "pending")
            .count()
    };
    Activity {
        downloads,
        requests,
        badge,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{Failure, activity_of, size_text, without_links};

    #[test]
    fn addresses_in_a_message_become_links() {
        assert_eq!(
            without_links("Fetching https://mirror.example/file?id=4 now"),
            "Fetching [link] now"
        );
        assert_eq!(
            without_links("see(http://a.b/c) and ftp://x"),
            "[link] and [link]"
        );
        assert_eq!(without_links("no address://"), "no address://");
        assert_eq!(without_links("  two\tspaces  "), "  two\tspaces  ");
        assert_eq!(without_links(""), "");
    }

    #[test]
    fn sizes_are_in_steps_of_1000() {
        assert_eq!(size_text(999.0), "999 B");
        assert_eq!(size_text(1500.0), "1.5 kB");
        assert_eq!(size_text(12_345_678.0), "12.3 MB");
    }

    #[test]
    fn snapshot_gives_the_shown_fields_only() {
        let snapshot = json!({
            "status": {
                "downloading": {
                    "a1": {
                        "title": "Dune", "status": "downloading",
                        "status_message": "Downloading from https://files.example/dune.epub",
                        "size": 2_400_000, "source_display_name": "Anna's Archive",
                        "progress": 42.9, "added_time": 300.0,
                        "username": "robin", "download_path": "/books/dune.epub",
                    },
                },
                "complete": [
                    {"title": "Emma", "size": "1.1 MB", "added_time": 100},
                ],
                "error": {
                    "c3": {"title": "Ulysses", "status_message": "No source found", "added_time": 200},
                },
                "cancelled": {"d4": {"title": "Persuasion", "progress": 150}},
            },
            "requests": [
                {"book_data": {"title": "Middlemarch", "author": "George Eliot"},
                 "status": "pending", "content_type": "ebook", "note": "please", "username": "uma"},
                {"book_data": {"title": "Beloved", "author": "Toni Morrison"},
                 "status": "rejected", "content_type": "audiobook"},
            ],
            "dismissed": [{"id": "z"}],
        });
        let activity = activity_of(&snapshot);
        let shown = serde_json::to_value(&activity).expect("the activity is JSON");
        assert_eq!(
            shown,
            json!({
                "downloads": [
                    {"title": "Dune", "status": "Downloading from [link]", "state": "downloading",
                     "size": "2.4 MB", "source": "Anna's Archive", "progress": 42},
                    {"title": "Ulysses", "status": "No source found", "state": "error",
                     "size": "", "source": "", "progress": 0},
                    {"title": "Emma", "status": "Complete", "state": "complete",
                     "size": "1.1 MB", "source": "", "progress": 100},
                    {"title": "Persuasion", "status": "Canceled", "state": "cancelled",
                     "size": "", "source": "", "progress": 100},
                ],
                "requests": [
                    {"title": "Middlemarch", "author": "George Eliot", "status": "pending", "type": "ebook"},
                    {"title": "Beloved", "author": "Toni Morrison", "status": "rejected", "type": "audiobook"},
                ],
                "badge": 2,
            })
        );
    }

    #[test]
    fn badge_counts_pending_requests_when_nothing_downloads() {
        let snapshot = json!({
            "status": {"complete": {"a": {"title": "Emma"}}, "cancelled": {"b": {"title": "X"}}},
            "requests": [
                {"book_data": {"title": "A"}, "status": "pending"},
                {"book_data": {"title": "B"}, "status": "PENDING"},
                {"book_data": {"title": "C"}, "status": "fulfilled"},
            ],
        });
        assert_eq!(activity_of(&snapshot).badge, 2);
        assert_eq!(activity_of(&json!({"status": {}})).badge, 0);
    }

    #[test]
    fn failures_name_no_address() {
        assert_eq!(
            Failure::Status(500).to_string(),
            "Shelfmark answered HTTP 500"
        );
        assert!(Failure::Status(401).to_string().contains("admin key"));
        assert_eq!(
            Failure::Unreachable("the server refused the connection".to_owned()).to_string(),
            "Could not reach Shelfmark: the server refused the connection"
        );
    }
}
