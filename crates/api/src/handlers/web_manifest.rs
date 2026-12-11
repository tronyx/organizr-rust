//! `GET /manifest.webmanifest`: the web app manifest, with which a browser installs
//! Organizr as an app (issue #30).
//!
//! PHP Organizr links the manifest of its own favicon set, or the one that the HTML of
//! the setting `favIcon` names. Here the server makes the manifest: the name is the
//! Title, and the icons are those of Organizr. When `favIcon` links a manifest in the
//! folder `data/favicon`, as a favicon generator writes it, its name, colors, display and
//! icons take the place of the built-in ones. Only those parts are read, each one checked;
//! the addresses of the app (`id`, `start_url`, `scope`) are always those of this site.
//! The file itself is still not sent (D-93).

use axum::extract::State;
use axum::http::{HeaderValue, header};
use axum::response::{IntoResponse, Response};
use serde_json::{Map, Value, json};

use crate::fav_icon::{is_media_type, is_sizes, manifest_href};
use crate::handlers::images::{FAV_ICON_FOLDER, is_safe_name};
use crate::state::AppState;

/// The name of the app when the Title is empty.
const DEFAULT_NAME: &str = "Organizr";

/// The background of the default theme, for the splash screen and the bar of the app.
const DEFAULT_COLOR: &str = "#1f1f1f";

/// The largest manifest of a favicon generator that is read.
const MOST_BYTES: u64 = 64 * 1024;

/// The most icons taken from a manifest of a favicon generator.
const MOST_ICONS: usize = 20;

/// The address of the folder of a favicon generator, as the links of `favIcon` write it.
const FAV_ICON_ADDRESS: &str = "data/favicon/";

/// The ways an app can be shown.
const DISPLAYS: [&str; 4] = ["fullscreen", "standalone", "minimal-ui", "browser"];

/// The purposes an icon can have.
const PURPOSES: [&str; 3] = ["any", "maskable", "monochrome"];

/// `GET /manifest.webmanifest`. Everybody can ask for it: a browser loads it with the
/// login page too.
pub async fn manifest(State(state): State<AppState>) -> Response {
    let settings = state.settings();
    let custom = match (manifest_href(&settings.fav_icon), state.data_folder()) {
        (Some(href), Some(folder)) => match file_name(&href) {
            Some(name) => read_manifest(&folder.join(FAV_ICON_FOLDER).join(name)).await,
            None => None,
        },
        _ => None,
    };
    let body = web_manifest(&settings.title, custom.as_ref());
    let mut response = body.to_string().into_response();
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/manifest+json"),
    );
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    response
}

/// The name of the file in the folder `data/favicon` that a link of `favIcon` names, or
/// `None` for any other address.
fn file_name(href: &str) -> Option<&str> {
    let path = href
        .strip_prefix("./")
        .or_else(|| href.strip_prefix('/'))
        .unwrap_or(href);
    path.strip_prefix(FAV_ICON_ADDRESS)
        .filter(|name| is_safe_name(name))
}

/// The manifest of a favicon generator, when the file is there, small enough and a JSON
/// object.
async fn read_manifest(file: &std::path::Path) -> Option<Map<String, Value>> {
    let size = tokio::fs::metadata(file).await.ok()?.len();
    if size > MOST_BYTES {
        tracing::warn!(file = %file.display(), "the manifest of favIcon is too large; the built-in one is used");
        return None;
    }
    let content = tokio::fs::read(file).await.ok()?;
    if let Ok(Value::Object(manifest)) = serde_json::from_slice(&content) {
        Some(manifest)
    } else {
        tracing::warn!(file = %file.display(), "the manifest of favIcon is no JSON object; the built-in one is used");
        None
    }
}

/// The manifest that the page links: the built-in values, with the checked parts of the
/// manifest of a favicon generator in their place.
fn web_manifest(title: &str, custom: Option<&Map<String, Value>>) -> Value {
    let part = |key: &str| custom.and_then(|manifest| manifest.get(key));
    let title = Some(title.trim())
        .filter(|title| !title.is_empty())
        .unwrap_or(DEFAULT_NAME);
    let name = part("name").and_then(name_of).unwrap_or(title);
    let short_name = part("short_name").and_then(name_of).unwrap_or(name);
    let display = part("display")
        .and_then(Value::as_str)
        .filter(|display| DISPLAYS.contains(display))
        .unwrap_or("standalone");
    let color = |key: &str| part(key).and_then(color_of).unwrap_or(DEFAULT_COLOR);
    let icons = part("icons")
        .and_then(Value::as_array)
        .map(|icons| {
            icons
                .iter()
                .filter_map(icon_of)
                .take(MOST_ICONS)
                .collect::<Vec<_>>()
        })
        .filter(|icons| !icons.is_empty())
        .unwrap_or_else(built_in_icons);
    json!({
        "id": "./",
        "name": name,
        "short_name": short_name,
        "start_url": "./",
        "scope": "./",
        "display": display,
        "background_color": color("background_color"),
        "theme_color": color("theme_color"),
        "icons": icons,
    })
}

/// The icons of Organizr itself, which come with the interface.
fn built_in_icons() -> Vec<Value> {
    [192, 512]
        .into_iter()
        .map(|size| {
            json!({
                "src": format!("plugins/images/favicon/android-chrome-{size}x{size}.png"),
                "sizes": format!("{size}x{size}"),
                "type": "image/png",
            })
        })
        .collect()
}

/// A name of the app: text that is not empty, at most 100 characters, without control
/// characters.
fn name_of(value: &Value) -> Option<&str> {
    value.as_str().map(str::trim).filter(|name| {
        !name.is_empty() && name.chars().count() <= 100 && !name.chars().any(char::is_control)
    })
}

/// A color: `#` and 3, 4, 6 or 8 hexadecimal digits, or the name of a color.
fn color_of(value: &Value) -> Option<&str> {
    let color = value.as_str()?.trim();
    let is_hex = color.strip_prefix('#').is_some_and(|digits| {
        matches!(digits.len(), 3 | 4 | 6 | 8)
            && digits.chars().all(|digit| digit.is_ascii_hexdigit())
    });
    let is_name =
        (1..=20).contains(&color.len()) && color.chars().all(|letter| letter.is_ascii_alphabetic());
    (is_hex || is_name).then_some(color)
}

/// An icon of a manifest of a favicon generator, with its address made one of this
/// page: a file of the folder `data/favicon`, or an address that uses `https`.
fn icon_of(value: &Value) -> Option<Value> {
    let icon = value.as_object()?;
    let src = icon_address(icon.get("src")?.as_str()?.trim())?;
    let mut checked = Map::new();
    checked.insert("src".to_owned(), Value::from(src));
    if let Some(sizes) = icon
        .get("sizes")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|sizes| is_sizes(sizes))
    {
        checked.insert("sizes".to_owned(), Value::from(sizes));
    }
    if let Some(kind) = icon
        .get("type")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|kind| is_media_type(kind))
    {
        checked.insert("type".to_owned(), Value::from(kind));
    }
    if let Some(purpose) = icon
        .get("purpose")
        .and_then(Value::as_str)
        .map(|purpose| purpose.split_whitespace().collect::<Vec<_>>())
        .filter(|words| {
            !words.is_empty()
                && words.len() <= PURPOSES.len()
                && words.iter().all(|word| PURPOSES.contains(word))
        })
    {
        checked.insert("purpose".to_owned(), Value::from(purpose.join(" ")));
    }
    Some(Value::Object(checked))
}

/// The address of an icon as the page reaches it. A file name, or a path in the folder
/// `data/favicon`, becomes `data/favicon/<name>`, because the manifest of a generator
/// lives in that folder and the one of the page at the root of the site.
fn icon_address(src: &str) -> Option<String> {
    if let Some(rest) = src.strip_prefix("https://") {
        let fine = rest
            .chars()
            .next()
            .is_some_and(|letter| letter.is_ascii_alphanumeric() || letter == '[')
            && src.len() <= 2048
            && !src
                .chars()
                .any(|letter| letter.is_control() || letter.is_whitespace() || letter == '\\');
        return fine.then(|| src.to_owned());
    }
    let name = file_name(src).or_else(|| {
        let name = src.strip_prefix("./").unwrap_or(src);
        is_safe_name(name).then_some(name)
    })?;
    Some(format!("{FAV_ICON_ADDRESS}{name}"))
}

#[cfg(test)]
mod tests {
    use super::{color_of, file_name, icon_address};
    use serde_json::json;

    #[test]
    fn only_a_file_of_the_favicon_folder_is_read() {
        assert_eq!(
            file_name("data/favicon/site.webmanifest"),
            Some("site.webmanifest")
        );
        assert_eq!(
            file_name("/data/favicon/site.webmanifest"),
            Some("site.webmanifest")
        );
        assert_eq!(
            file_name("./data/favicon/site.webmanifest"),
            Some("site.webmanifest")
        );
        for href in [
            "data/favicon/../secret.json",
            "data/favicon/sub/site.webmanifest",
            "data/favicon/.hidden",
            "data/favicon/",
            "https://example.com/data/favicon/site.webmanifest",
            "data/userTabs/site.webmanifest",
        ] {
            assert_eq!(file_name(href), None, "{href}");
        }
    }

    #[test]
    fn icon_addresses_point_into_the_favicon_folder_or_use_https() {
        assert_eq!(icon_address("a.png").as_deref(), Some("data/favicon/a.png"));
        assert_eq!(
            icon_address("./a.png").as_deref(),
            Some("data/favicon/a.png")
        );
        assert_eq!(
            icon_address("/data/favicon/a.png").as_deref(),
            Some("data/favicon/a.png")
        );
        assert_eq!(
            icon_address("https://cdn.example.com/a.png").as_deref(),
            Some("https://cdn.example.com/a.png")
        );
        for src in [
            "../a.png",
            "sub/a.png",
            "http://x/a.png",
            "javascript:alert(1)",
            "https://",
            "//x/a.png",
            "",
        ] {
            assert_eq!(icon_address(src), None, "{src}");
        }
    }

    #[test]
    fn colors_are_hexadecimal_or_a_name() {
        for color in ["#fff", "#ffff", "#112233", "#11223344", "white"] {
            assert_eq!(color_of(&json!(color)), Some(color));
        }
        for color in ["#ff", "#gggggg", "red;}", "rgb(1,2,3)", "", "url(x)"] {
            assert_eq!(color_of(&json!(color)), None, "{color}");
        }
        assert_eq!(color_of(&json!(5)), None);
    }
}
