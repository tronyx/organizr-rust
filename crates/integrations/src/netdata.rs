//! Netdata: one number for each chart of the homepage item, read from the v3 data API
//! of Netdata.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde_json::{Map, Value, json};

use crate::http::{Outbound, without_address};

/// How long Netdata has to answer when the settings name no time.
const TIME_LIMIT: Duration = Duration::from_secs(10);

/// How long the answer to "does this install have the v3 API" is kept.
const V3_CHECK_LIFETIME: Duration = Duration::from_secs(300);

/// The color of a value that is well within its limits.
const GREEN: &str = "#2ecc71";
/// The color of a value that passed its warning limit.
const ORANGE: &str = "#f39c12";
/// The color of a value that passed its critical limit.
const RED: &str = "#e74c3c";

/// What a chart shows: the values of the setting `netdata<N>Data`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// The load of the processors.
    Cpu,
    /// The memory in use.
    RamUsed,
    /// The swap space in use.
    SwapUsed,
    /// What the disks read.
    DiskRead,
    /// What the disks write.
    DiskWrite,
    /// What the network receives.
    NetIn,
    /// What the network sends.
    NetOut,
    /// The disk space in use.
    DiskUsed,
    /// The disk space that is free.
    DiskAvail,
    /// A chart that the Admin picked from the contexts of the install.
    Context,
    /// A request that the Admin wrote, see [`custom_definition`].
    Custom,
}

impl Source {
    /// The source of a value of the setting, or nothing for a value that names none.
    pub fn of(setting: &str) -> Option<Self> {
        Some(match setting {
            "cpu" => Self::Cpu,
            "ram-used" => Self::RamUsed,
            "swap-used" => Self::SwapUsed,
            "disk-read" => Self::DiskRead,
            "disk-write" => Self::DiskWrite,
            "net-in" => Self::NetIn,
            "net-out" => Self::NetOut,
            "disk-used" => Self::DiskUsed,
            "disk-avail" => Self::DiskAvail,
            "context" => Self::Context,
            "custom" => Self::Custom,
            _ => return None,
        })
    }
}

/// An install of Netdata, and how it is asked.
#[derive(Debug, Clone, Copy)]
pub struct Install<'a> {
    /// The address, complete.
    pub url: &'a str,
    /// How long the install has to answer.
    pub timeout: Option<Duration>,
    /// Whether the certificate of the install is left unchecked.
    pub never_check_certificate: bool,
    /// The token that the install wants as a bearer token, when it wants one.
    pub token: Option<&'a str>,
}

/// Why an install gave no reading.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    /// The install answers, but it has no v3 API.
    NoV3,
    /// The install cannot be reached, or does not answer in time.
    NoAnswer,
    /// The install does not accept the token that was sent.
    Refused,
    /// The install wants a token, and none was set.
    TokenWanted,
    /// The install has no number for the request.
    NoData,
}

impl Failure {
    /// The text that tells a person what failed.
    pub const fn text(self) -> &'static str {
        match self {
            Self::NoV3 => "Netdata answered without the v3 API: update Netdata to use this item.",
            Self::NoAnswer => "Netdata did not answer",
            Self::Refused => "Netdata refused the token",
            Self::TokenWanted => "Netdata asks for a token",
            Self::NoData => "Netdata has no data",
        }
    }
}

/// One request for the data API: what to read, and how to combine what matches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Query {
    /// The context, for example `system.cpu`.
    pub context: String,
    /// The pattern of the dimensions, for example `used|buffers`.
    pub dimensions: String,
    /// The options besides `jsonwrap`.
    pub options: Vec<&'static str>,
    /// A narrowing of the instances: the name of the parameter and its value, for
    /// example `("instances", "*.eth0")` or `("labels", "mount_point:/")`.
    pub filter: Option<(String, String)>,
    /// How several dimensions or instances are put together: `sum` or `average`.
    pub aggregation: &'static str,
}

/// A query that adds up what matches.
fn summed(
    context: &str,
    dimensions: &str,
    options: &[&'static str],
    filter: Option<(String, String)>,
) -> Query {
    Query {
        context: context.to_owned(),
        dimensions: dimensions.to_owned(),
        options: options.to_vec(),
        filter,
        aggregation: "sum",
    }
}

/// The narrowing to the instances that end in a name, or none for an empty name.
fn instances_named(instance: &str) -> Option<(String, String)> {
    (!instance.is_empty()).then(|| ("instances".to_owned(), format!("*.{instance}")))
}

/// The requests for a preset, in the order to try them: the first that has data wins.
/// A chart that is not a preset has none. The processors, the memory and the swap
/// space ignore the instance.
pub fn queries(source: Source, instance: &str) -> Vec<Query> {
    // A rate of the whole system, or of the instance that the setting names.
    let rate = |whole: &[&str], named: &str, dimensions: &str, options: &[&'static str]| {
        if instance.is_empty() {
            whole
                .iter()
                .map(|context| summed(context, dimensions, options, None))
                .collect()
        } else {
            vec![summed(
                named,
                dimensions,
                options,
                instances_named(instance),
            )]
        }
    };
    let space = |dimensions: &str| {
        let mount = if instance.is_empty() { "/" } else { instance };
        let filter = Some(("labels".to_owned(), format!("mount_point:{mount}")));
        vec![summed("disk.space", dimensions, &["percentage"], filter)]
    };
    match source {
        Source::Cpu => vec![summed("system.cpu", "!idle,*", &[], None)],
        Source::RamUsed => vec![summed("system.ram", "used|buffers", &["percentage"], None)],
        Source::SwapUsed => ["mem.swap", "system.swap"]
            .iter()
            .map(|context| summed(context, "used", &["percentage"], None))
            .collect(),
        Source::DiskRead => rate(&["system.io"], "disk.io", "reads", &[]),
        Source::DiskWrite => rate(&["system.io"], "disk.io", "writes", &["abs"]),
        Source::NetIn => rate(&["system.net", "system.ip"], "net.net", "received", &[]),
        Source::NetOut => rate(&["system.net", "system.ip"], "net.net", "sent", &["abs"]),
        Source::DiskUsed => space("used"),
        Source::DiskAvail => space("avail"),
        Source::Context | Source::Custom => Vec::new(),
    }
}

/// The request for a chart that the Admin picked. Rates (units that end in `/s`) are
/// added up, everything else is averaged. Without dimensions, all of them are read.
pub fn picked_query(context: &str, dimensions: &str, instance: &str, units: &str) -> Query {
    Query {
        context: context.to_owned(),
        dimensions: if dimensions.is_empty() {
            "*"
        } else {
            dimensions
        }
        .to_owned(),
        options: Vec::new(),
        filter: instances_named(instance),
        aggregation: if units.ends_with("/s") {
            "sum"
        } else {
            "average"
        },
    }
}

/// A text for a query: everything except letters, digits and `-_.~` as `%XX`.
fn encoded(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(char::from(byte));
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

/// The path of a request for the data API, after the address and a slash. The
/// window is the last nine minutes, in 30 points.
pub fn data_path(query: &Query) -> String {
    let mut options = String::from("jsonwrap");
    for option in &query.options {
        options.push('|');
        options.push_str(option);
    }
    let mut path = format!(
        "api/v3/data?contexts={}&dimensions={}&group_by=selected&aggregation={}\
         &after=-540&points=30&time_group=average&format=json2&options={}",
        encoded(&query.context),
        encoded(&query.dimensions),
        query.aggregation,
        encoded(&options),
    );
    if let Some((name, value)) = &query.filter {
        let _ = write!(path, "&{name}={}", encoded(value));
    }
    path
}

/// The path of a request for the units of some contexts, after the address and a
/// slash: only those contexts, without their instances, dimensions or titles.
pub fn contexts_path(ids: &[&str]) -> String {
    format!("api/v3/contexts?scope_contexts={}", encoded(&ids.join("|")))
}

/// What Netdata answered to a query.
#[derive(Debug, Clone, PartialEq)]
pub struct Reading {
    /// The newest value.
    pub latest: f64,
    /// The highest value of the window.
    pub window_max: f64,
    /// The unit of the values.
    pub units: String,
}

/// The reading in an answer of the format `json2`, or nothing when the answer has no
/// points or its newest value is empty. The newest point comes first.
pub fn read_json2(answer: &Value) -> Option<Reading> {
    let latest = answer.pointer("/result/data/0/1/0")?.as_f64()?;
    Some(Reading {
        latest,
        window_max: answer
            .pointer("/view/max")
            .and_then(Value::as_f64)
            .unwrap_or(latest),
        units: answer
            .pointer("/view/units")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
    })
}

/// The units that scale, from the smallest, and how much each step is.
const SCALES: [(&[&str], f64); 3] = [
    (&["KiB/s", "MiB/s", "GiB/s"], 1024.0),
    (&["KiB", "MiB", "GiB", "TiB"], 1024.0),
    (&["kilobits/s", "megabits/s", "gigabits/s"], 1000.0),
];

/// A value and a maximum in a unit that fits them: the larger of the two decides how
/// many steps up the unit goes, and both are divided alike. A percentage is shown as
/// `%` with the maximum 100. Other units stay as they are.
pub fn scaled(value: f64, max: f64, units: &str) -> (f64, f64, String) {
    if units == "percentage" || units == "%" {
        return (value, 100.0, "%".to_owned());
    }
    let Some((names, step)) = SCALES.iter().find(|(names, _)| names.contains(&units)) else {
        return (value, max, units.to_owned());
    };
    let (mut value, mut max) = (value, max);
    let mut size = value.abs().max(max.abs());
    let mut at = names.iter().position(|name| *name == units).unwrap_or(0);
    while size >= *step && at + 1 < names.len() {
        value /= step;
        max /= step;
        size /= step;
        at += 1;
    }
    (
        value,
        max,
        names.get(at).copied().unwrap_or(units).to_owned(),
    )
}

/// The color for a part of the scale: green, orange from the warning limit and red from
/// the critical limit. When `reversed`, a low value is the bad one, so orange is below
/// the warning limit and red below the critical limit.
pub fn color_for(percent: f64, warning: f64, critical: f64, reversed: bool) -> &'static str {
    let (is_critical, is_warning) = if reversed {
        (percent < critical, percent < warning)
    } else {
        (percent >= critical, percent >= warning)
    };
    if is_critical {
        RED
    } else if is_warning {
        ORANGE
    } else {
        GREEN
    }
}

/// A number as PHP sends it: a whole number without a fraction.
fn number(value: f64) -> Value {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the number is whole and within the range where every whole number is exact"
    )]
    if value.fract() == 0.0 && value.abs() < 9_007_199_254_740_992.0 {
        json!(value as i64)
    } else {
        json!(value)
    }
}

/// The number of a JSON value, as PHP takes one for a calculation.
fn as_number(value: &Value) -> f64 {
    match value {
        Value::Number(number) => number.as_f64().unwrap_or(0.0),
        Value::String(text) => text.trim().parse().unwrap_or(0.0),
        Value::Bool(true) => 1.0,
        _ => 0.0,
    }
}

fn percent_of(value: f64, max: f64) -> f64 {
    if max == 0.0 { 0.0 } else { value / max * 100.0 }
}

/// A request of the Admin for a chart: one entry of the setting `netdataCustom`.
#[derive(Debug, Clone, PartialEq)]
pub struct Custom {
    /// The path of the request, which is put after the address and a slash.
    pub url: String,
    /// The way to the number in the answer: keys and places, with commas between them.
    pub value: String,
    /// The unit that the chart shows.
    pub units: Value,
    /// The highest value.
    pub max: Value,
    /// Calculations on the number, for example `/1000,*8`.
    pub mutator: Option<String>,
    /// The address of another install to ask, when the entry names one.
    pub netdata: Option<String>,
    /// The token to send to the install that the entry asks, when the entry has one.
    pub token: Option<String>,
}

/// Whether PHP takes a value of an entry for "not given".
fn is_not_given(value: Option<&Value>) -> bool {
    matches!(value, None | Some(Value::Null)) || value.and_then(Value::as_str) == Some("")
}

/// The entry of the setting `netdataCustom` for the chart with a number. The error is
/// the text that the PHP application sends for it.
pub fn custom_definition(setting: &str, chart: usize) -> Result<Custom, &'static str> {
    let all = match serde_json::from_str::<Value>(setting) {
        Ok(Value::Object(map)) if !map.is_empty() => Value::Object(map),
        Ok(Value::Array(list)) if !list.is_empty() => Value::Array(list),
        _ => return Err("unable to parse custom JSON"),
    };
    let entry = match &all {
        Value::Array(list) => list.get(chart),
        other => other.get(chart.to_string()),
    };
    let Some(entry) = entry.filter(|entry| !entry.is_null()) else {
        return Err("custom definition not found");
    };
    let text = |field: &str| entry.get(field).and_then(Value::as_str).map(str::to_owned);
    let (Some(url), Some(value)) = (text("url"), text("value")) else {
        return Err("custom definition incomplete");
    };
    let or = |field: &str, default: Value| {
        if is_not_given(entry.get(field)) {
            default
        } else {
            entry.get(field).cloned().unwrap_or(default)
        }
    };
    Ok(Custom {
        url,
        value,
        units: or("units", json!("%")),
        max: or("max", json!(100)),
        mutator: text("mutator"),
        netdata: text("netdata").filter(|address| !address.is_empty()),
        token: text("token").filter(|token| !token.is_empty()),
    })
}

/// The value at the end of a way through an answer, or nothing when the way ends
/// before.
fn selected<'a>(answer: &'a Value, way: &str) -> Option<&'a Value> {
    way.split(',').try_fold(answer, |at, step| match at {
        Value::Array(list) => list.get(step.trim().parse::<usize>().ok()?),
        Value::Object(map) => map.get(step),
        _ => None,
    })
}

/// The number at the start of a text, as PHP reads one, or 0.
fn leading_number(text: &str) -> f64 {
    let text = text.trim_start();
    (1..=text.len())
        .rev()
        .filter(|end| text.is_char_boundary(*end))
        .find_map(|end| text.get(..end)?.parse::<f64>().ok())
        .filter(|number| number.is_finite())
        .unwrap_or(0.0)
}

/// A number after the calculations of a mutator. A division by 0 is left out.
fn mutated(mut value: f64, mutators: &str) -> f64 {
    for mutator in mutators.split(',') {
        let mut letters = mutator.chars();
        let Some(operation) = letters.next() else {
            continue;
        };
        let by = leading_number(letters.as_str());
        match operation {
            '+' => value += by,
            '-' => value -= by,
            '*' => value *= by,
            '/' if by != 0.0 => value /= by,
            _ => {}
        }
    }
    value
}

/// The data of a custom chart, from the answer to its request.
fn custom_data(answer: &Value, custom: &Custom) -> Map<String, Value> {
    let mut data = Map::new();
    data.insert("max".to_owned(), custom.max.clone());
    data.insert("units".to_owned(), custom.units.clone());
    let found = selected(answer, &custom.value);
    let is_number = found.is_some_and(|value| match value {
        Value::Number(_) => true,
        Value::String(text) => text.trim().parse::<f64>().is_ok(),
        _ => false,
    });
    let max = as_number(&custom.max);
    if let (Some(found), true) = (found, is_number) {
        let value = match &custom.mutator {
            Some(mutators) => mutated(as_number(found), mutators),
            None => as_number(found),
        };
        data.insert("value".to_owned(), number(value));
        data.insert("percent".to_owned(), number(percent_of(value, max)));
    } else {
        // Something that is no number cannot be calculated with.
        data.insert("value".to_owned(), Value::Null);
        data.insert("percent".to_owned(), json!(0));
    }
    data
}

/// The installs that answered that they have the v3 API, and when.
static V3_CHECKS: Mutex<Option<HashMap<String, Instant>>> = Mutex::new(None);

/// A token that is worth sending: not empty.
fn usable(token: Option<&str>) -> Option<&str> {
    token.filter(|token| !token.is_empty())
}

impl Install<'_> {
    /// The answer to a request, or why there is none: a failed request is
    /// [`Failure::NoAnswer`], and a 401 or 403 is [`Failure::Refused`] when a token was
    /// sent and [`Failure::TokenWanted`] when none was. Any other status is left to the
    /// caller.
    async fn request(
        &self,
        http: &Outbound,
        base: &str,
        path: &str,
        token: Option<&str>,
    ) -> Result<reqwest::Response, Failure> {
        let url = format!("{}/{path}", base.trim_end_matches('/'));
        let token = usable(token);
        let client = if token.is_some() {
            http.keyed_client(&url, self.never_check_certificate)
        } else {
            http.client(&url, self.never_check_certificate)
        };
        let mut request = client.get(&url).timeout(self.timeout.unwrap_or(TIME_LIMIT));
        if let Some(token) = token {
            request = request.bearer_auth(token);
        }
        let response = request.send().await.map_err(|error| {
            tracing::warn!(error = without_address(error), "Netdata cannot be reached");
            Failure::NoAnswer
        })?;
        match response.status().as_u16() {
            401 | 403 if token.is_some() => {
                tracing::warn!(status = %response.status(), "Netdata refused the token");
                Err(Failure::Refused)
            }
            401 | 403 => {
                tracing::warn!(status = %response.status(), "Netdata asks for a token");
                Err(Failure::TokenWanted)
            }
            _ => Ok(response),
        }
    }

    /// Whether the install has the v3 API: it answers `api/v3/info` with a list of
    /// agents. A yes is kept for five minutes for each address. A no is asked again
    /// next time, so that an install that updates Netdata shows its charts at the next
    /// refresh, as does an install that cannot be reached or refuses the token.
    pub async fn is_v3(&self, http: &Outbound) -> Result<(), Failure> {
        let key = self.url.trim_end_matches('/').to_owned();
        let kept = V3_CHECKS
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
            .and_then(|checks| checks.get(&key).copied());
        let is_v3 = match kept {
            Some(when) if when.elapsed() < V3_CHECK_LIFETIME => true,
            _ => {
                let response = self
                    .request(http, self.url, "api/v3/info", self.token)
                    .await?;
                let status = response.status();
                if !status.is_success() && status.as_u16() != 404 {
                    tracing::warn!(%status, "Netdata did not answer the check for the v3 API");
                    return Err(Failure::NoAnswer);
                }
                let is_v3 = status.is_success()
                    && response
                        .json::<Value>()
                        .await
                        .is_ok_and(|answer| answer.get("agents").is_some_and(Value::is_array));
                if is_v3 {
                    V3_CHECKS
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .get_or_insert_with(HashMap::new)
                        .insert(key, Instant::now());
                }
                is_v3
            }
        };
        if is_v3 { Ok(()) } else { Err(Failure::NoV3) }
    }

    /// The reading for a query.
    pub async fn read_query(&self, http: &Outbound, query: &Query) -> Result<Reading, Failure> {
        let response = self
            .request(http, self.url, &data_path(query), self.token)
            .await?;
        if !response.status().is_success() {
            tracing::warn!(status = %response.status(), "Netdata refused the request");
            return Err(Failure::NoData);
        }
        let answer = response.json::<Value>().await.unwrap_or(Value::Null);
        read_json2(&answer).ok_or(Failure::NoData)
    }

    /// The contexts of the install with their titles, dimensions and instances, as
    /// Netdata answers them.
    pub async fn contexts(&self, http: &Outbound) -> Result<Value, Failure> {
        let path = "api/v3/contexts?options=instances%7Cdimensions%7Ctitles";
        let response = self.request(http, self.url, path, self.token).await?;
        if !response.status().is_success() {
            tracing::warn!(status = %response.status(), "Netdata refused the request");
            return Err(Failure::NoData);
        }
        response.json::<Value>().await.map_err(|_| Failure::NoData)
    }

    /// The unit of each of some contexts, by id. A context that the install does not
    /// have is left out. An answer that is not a list of contexts is
    /// [`Failure::NoAnswer`].
    pub async fn units(
        &self,
        http: &Outbound,
        ids: &[&str],
    ) -> Result<HashMap<String, String>, Failure> {
        let response = self
            .request(http, self.url, &contexts_path(ids), self.token)
            .await?;
        if !response.status().is_success() {
            tracing::warn!(status = %response.status(), "Netdata did not answer the units");
            return Err(Failure::NoAnswer);
        }
        let answer = response
            .json::<Value>()
            .await
            .map_err(|_| Failure::NoAnswer)?;
        let contexts = answer
            .get("contexts")
            .and_then(Value::as_object)
            .ok_or(Failure::NoAnswer)?;
        Ok(contexts
            .iter()
            .filter_map(|(id, context)| {
                let units = context.get("units")?.as_str()?;
                Some((id.clone(), units.to_owned()))
            })
            .collect())
    }

    /// The data of a custom chart. `base` is the address to ask: the one of the
    /// install, or the one that the entry names. An entry without an address of its own
    /// is asked at the install and gets the token of the install. An entry with one
    /// gets only its own token, never the one of the install.
    pub async fn custom(&self, http: &Outbound, base: &str, custom: &Custom) -> Map<String, Value> {
        // The path of an entry may start with a slash. One slash goes to Netdata.
        let path = custom.url.trim_start_matches('/');
        let token = if custom.netdata.is_some() {
            custom.token.as_deref()
        } else {
            self.token
        };
        let Ok(response) = self.request(http, base, path, token).await else {
            return Map::new();
        };
        if !response.status().is_success() {
            tracing::warn!(status = %response.status(), "Netdata refused the request");
            return Map::new();
        }
        let answer = response.json::<Value>().await.unwrap_or(Value::Null);
        custom_data(&answer, custom)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::{
        Custom, Failure, Install, Reading, Source, color_for, contexts_path, custom_data,
        custom_definition, data_path, mutated, picked_query, queries, read_json2, scaled, selected,
    };

    #[test]
    fn queries_try_the_contexts_of_a_preset_in_order() {
        let contexts = |source, instance| {
            queries(source, instance)
                .into_iter()
                .map(|query| query.context)
                .collect::<Vec<_>>()
        };
        assert_eq!(contexts(Source::NetIn, ""), ["system.net", "system.ip"]);
        assert_eq!(queries(Source::NetIn, "")[0].dimensions, "received");
        let named = queries(Source::NetIn, "eth0");
        assert_eq!(named.len(), 1);
        assert_eq!(named[0].context, "net.net");
        assert_eq!(
            named[0].filter,
            Some(("instances".to_owned(), "*.eth0".to_owned()))
        );
        let disk = queries(Source::DiskUsed, "");
        assert_eq!(
            disk[0].filter,
            Some(("labels".to_owned(), "mount_point:/".to_owned()))
        );
        assert!(disk[0].options.contains(&"percentage"));
        let cpu = queries(Source::Cpu, "x");
        assert_eq!(cpu[0].dimensions, "!idle,*");
        assert_eq!(cpu[0].filter, None);
        assert_eq!(queries(Source::Context, ""), Vec::new());
        assert_eq!(queries(Source::Custom, ""), Vec::new());
    }

    #[test]
    fn data_path_encodes_the_mount() {
        let query = &queries(Source::DiskUsed, "/mnt/user data")[0];
        let path = data_path(query);
        assert!(path.starts_with("api/v3/data?"), "{path}");
        assert!(
            path.contains("labels=mount_point%3A%2Fmnt%2Fuser%20data"),
            "{path}"
        );
        assert!(path.contains("after=-540"), "{path}");
        assert!(path.contains("format=json2"), "{path}");
        assert!(path.contains("options=jsonwrap%7Cpercentage"), "{path}");
    }

    #[test]
    fn json2_gives_the_newest_value_and_the_window_maximum() {
        let answer = json!({
            "result": {"data": [[3, [5.5, 0, 0]], [2, [9.0, 0, 0]]]},
            "view": {"units": "KiB/s", "max": 9.0}
        });
        assert_eq!(
            read_json2(&answer),
            Some(Reading {
                latest: 5.5,
                window_max: 9.0,
                units: "KiB/s".to_owned()
            })
        );
        assert_eq!(
            read_json2(&json!({"result": {"data": []}, "view": {}})),
            None
        );
        assert_eq!(
            read_json2(&json!({"result": {"data": [[3, [null, 0, 0]]]}, "view": {}})),
            None
        );
    }

    #[test]
    fn units_scale_by_the_larger_of_value_and_max() {
        assert_eq!(
            scaled(1500.0, 3000.0, "KiB/s"),
            (1500.0 / 1024.0, 3000.0 / 1024.0, "MiB/s".to_owned())
        );
        assert_eq!(
            scaled(108.5, 900.0, "kilobits/s"),
            (108.5, 900.0, "kilobits/s".to_owned())
        );
        assert_eq!(scaled(0.0, 0.0, "kilobits/s").2, "kilobits/s");
        assert_eq!(scaled(42.0, 100.0, "percentage").2, "%");
    }

    #[test]
    fn colors_follow_the_value() {
        let (green, orange, red) = ("#2ecc71", "#f39c12", "#e74c3c");
        assert_eq!(color_for(10.0, 70.0, 90.0, false), green);
        assert_eq!(color_for(75.0, 70.0, 90.0, false), orange);
        assert_eq!(color_for(95.0, 70.0, 90.0, false), red);
        assert_eq!(color_for(50.0, 30.0, 10.0, true), green);
        assert_eq!(color_for(20.0, 30.0, 10.0, true), orange);
        assert_eq!(color_for(5.0, 30.0, 10.0, true), red);
    }

    #[test]
    fn picked_charts_sum_rates_and_average_the_rest() {
        let disk = picked_query("disk.io", "", "sda", "KiB/s");
        assert_eq!(disk.aggregation, "sum");
        assert_eq!(
            disk.filter,
            Some(("instances".to_owned(), "*.sda".to_owned()))
        );
        let load = picked_query("system.load", "load1", "", "load");
        assert_eq!(load.aggregation, "average");
        assert_eq!(load.filter, None);
    }

    #[test]
    fn contexts_path_asks_only_for_the_named_contexts() {
        assert_eq!(
            contexts_path(&["system.load", "net.net"]),
            "api/v3/contexts?scope_contexts=system.load%7Cnet.net"
        );
    }

    #[test]
    fn custom_entry_reads_its_own_token() {
        let setting =
            r#"{"1": {"url": "x", "value": "a", "token": "t"}, "2": {"url": "x", "value": "a"}}"#;
        let first = custom_definition(setting, 1).expect("complete");
        assert_eq!(first.token.as_deref(), Some("t"));
        assert_eq!(custom_definition(setting, 2).expect("complete").token, None);
    }

    /// A stand-in of Netdata: the token decides whether it answers or refuses.
    #[tokio::test]
    async fn the_install_tells_why_it_has_no_reading() {
        use axum::Router;
        use axum::http::{HeaderMap, StatusCode};
        use axum::routing::get;
        use organizr_testkit::services::StandIn;

        let stand_in = StandIn::start(
            Router::new()
                .route(
                    "/api/v3/info",
                    get(|| async { axum::Json(json!({"agents": [{}]})) }),
                )
                .route(
                    "/api/v3/data",
                    get(|headers: HeaderMap| async move {
                        let token = headers
                            .get("authorization")
                            .and_then(|value| value.to_str().ok());
                        if token == Some("Bearer secret") {
                            (
                                StatusCode::OK,
                                axum::Json(json!({
                                    "result": {"data": [[1, [12.5]]]},
                                    "view": {"units": "percentage", "max": 20.0}
                                })),
                            )
                        } else {
                            (StatusCode::UNAUTHORIZED, axum::Json(json!({})))
                        }
                    }),
                ),
        )
        .await;
        let url = stand_in.url();
        let http = crate::http::Outbound::new().expect("the client can be built");
        let install = |token| Install {
            url: &url,
            timeout: None,
            never_check_certificate: false,
            token,
        };
        let query = &queries(Source::Cpu, "")[0];
        assert_eq!(install(None).is_v3(&http).await, Ok(()));
        // Without a token, Netdata asks for one; with a wrong one, it refuses it.
        assert_eq!(
            install(None).read_query(&http, query).await,
            Err(Failure::TokenWanted)
        );
        assert_eq!(
            install(Some("")).read_query(&http, query).await,
            Err(Failure::TokenWanted)
        );
        assert_eq!(
            install(Some("wrong")).read_query(&http, query).await,
            Err(Failure::Refused)
        );
        assert_eq!(Failure::TokenWanted.text(), "Netdata asks for a token");
        assert_eq!(Failure::Refused.text(), "Netdata refused the token");
        assert_eq!(
            install(Some("secret")).read_query(&http, query).await,
            Ok(Reading {
                latest: 12.5,
                window_max: 20.0,
                units: "percentage".to_owned()
            })
        );
        // Nothing listens there.
        let gone = Install {
            url: "http://127.0.0.1:9",
            timeout: Some(std::time::Duration::from_secs(2)),
            never_check_certificate: false,
            token: None,
        };
        assert_eq!(gone.is_v3(&http).await, Err(Failure::NoAnswer));
    }

    /// The token of the install goes to the install, and the token of an entry goes to
    /// the address of the entry; the token of the install never leaves for another host.
    #[tokio::test]
    async fn custom_entries_send_only_the_token_that_belongs_to_their_host() {
        use axum::Router;
        use axum::http::{HeaderMap, StatusCode};
        use axum::routing::get;
        use organizr_testkit::services::StandIn;

        let header = |headers: &HeaderMap| {
            headers
                .get("authorization")
                .and_then(|value| value.to_str().ok())
                .unwrap_or("")
                .to_owned()
        };
        let answer = |allowed: bool| {
            if allowed {
                (StatusCode::OK, axum::Json(json!({"n": 7})))
            } else {
                (StatusCode::UNAUTHORIZED, axum::Json(json!({})))
            }
        };
        // The install wants its token. The other host takes any request that does not
        // carry the token of the install, and on `/w` wants the token of the entry.
        let own = StandIn::start(Router::new().route(
            "/v",
            get(move |headers: HeaderMap| async move {
                answer(header(&headers) == "Bearer install-token")
            }),
        ))
        .await;
        let other = StandIn::start(
            Router::new()
                .route(
                    "/v",
                    get(move |headers: HeaderMap| async move {
                        answer(header(&headers) != "Bearer install-token")
                    }),
                )
                .route(
                    "/w",
                    get(move |headers: HeaderMap| async move {
                        answer(header(&headers) == "Bearer entry-token")
                    }),
                ),
        )
        .await;
        let (own_url, other_url) = (own.url(), other.url());
        let http = crate::http::Outbound::new().expect("the client can be built");
        let install = Install {
            url: &own_url,
            timeout: None,
            never_check_certificate: false,
            token: Some("install-token"),
        };
        let entry = |url: &str, netdata: Option<&str>, token: Option<&str>| Custom {
            url: url.to_owned(),
            value: "n".to_owned(),
            units: json!("%"),
            max: json!(100),
            mutator: None,
            netdata: netdata.map(str::to_owned),
            token: token.map(str::to_owned),
        };
        let value = |data: serde_json::Map<String, Value>| data.get("value").cloned();
        // Without an address of its own, the entry gets the token of the install.
        let at_install = entry("v", None, None);
        assert_eq!(
            value(install.custom(&http, &own_url, &at_install).await),
            Some(json!(7))
        );
        // With an address of its own, it does not.
        let elsewhere = entry("v", Some(&other_url), None);
        assert_eq!(
            value(install.custom(&http, &other_url, &elsewhere).await),
            Some(json!(7))
        );
        // The entry sends its own token to its own host.
        let keyed = entry("w", Some(&other_url), Some("entry-token"));
        assert_eq!(
            value(install.custom(&http, &other_url, &keyed).await),
            Some(json!(7))
        );
        let unkeyed = entry("w", Some(&other_url), None);
        assert_eq!(
            value(install.custom(&http, &other_url, &unkeyed).await),
            None
        );
    }

    /// An install that answers 404 to `info` has the older API.
    #[tokio::test]
    async fn an_install_without_v3_is_told_apart() {
        use axum::Router;
        use organizr_testkit::services::StandIn;

        let stand_in = StandIn::start(Router::new()).await;
        let url = stand_in.url();
        let http = crate::http::Outbound::new().expect("the client can be built");
        let install = Install {
            url: &url,
            timeout: None,
            never_check_certificate: false,
            token: None,
        };
        assert_eq!(install.is_v3(&http).await, Err(Failure::NoV3));
    }

    /// Runs every preset against a real Netdata: set `NETDATA_V3_URL` and run with
    /// `--ignored --nocapture`.
    #[tokio::test]
    #[ignore = "needs a Netdata install, named by NETDATA_V3_URL"]
    async fn live_v3_answers_each_preset() {
        let Ok(url) = std::env::var("NETDATA_V3_URL") else {
            return;
        };
        let http = crate::http::Outbound::new().expect("the client can be built");
        let install = Install {
            url: &url,
            timeout: None,
            never_check_certificate: true,
            token: None,
        };
        assert_eq!(install.is_v3(&http).await, Ok(()));
        for setting in [
            "cpu",
            "ram-used",
            "swap-used",
            "disk-read",
            "disk-write",
            "net-in",
            "net-out",
            "disk-used",
            "disk-avail",
        ] {
            let source = Source::of(setting).expect("a preset");
            // As the item does: a window of zeros is kept only when nothing later
            // has one that is not.
            let mut found = None;
            for query in queries(source, "") {
                if let Ok(reading) = install.read_query(&http, &query).await {
                    let is_zero = reading.window_max == 0.0 && reading.latest == 0.0;
                    if found.is_none() || !is_zero {
                        found = Some((query.context, reading));
                    }
                    if !is_zero {
                        break;
                    }
                }
            }
            let (context, reading) = found.unwrap_or_else(|| panic!("{setting} has no reading"));
            let (value, max, units) = scaled(reading.latest, reading.window_max, &reading.units);
            if setting == "cpu" {
                assert!((0.0..=100.0).contains(&value), "cpu {value}");
            }
            println!("{setting}: {context} {value:.3} (max {max:.3}) {units}");
        }
        let contexts = install.contexts(&http).await.expect("the contexts");
        assert!(contexts.get("contexts").is_some());
        let units = install
            .units(&http, &["system.load", "net.net"])
            .await
            .expect("the units");
        println!("units: {units:?}");
        assert_eq!(units.get("net.net").map(String::as_str), Some("kilobits/s"));
        assert_eq!(units.len(), 2);
    }

    #[test]
    fn source_comes_from_the_value_of_the_setting() {
        assert_eq!(Source::of("disk-read"), Some(Source::DiskRead));
        assert_eq!(Source::of("custom"), Some(Source::Custom));
        // PHP names these, and has no code for them.
        assert_eq!(Source::of("cpu-temp-c"), None);
        assert_eq!(Source::of(""), None);
    }

    #[test]
    fn custom_definition_is_read_with_the_texts_of_php_for_what_is_wrong() {
        let setting = r#"{"1": {"url": "/api/v1/data?chart=system.ram", "value": "result,0"},
            "2": {"url": "x", "value": "a", "units": "GB", "max": "", "mutator": "/1000",
                  "netdata": "http://other:19999"},
            "3": {"url": "x"}}"#;
        assert_eq!(
            custom_definition(setting, 1),
            Ok(Custom {
                url: "/api/v1/data?chart=system.ram".to_owned(),
                value: "result,0".to_owned(),
                units: json!("%"),
                max: json!(100),
                mutator: None,
                netdata: None,
                token: None,
            })
        );
        let second = custom_definition(setting, 2).expect("the entry is complete");
        assert_eq!(second.units, json!("GB"));
        assert_eq!(second.max, json!(100));
        assert_eq!(second.mutator.as_deref(), Some("/1000"));
        assert_eq!(second.netdata.as_deref(), Some("http://other:19999"));
        assert_eq!(
            custom_definition(setting, 3),
            Err("custom definition incomplete")
        );
        assert_eq!(
            custom_definition(setting, 4),
            Err("custom definition not found")
        );
        for unreadable in ["{}", "", "not JSON", "[]", "5"] {
            assert_eq!(
                custom_definition(unreadable, 1),
                Err("unable to parse custom JSON"),
                "{unreadable}"
            );
        }
    }

    #[test]
    fn way_through_an_answer_takes_keys_and_places() {
        let answer = json!({"result": [7, {"deep": 9}], "0": "zero"});
        assert_eq!(selected(&answer, "result,0"), Some(&json!(7)));
        assert_eq!(selected(&answer, "result,1,deep"), Some(&json!(9)));
        assert_eq!(selected(&answer, "0"), Some(&json!("zero")));
        assert_eq!(selected(&answer, "result,5"), None);
        assert_eq!(selected(&answer, "result,0,more"), None);
    }

    #[test]
    fn mutators_calculate_in_their_order() {
        assert!((mutated(2000.0, "/1000,*8,+1,-3") - 14.0).abs() < 1e-9);
        // A division by 0, an unknown sign and an empty part change nothing.
        assert!((mutated(5.0, "/0,%2,,/nothing") - 5.0).abs() < 1e-9);
        assert!((mutated(5.0, "*2 times") - 10.0).abs() < 1e-9);
    }

    #[test]
    fn custom_chart_has_its_value_and_its_part_of_the_highest_value() {
        let custom = Custom {
            url: String::new(),
            value: "result,0".to_owned(),
            units: json!("GB"),
            max: json!("200"),
            mutator: Some("/1000".to_owned()),
            netdata: None,
            token: None,
        };
        assert_eq!(
            Value::Object(custom_data(&json!({"result": [50000]}), &custom)),
            json!({"max": "200", "units": "GB", "value": 50, "percent": 25})
        );
        // A value that is no number is no value.
        assert_eq!(
            Value::Object(custom_data(&json!({"result": [[1]]}), &custom)),
            json!({"max": "200", "units": "GB", "value": null, "percent": 0})
        );
    }
}
