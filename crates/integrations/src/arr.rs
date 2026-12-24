//! Sonarr, Radarr and Lidarr: their calendars and their download queues.
//!
//! The three applications share one API. Sonarr and Radarr have version 3 of it, and
//! Lidarr has version 1. The functions that format a calendar give the events in the
//! form of the PHP application, which the calendar of the homepage reads.

use std::time::Duration;

use jiff::Timestamp;
use jiff::civil::Date;
use jiff::tz::TimeZone;
use serde_json::{Map, Value, json};

use crate::http::{Outbound, body_within};

/// The picture of an event that has none.
pub const NO_PICTURE: &str = "/plugins/images/homepage/no-np.png";

/// The most characters of a text of an application that an error holds.
const SHOWN: usize = 300;

/// The most bytes of a refusal that are read.
const REFUSAL_LIMIT: usize = 64 * 1024;

/// One of the three applications.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Series.
    Sonarr,
    /// Films.
    Radarr,
    /// Music.
    Lidarr,
}

impl Kind {
    const fn api(self) -> &'static str {
        match self {
            Self::Sonarr | Self::Radarr => "v3",
            Self::Lidarr => "v1",
        }
    }
}

/// Why an application gave no usable answer.
#[derive(Debug, thiserror::Error)]
pub enum ArrError {
    /// The application cannot be reached, or it did not answer in time.
    #[error("the application cannot be reached: {0}")]
    Unreachable(#[source] reqwest::Error),
    /// The application answered with a status that is no success.
    #[error("the application answered with the status {0}")]
    Status(u16),
    /// The answer is not JSON.
    #[error("the answer cannot be read: {0}")]
    Unreadable(#[source] reqwest::Error),
    /// The application refused what was sent to it. The text is the one that the
    /// application gives, or empty when it gives none.
    #[error("the application refused the request with the status {0}: {1}")]
    Refused(u16, String),
}

/// Why an application refused a request: the first message of its list of errors,
/// else its single message, else nothing.
fn refusal(body: &[u8]) -> String {
    let body: Value = serde_json::from_slice(body).unwrap_or(Value::Null);
    let message = match &body {
        Value::Array(errors) => errors
            .first()
            .map_or("", |error| text(&error["errorMessage"])),
        other => text(&other["message"]),
    };
    message.chars().take(SHOWN).collect()
}

/// A film that Radarr recommends.
#[derive(Debug, Clone, PartialEq)]
pub struct Recommendation {
    /// The id of the film at The Movie Database.
    pub tmdb_id: u64,
    /// The title.
    pub title: String,
    /// The year of the film, or 0 without one.
    pub year: i64,
    /// The length in minutes, or 0 without one.
    pub runtime: i64,
    /// The rating, as the calendar shows it, or 0 without one.
    pub rating: f64,
    /// The genres.
    pub genres: Vec<String>,
    /// What the film is about.
    pub overview: String,
    /// The address of the poster on the internet.
    pub poster: Option<String>,
}

impl Recommendation {
    /// The film of an entry of Radarr's list. An entry without an id is no film. The
    /// poster is the one of the pictures of the entry, else the one that the entry
    /// names itself.
    fn of(entry: &Value) -> Option<Self> {
        let tmdb_id = entry["tmdbId"].as_u64().filter(|id| *id > 0)?;
        let poster = entry["images"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|image| text(&image["coverType"]) == "poster")
            .map(|image| text(&image["remoteUrl"]))
            .chain([text(&entry["remotePoster"])])
            .find(|address| !address.is_empty())
            .map(str::to_owned);
        Some(Self {
            tmdb_id,
            title: text(&entry["title"]).to_owned(),
            year: entry["year"].as_i64().unwrap_or(0),
            runtime: entry["runtime"].as_i64().unwrap_or(0),
            rating: radarr_rating(&entry["ratings"]).as_f64().unwrap_or(0.0),
            genres: entry["genres"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|genre| genre.as_str().map(str::to_owned))
                .collect(),
            overview: text(&entry["overview"]).to_owned(),
            poster,
        })
    }
}

/// One install of an application, and how it is asked.
#[derive(Debug, Clone, Copy)]
pub struct Install<'a> {
    /// Which application.
    pub kind: Kind,
    /// The address, complete.
    pub url: &'a str,
    /// The API key.
    pub key: &'a str,
    /// How long the install has to answer. Without a limit, 30 seconds.
    pub timeout: Option<Duration>,
    /// Whether the certificate of the install is left unchecked.
    pub never_check_certificate: bool,
}

impl Install<'_> {
    /// The address of a path of the API.
    fn address(&self, path: &str) -> String {
        format!(
            "{}/api/{}/{path}",
            self.url.trim_end_matches('/'),
            self.kind.api()
        )
    }

    async fn get(
        &self,
        http: &Outbound,
        path: &str,
        query: &[(&str, &str)],
    ) -> Result<Value, ArrError> {
        let url = self.address(path);
        let response = http
            .keyed_client(&url, self.never_check_certificate)
            .get(&url)
            .query(query)
            .header("X-Api-Key", self.key)
            .timeout(self.timeout.unwrap_or(Duration::from_secs(30)))
            .send()
            .await
            .map_err(ArrError::Unreachable)?;
        if !response.status().is_success() {
            return Err(ArrError::Status(response.status().as_u16()));
        }
        response.json().await.map_err(ArrError::Unreadable)
    }

    /// Sends JSON to the application. An answer that is no success is a refusal,
    /// with the reason that the application gives.
    ///
    /// The client follows no redirect, so a redirect is a refusal too. A client that
    /// follows one asks the new address with GET and without the body, and the list
    /// that the application then answers with would look like a success.
    async fn post(&self, http: &Outbound, path: &str, body: &Value) -> Result<(), ArrError> {
        let url = self.address(path);
        let response = http
            .direct_client(&url, self.never_check_certificate)
            .post(&url)
            .header("X-Api-Key", self.key)
            .json(body)
            .timeout(self.timeout.unwrap_or(Duration::from_secs(30)))
            .send()
            .await
            .map_err(ArrError::Unreachable)?;
        let status = response.status();
        if status.is_success() {
            return Ok(());
        }
        let reason = body_within(response, REFUSAL_LIMIT)
            .await
            .ok()
            .flatten()
            .map_or_else(String::new, |body| refusal(&body));
        Err(ArrError::Refused(status.as_u16(), reason))
    }

    /// The films that Radarr recommends, in its order, without the films that it has
    /// and the ones that are excluded from its lists.
    pub async fn recommendations(&self, http: &Outbound) -> Result<Vec<Recommendation>, ArrError> {
        let query = [("includeRecommendations", "true")];
        let entries = self.get(http, "importlist/movie", &query).await?;
        Ok(entries
            .as_array()
            .into_iter()
            .flatten()
            .filter(|entry| {
                is_true(&entry["isRecommendation"])
                    && !is_true(&entry["isExisting"])
                    && !is_true(&entry["isExcluded"])
            })
            .filter_map(Recommendation::of)
            .collect())
    }

    /// What Radarr knows about the film of an id of The Movie Database, in the form
    /// that it takes back to add the film.
    pub async fn lookup_tmdb(&self, http: &Outbound, tmdb_id: u64) -> Result<Value, ArrError> {
        let id = tmdb_id.to_string();
        self.get(http, "movie/lookup/tmdb", &[("tmdbId", &id)])
            .await
    }

    /// The paths of the folders that the application stores its media in.
    pub async fn root_folders(&self, http: &Outbound) -> Result<Vec<String>, ArrError> {
        let folders = self.get(http, "rootfolder", &[]).await?;
        Ok(folders
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|folder| folder["path"].as_str().map(str::to_owned))
            .collect())
    }

    /// The quality profiles: the id and the name of each.
    pub async fn quality_profiles(&self, http: &Outbound) -> Result<Vec<(u64, String)>, ArrError> {
        let profiles = self.get(http, "qualityprofile", &[]).await?;
        Ok(profiles
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|profile| {
                Some((profile["id"].as_u64()?, text(&profile["name"]).to_owned()))
            })
            .collect())
    }

    /// Adds a film to Radarr. `movie` is the film as [`Self::lookup_tmdb`] gives it,
    /// with the choices of the add.
    pub async fn add_movie(&self, http: &Outbound, movie: Value) -> Result<(), ArrError> {
        self.post(http, "movie", &movie).await
    }

    /// Excludes a film from the lists of Radarr, so Radarr recommends it no more.
    pub async fn add_exclusion(
        &self,
        http: &Outbound,
        tmdb_id: u64,
        title: &str,
        year: i64,
    ) -> Result<(), ArrError> {
        let exclusion = json!({"tmdbId": tmdb_id, "movieTitle": title, "movieYear": year});
        self.post(http, "exclusions", &exclusion).await
    }

    /// The entries of the calendar from `start` to `end`, which are dates such as
    /// `2026-11-01`.
    pub async fn calendar(
        &self,
        http: &Outbound,
        start: &str,
        end: &str,
        unmonitored: bool,
    ) -> Result<Vec<Value>, ArrError> {
        let mut query = vec![("start", start), ("end", end)];
        if unmonitored {
            query.push(("unmonitored", "true"));
        }
        match self.kind {
            Kind::Sonarr => query.push(("includeSeries", "true")),
            Kind::Lidarr => query.push(("includeArtist", "true")),
            Kind::Radarr => {}
        }
        match self.get(http, "calendar", &query).await? {
            Value::Array(entries) => Ok(entries),
            _ => Ok(Vec::new()),
        }
    }

    /// The downloads in the queue.
    pub async fn queue(&self, http: &Outbound) -> Result<Vec<Value>, ArrError> {
        let mut query = vec![("includeUnknownSeriesItems", "false"), ("pageSize", "1000")];
        if self.kind == Kind::Sonarr {
            query.push(("includeSeries", "true"));
            query.push(("includeEpisode", "true"));
        }
        match self.get(http, "queue", &query).await? {
            Value::Object(mut page) => match page.remove("records") {
                Some(Value::Array(records)) => Ok(records),
                _ => Ok(Vec::new()),
            },
            Value::Array(records) => Ok(records),
            _ => Ok(Vec::new()),
        }
    }
}

/// What the events of one application share: the settings of its links.
#[derive(Debug, Clone, Copy)]
pub struct Links<'a> {
    /// The address that a link of an event starts with: the "calendar link" setting,
    /// or else the first address of the application.
    pub base: &'a str,
    /// The `...FrameTarget` setting.
    pub frame: &'a str,
    /// The `...Icon` setting.
    pub show_link: bool,
}

/// A picture that the server must fetch and keep, because the browser cannot load it
/// from the application without the API key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    /// The name of the file in the picture cache, without its ending.
    pub name: String,
    /// Where the picture comes from: an address, or a path of the application.
    pub source: String,
}

/// The events of a calendar, and the pictures that they need from the cache.
#[derive(Debug, Default, PartialEq)]
pub struct Events {
    /// The events, in the form of the PHP application.
    pub events: Vec<Value>,
    /// The pictures to fetch.
    pub pictures: Vec<Picture>,
}

/// A time of an answer as a moment, as PHP's `strtotime` reads it. A text that is no
/// time is the start of 1970, as in PHP.
fn moment(value: &Value) -> Timestamp {
    let text = value.as_str().unwrap_or_default();
    text.parse::<Timestamp>()
        .or_else(|_| {
            // A date without a time is the start of that day.
            format!("{text}T00:00:00Z").parse::<Timestamp>()
        })
        .unwrap_or(Timestamp::UNIX_EPOCH)
}

/// The day of a release that Radarr or Lidarr sends as midnight UTC, such as
/// `2026-12-16T00:00:00Z`: the date as written, in every time zone. A text that has no
/// date is read as [`moment`] reads it.
fn release_day(value: &Value, zone: &TimeZone) -> Date {
    value
        .as_str()
        .and_then(|text| text.get(..10))
        .and_then(|day| day.parse::<Date>().ok())
        .unwrap_or_else(|| moment(value).to_zoned_datetime(zone.clone()).date())
}

/// Whether PHP takes the value for true in a loose comparison with `"1"`.
fn is_true(value: &Value) -> bool {
    match value {
        Value::Bool(on) => *on,
        Value::Number(number) => number.as_f64() == Some(1.0),
        Value::String(text) => text == "1",
        _ => false,
    }
}

fn text(value: &Value) -> &str {
    value.as_str().unwrap_or_default()
}

/// A number or a text as PHP writes it into a text.
fn written(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Number(number) => number.to_string(),
        _ => String::new(),
    }
}

fn two_digits(value: &Value) -> String {
    format!("{:02}", value.as_i64().unwrap_or(0))
}

/// The link of an event: the base, a path and the id, in lower case.
fn link(base: &str, part: &str, id: &str) -> String {
    if base.is_empty() {
        return String::new();
    }
    format!("{base}/{part}/{id}")
        .replace(&format!("//{part}/"), &format!("/{part}/"))
        .to_lowercase()
}

/// The name of a series as Sonarr writes it into the address of its page.
fn series_slug(name: &str) -> String {
    let mut slug = String::new();
    let mut in_space = false;
    for character in name.chars() {
        if character.is_whitespace() {
            if !in_space {
                slug.push('-');
            }
            in_space = true;
        } else {
            in_space = false;
            slug.push(character);
        }
    }
    slug.replace('&', "and")
        .chars()
        .filter(|character| {
            character.is_ascii_alphanumeric() || *character == ' ' || *character == '-'
        })
        .collect()
}

/// What the file of an episode or a film says about itself, or `"unknown"` without a
/// file.
fn of_file(has_file: bool, value: Option<&Value>) -> Value {
    if has_file {
        value.cloned().unwrap_or(Value::Null)
    } else {
        json!("unknown")
    }
}

/// The events of a Sonarr calendar. `number` is the place of the install in the
/// settings, from 0.
pub fn sonarr_events(entries: &[Value], number: usize, links: Links<'_>, now: Timestamp) -> Events {
    let mut out = Events::default();
    for (index, child) in entries.iter().enumerate() {
        let series = &child["series"];
        let name = text(&series["title"]);
        let id = written(&series["tvdbId"]);
        let aired = moment(&child["airDateUtc"]);
        let not_aired = now < aired;
        let has_file = is_true(&child["hasFile"]);
        let is_first = is_true(&child["episodeNumber"]);

        // An episode that is not the first of its season starts one second later, so
        // the first one stands above it in the calendar.
        let start = if is_first {
            child["airDateUtc"].clone()
        } else {
            let later = aired.checked_add(Duration::from_secs(1)).unwrap_or(aired);
            json!(later.strftime("%Y-%m-%dT%H:%M:%SZ").to_string())
        };
        let state = if has_file {
            "text-success"
        } else if not_aired && is_first {
            "text-primary animated flash"
        } else if not_aired && !is_true(&child["monitored"]) {
            "text-dark"
        } else if not_aired {
            "text-info"
        } else {
            "text-danger"
        };

        // The last fan art counts, and its address on the internet before its path
        // in Sonarr.
        let mut source = None;
        for image in series["images"].as_array().into_iter().flatten() {
            if text(&image["coverType"]) != "fanart" {
                continue;
            }
            for field in ["url", "remoteUrl"] {
                if !text(&image[field]).is_empty() {
                    source = Some(text(&image[field]).to_owned());
                }
            }
        }
        let picture = match source {
            Some(source) if !id.is_empty() => {
                let name = format!("tv-{id}");
                let path = format!("data/cache/{name}.jpg");
                out.pictures.push(Picture { name, source });
                path
            }
            _ => NO_PICTURE.to_owned(),
        };

        let file = &child["episodeFile"];
        let (ratings, quality) = (&series["ratings"], &file["quality"]);
        let media = file.get("mediaInfo");
        let has_media = has_file && media.is_some();
        let season_count = series["seasons"].as_array().map_or(0, Vec::len);
        let details = json!({
            "seasonCount": season_count,
            "status": series["status"],
            "topTitle": name,
            "bottomTitle": format!(
                "S{}E{} - {}",
                two_digits(&child["seasonNumber"]),
                two_digits(&child["episodeNumber"]),
                text(&child["title"])
            ),
            "overview": child.get("overview").filter(|value| !value.is_null()).cloned().unwrap_or_else(|| json!("")),
            "runtime": series["runtime"],
            "image": picture,
            "ratings": ratings["value"],
            "videoQuality": quality["quality"].get("name").filter(|_| has_file).cloned().unwrap_or_else(|| json!("unknown")),
            "audioChannels": of_file(has_media, media.and_then(|media| media.get("audioChannels"))),
            "audioCodec": of_file(has_media, media.and_then(|media| media.get("audioCodec"))),
            "videoCodec": of_file(has_media, media.and_then(|media| media.get("videoCodec"))),
            "size": file.get("size").filter(|_| has_file).cloned().unwrap_or_else(|| json!("unknown")),
            "genres": series["genres"],
            "href": link(links.base, "series", &series_slug(name)),
            "icon": "/plugins/images/tabs/sonarr.png",
            "frame": links.frame,
            "showLink": links.show_link,
        });
        out.events.push(json!({
            "id": format!("Sonarr-{number}-{}", index + 1),
            "title": name,
            "start": start,
            "className": format!("inline-popups bg-calendar calendar-item tvID--{id}"),
            "imagetype": format!("tv {state}"),
            "imagetypeFilter": "tv",
            "downloadFilter": state,
            "bgColor": state.replace("text", "bg"),
            "details": details,
        }));
    }
    out
}

/// Which release dates of a film the calendar shows.
#[derive(Debug, Clone, Copy)]
pub struct Releases {
    /// The release on a disc.
    pub physical: bool,
    /// The release for download.
    pub digital: bool,
    /// The release in cinemas.
    pub cinema: bool,
}

/// The other titles of a film, with commas between them. Radarr names the list in
/// two ways.
fn joined_titles(child: &Value) -> String {
    ["alternativeTitles", "alternateTitles"]
        .iter()
        .find_map(|field| child[*field].as_array().filter(|titles| !titles.is_empty()))
        .map_or_else(String::new, |titles| {
            titles
                .iter()
                .map(|title| text(&title["title"]))
                .collect::<Vec<_>>()
                .join(", ")
        })
}

/// The picture of a film: the address of its fan art on the internet, or a file of
/// the picture cache when only Radarr has the picture.
fn radarr_picture(child: &Value, id: &str, pictures: &mut Vec<Picture>) -> String {
    let mut picture = NO_PICTURE.to_owned();
    let mut source = None;
    for image in child["images"].as_array().into_iter().flatten() {
        let kind = text(&image["coverType"]);
        if kind != "banner" && kind != "fanart" {
            continue;
        }
        let (remote, local) = (text(&image["remoteUrl"]), text(&image["url"]));
        if kind == "fanart" && !remote.is_empty() {
            remote.clone_into(&mut picture);
            source = None;
        } else if local.contains("://") {
            local.clone_into(&mut picture);
            source = None;
        } else {
            // A path in Radarr, which only the server can load.
            source = Some(local.to_owned());
        }
    }
    if let Some(source) = source.filter(|source| !source.is_empty() && !id.is_empty()) {
        let name = format!("movie-{id}");
        picture = format!("data/cache/{name}.jpg");
        pictures.push(Picture { name, source });
    }
    picture
}

/// A field of a film, or the given value when the film has none.
fn or_else(child: &Value, field: &str, default: Value) -> Value {
    child
        .get(field)
        .filter(|value| !value.is_null())
        .cloned()
        .unwrap_or(default)
}

/// The rating of a film: of The Movie Database, else of the Internet Movie Database,
/// else the single value of Radarr 3, else 0. Radarr 4 and later rate a film by each
/// source.
fn radarr_rating(ratings: &Value) -> Value {
    ["/tmdb/value", "/imdb/value", "/value"]
        .into_iter()
        .filter_map(|pointer| ratings.pointer(pointer))
        .find(|value| value.as_f64().is_some_and(|rating| rating > 0.0))
        .cloned()
        .unwrap_or_else(|| json!(0))
}

/// The `details` of the event of a film.
fn radarr_details(child: &Value, picture: &str, href: &str, links: Links<'_>) -> Value {
    let has_file = is_true(&child["hasFile"]);
    let file = &child["movieFile"];
    let media = &file["mediaInfo"];
    let quality = &file["quality"];
    json!({
        "topTitle": child["title"],
        "bottomTitle": joined_titles(child),
        "status": child["status"],
        "overview": child["overview"],
        "runtime": child["runtime"],
        "image": picture,
        "ratings": radarr_rating(&child["ratings"]),
        "videoQuality": of_file(has_file, quality["quality"].get("name")),
        "audioChannels": of_file(has_file, media.get("audioChannels")),
        "audioCodec": of_file(has_file, media.get("audioFormat")),
        "videoCodec": of_file(has_file, media.get("videoCodec")),
        "size": of_file(has_file, file.get("size")),
        "genres": child["genres"],
        "year": or_else(child, "year", json!("")),
        "studio": or_else(child, "studio", json!("")),
        "href": href,
        "icon": "/plugins/images/tabs/radarr.png",
        "frame": links.frame,
        "showLink": links.show_link,
    })
}

/// The events of a Radarr calendar: one for each release date of a film that the
/// settings show. Releases on the same day are one event.
pub fn radarr_events(
    entries: &[Value],
    number: usize,
    links: Links<'_>,
    releases: Releases,
    now: Timestamp,
    zone: &TimeZone,
) -> Events {
    let mut out = Events::default();
    let mut count = 0;
    let today = now.to_zoned_datetime(zone.clone()).date();
    for child in entries {
        let date = |field: &str| child.get(field).filter(|value| !value.is_null());
        let (physical, digital, cinema) = (
            date("physicalRelease"),
            date("digitalRelease"),
            date("inCinemas"),
        );
        let mut step = 0;
        while step < 3 {
            let mut kinds = Vec::new();
            let release = match (step, physical, digital, cinema) {
                (0, Some(release), _, _) if releases.physical => {
                    kinds.push("physical");
                    if digital == Some(release) {
                        kinds.push("digital");
                        step += 1;
                    }
                    if cinema == Some(release) {
                        kinds.push("cinema");
                        step += 2;
                    }
                    release
                }
                (1, _, Some(release), _) if releases.digital => {
                    kinds.push("digital");
                    if cinema == Some(release) {
                        kinds.push("cinema");
                        step += 1;
                    }
                    release
                }
                (2, _, _, Some(release)) if releases.cinema => {
                    kinds.push("cinema");
                    release
                }
                _ => {
                    step += 1;
                    continue;
                }
            };
            step += 1;
            count += 1;

            let id = written(&child["tmdbId"]);
            let day = release_day(release, zone);
            let has_file = is_true(&child["hasFile"]);
            let state = if has_file {
                "text-success"
            } else if today < day {
                "text-info"
            } else {
                "text-danger"
            };

            let picture = radarr_picture(child, &id, &mut out.pictures);
            let details = radarr_details(child, &picture, &link(links.base, "movie", &id), links);
            out.events.push(json!({
                "id": format!("Radarr-{number}-{count}"),
                "title": child["title"],
                "start": day.strftime("%Y-%m-%d").to_string(),
                "className": format!("inline-popups bg-calendar movieID--{id}"),
                "imagetype": format!("film {state}"),
                "imagetypeFilter": "film",
                "downloadFilter": state,
                "releaseType": kinds,
                "bgColor": state.replace("text", "bg"),
                "details": details,
            }));
        }
    }
    out
}

/// The picture of an album: its cover, else the last fanart of its artist, else none.
/// Lidarr 3 sends no pictures of the artist with the calendar.
fn lidarr_picture(album: &Value) -> String {
    let public = |image: &Value| {
        [text(&image["remoteUrl"]), text(&image["url"])]
            .into_iter()
            .find(|address| address.contains("://"))
            .map(|address| address.replace("http://", "https://"))
    };
    let images = |value: &Value| value.as_array().cloned().unwrap_or_default();
    let cover = images(&album["images"])
        .iter()
        .filter(|image| text(&image["coverType"]) == "cover")
        .find_map(public);
    cover
        .or_else(|| {
            images(album.pointer("/artist/images").unwrap_or(&Value::Null))
                .iter()
                .rev()
                .filter(|image| text(&image["coverType"]) == "fanart")
                .find_map(public)
        })
        .unwrap_or_else(|| NO_PICTURE.to_owned())
}

/// The events of a Lidarr calendar.
pub fn lidarr_events(
    entries: &[Value],
    number: usize,
    links: Links<'_>,
    now: Timestamp,
    zone: &TimeZone,
) -> Events {
    let mut out = Events::default();
    let today = now.to_zoned_datetime(zone.clone()).date();
    for (index, child) in entries.iter().enumerate() {
        let artist = &child["artist"];
        let day = release_day(&child["releaseDate"], zone);
        let not_released = today < day;
        let (ratings, statistics) = (&artist["ratings"], &child["statistics"]);
        let complete = match &statistics["percentOfTracks"] {
            Value::Number(percent) => percent.as_f64() == Some(100.0),
            Value::String(percent) => percent.parse::<f64>().ok() == Some(100.0),
            _ => false,
        };
        let state = if complete {
            "text-success"
        } else if not_released {
            "text-info"
        } else {
            "text-danger"
        };
        let picture = lidarr_picture(child);
        let details = json!({
            "seasonCount": "",
            "status": "",
            "topTitle": child["title"],
            "bottomTitle": artist["artistName"],
            "overview": artist.get("overview").filter(|value| !value.is_null()).cloned().unwrap_or_else(|| json!("")),
            "runtime": "",
            "image": picture,
            "ratings": ratings["value"],
            "videoQuality": "unknown",
            "audioChannels": "unknown",
            "audioCodec": "unknown",
            "videoCodec": "unknown",
            "size": "unknown",
            "genres": child["genres"],
            "href": link(links.base, "artist", text(&artist["foreignArtistId"])),
            "icon": "/plugins/images/tabs/lidarr.png",
            "frame": links.frame,
            "showLink": links.show_link,
        });
        let mut event = Map::new();
        for (key, value) in [
            ("id", json!(format!("Lidarr-{number}-{}", index + 1))),
            ("title", artist["artistName"].clone()),
            ("start", json!(day.strftime("%Y-%m-%d").to_string())),
            (
                "className",
                json!("inline-popups bg-calendar calendar-item musicID--"),
            ),
            ("imagetype", json!(format!("music {state}"))),
            ("imagetypeFilter", json!("music")),
            ("downloadFilter", json!(state)),
            ("bgColor", json!(state.replace("text", "bg"))),
            ("details", details),
            ("data", child.clone()),
        ] {
            event.insert(key.to_owned(), value);
        }
        out.events.push(Value::Object(event));
    }
    out
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{Recommendation, SHOWN, refusal};

    fn poster(entry: &serde_json::Value) -> Option<String> {
        Recommendation::of(entry).and_then(|film| film.poster)
    }

    #[test]
    fn poster_comes_from_the_pictures_first() {
        let entry = json!({
            "tmdbId": 603,
            "images": [
                {"coverType": "fanart", "remoteUrl": "https://art.example.net/fanart.jpg"},
                {"coverType": "poster", "remoteUrl": "https://art.example.net/poster.jpg"},
            ],
            "remotePoster": "https://art.example.net/other.jpg",
        });
        assert_eq!(
            poster(&entry).as_deref(),
            Some("https://art.example.net/poster.jpg")
        );
    }

    #[test]
    fn poster_falls_back_to_the_one_of_the_entry() {
        let named = "https://art.example.net/other.jpg";
        for images in [
            json!(null),
            json!([]),
            json!([{"coverType": "fanart", "remoteUrl": "https://art.example.net/fanart.jpg"}]),
            json!([{"coverType": "poster", "remoteUrl": ""}]),
            json!([{"coverType": "poster"}]),
        ] {
            let entry = json!({"tmdbId": 603, "images": images, "remotePoster": named});
            assert_eq!(poster(&entry).as_deref(), Some(named), "{entry}");
        }
        assert_eq!(poster(&json!({"tmdbId": 603})), None);
        assert_eq!(poster(&json!({"tmdbId": 603, "remotePoster": ""})), None);
    }

    #[test]
    fn refusal_prefers_the_first_error_message() {
        let body = json!([
            {"propertyName": "TmdbId", "errorMessage": "This movie has already been added"},
            {"errorMessage": "Another reason"},
        ]);
        assert_eq!(
            refusal(body.to_string().as_bytes()),
            "This movie has already been added"
        );
    }

    #[test]
    fn refusal_falls_back_to_the_message() {
        let body = json!({"message": "Unauthorized", "errorMessage": "not this one"});
        assert_eq!(refusal(body.to_string().as_bytes()), "Unauthorized");
        assert_eq!(refusal(b"[]"), "");
        assert_eq!(refusal(b"{}"), "");
        assert_eq!(refusal(b"<html>no JSON</html>"), "");
    }

    #[test]
    fn refusal_is_cut_to_what_is_shown() {
        let long = "é".repeat(SHOWN + 50);
        for body in [json!([{"errorMessage": long}]), json!({"message": long})] {
            let reason = refusal(body.to_string().as_bytes());
            assert_eq!(reason.chars().count(), 300);
            assert!(long.starts_with(&reason));
        }
    }
}
