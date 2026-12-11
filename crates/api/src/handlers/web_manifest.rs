//! `GET /manifest.webmanifest`: the web app manifest, with which a browser installs
//! Organizr as an app (issue #30).
//!
//! PHP Organizr links the manifest of its own favicon set, or the one that the HTML of
//! the setting `favIcon` names. Here the server makes the manifest: the name is the
//! Title, and the icons are those of Organizr. When `favIcon` links a manifest in the
//! folder `data/favicon`, as a favicon generator writes it, that file is sent in its
//! place, as it is, with three changes: the addresses of the app (`id`, `start_url`,
//! `scope`) are always those of this site, the addresses in it are made addresses of the
//! page, and a part that is missing gets the built-in value. The file itself is still
//! not sent at its own address (D-93, D-246).

use axum::extract::State;
use axum::http::{HeaderValue, header};
use axum::response::{IntoResponse, Response};
use serde_json::{Map, Value, json};

use crate::fav_icon::manifest_href;
use crate::handlers::images::{FAV_ICON_FOLDER, is_safe_name};
use crate::state::AppState;

/// The name of the app when the Title is empty.
const DEFAULT_NAME: &str = "Organizr";

/// What the app is, for the install dialog of a browser.
const DEFAULT_DESCRIPTION: &str = "One start page for your home server";

/// The Titles of an install that wasn't named: the default of this application, the
/// default of PHP Organizr, and the name of an empty Title.
const DEFAULT_TITLES: [&str; 2] = ["Organizr V2", DEFAULT_NAME];

/// The background of the default theme, for the splash screen and the bar of the app.
const DEFAULT_COLOR: &str = "#1f1f1f";

/// The largest manifest of a favicon generator that is read.
const MOST_BYTES: u64 = 64 * 1024;

/// The folders of a favicon generator's manifest, from the root of the site: its
/// addresses are relative to that place, and those of the page to the root.
const FAV_ICON_FOLDERS: [&str; 2] = ["data", "favicon"];

/// The address of the folder of a favicon generator, as the links of `favIcon` write it.
const FAV_ICON_ADDRESS: &str = "data/favicon/";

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
    let body = web_manifest(&settings.title, custom);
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

/// The manifest that the page links: the one of a favicon generator as it is, with the
/// addresses of this site and the built-in values for its missing parts, or the
/// built-in one.
fn web_manifest(title: &str, custom: Option<Map<String, Value>>) -> Value {
    let mut manifest = custom.unwrap_or_default();
    move_addresses(&mut manifest);
    let title = Some(title.trim())
        .filter(|title| !title.is_empty())
        .unwrap_or(DEFAULT_NAME);
    let text = |value: Option<&Value>| {
        value
            .and_then(Value::as_str)
            .filter(|text| !text.trim().is_empty())
            .map(str::to_owned)
    };
    let name = text(manifest.get("name")).unwrap_or_else(|| title.to_owned());
    let short_name = text(manifest.get("short_name")).unwrap_or_else(|| name.clone());
    manifest.insert("name".to_owned(), Value::from(name));
    manifest.insert("short_name".to_owned(), Value::from(short_name));
    for (key, value) in [
        ("description", DEFAULT_DESCRIPTION),
        ("display", "standalone"),
        ("background_color", DEFAULT_COLOR),
        ("theme_color", DEFAULT_COLOR),
    ] {
        if manifest.get(key).is_none_or(Value::is_null) {
            manifest.insert(key.to_owned(), Value::from(value));
        }
    }
    // Demo pictures of the homepage, for the rich install dialog of a browser: only while
    // the app has the default name, as they show no install of anyone (D-247).
    let is_default_name = manifest
        .get("name")
        .and_then(Value::as_str)
        .is_some_and(|name| DEFAULT_TITLES.contains(&name));
    if is_default_name && !manifest.contains_key("screenshots") {
        manifest.insert("screenshots".to_owned(), demo_screenshots());
    }
    let has_icons = manifest
        .get("icons")
        .and_then(Value::as_array)
        .is_some_and(|icons| !icons.is_empty());
    if !has_icons {
        manifest.insert("icons".to_owned(), Value::Array(built_in_icons()));
    }
    // The app always opens this Organizr, whatever the file says.
    for key in ["id", "start_url", "scope"] {
        manifest.insert(key.to_owned(), Value::from("./"));
    }
    Value::Object(manifest)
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

/// The demo pictures of the homepage, one for a computer and one for a phone, which come
/// with the interface in `screenshots`.
fn demo_screenshots() -> Value {
    json!([
        {
            "src": "screenshots/install-wide.webp",
            "sizes": "1440x900",
            "type": "image/webp",
            "form_factor": "wide",
            "label": "The homepage of Organizr on a computer",
        },
        {
            "src": "screenshots/install-narrow.webp",
            "sizes": "412x892",
            "type": "image/webp",
            "form_factor": "narrow",
            "label": "The homepage of Organizr on a phone",
        },
    ])
}

/// Makes the addresses of a favicon generator's manifest addresses of the page: the
/// manifest lived in `data/favicon`, and the one of the page is at the root of the site.
/// These are the parts of a web app manifest that hold an address.
fn move_addresses(manifest: &mut Map<String, Value>) {
    fn each(value: Option<&mut Value>) -> impl Iterator<Item = &mut Map<String, Value>> {
        value
            .and_then(Value::as_array_mut)
            .into_iter()
            .flatten()
            .filter_map(Value::as_object_mut)
    }
    fn change(object: &mut Map<String, Value>, key: &str) {
        if let Some(Value::String(address)) = object.get_mut(key) {
            *address = site_address(address);
        }
    }
    fn change_icons(object: &mut Map<String, Value>) {
        for icon in each(object.get_mut("icons")) {
            change(icon, "src");
        }
    }
    change_icons(manifest);
    for screenshot in each(manifest.get_mut("screenshots")) {
        change(screenshot, "src");
    }
    for shortcut in each(manifest.get_mut("shortcuts")) {
        change(shortcut, "url");
        change_icons(shortcut);
    }
    for handler in each(manifest.get_mut("file_handlers")) {
        change(handler, "action");
        change_icons(handler);
    }
    for handler in each(manifest.get_mut("protocol_handlers")) {
        change(handler, "url");
    }
    if let Some(Value::Object(target)) = manifest.get_mut("share_target") {
        change(target, "action");
    }
    if let Some(Value::Object(note_taking)) = manifest.get_mut("note_taking") {
        change(note_taking, "new_note_url");
    }
}

/// An address of a favicon generator's manifest as the page reaches it. An address with
/// a scheme (`https:`, `data:`) or a host (`//`) stays as it is. A path from the root of
/// the site stays one; any other path starts in `data/favicon`. `.` and `..` are
/// resolved, and never lead above the root.
fn site_address(address: &str) -> String {
    if has_scheme(address) || address.starts_with("//") {
        return address.to_owned();
    }
    let end = address.find(['?', '#']).unwrap_or(address.len());
    let (path, rest) = address.split_at(end);
    let (mut folders, path) = match path.strip_prefix('/') {
        Some(path) => (Vec::new(), path),
        None => (FAV_ICON_FOLDERS.to_vec(), path),
    };
    let mut parts = path.split('/').collect::<Vec<_>>();
    let last = parts.pop().unwrap_or_default();
    for part in parts {
        match part {
            "." => {}
            ".." => {
                folders.pop();
            }
            folder => folders.push(folder),
        }
    }
    let file = match last {
        "." => "",
        ".." => {
            folders.pop();
            ""
        }
        file => file,
    };
    let mut changed = folders.iter().fold(String::new(), |mut changed, folder| {
        changed.push_str(folder);
        changed.push('/');
        changed
    });
    changed.push_str(file);
    if changed.is_empty() {
        changed.push_str("./");
    }
    changed.push_str(rest);
    changed
}

/// Whether an address starts with a scheme, such as `https:` or `data:`.
fn has_scheme(address: &str) -> bool {
    address.split_once(':').is_some_and(|(scheme, _)| {
        scheme
            .chars()
            .next()
            .is_some_and(|letter| letter.is_ascii_alphabetic())
            && scheme
                .chars()
                .all(|letter| letter.is_ascii_alphanumeric() || matches!(letter, '+' | '-' | '.'))
    })
}

#[cfg(test)]
mod tests {
    use super::{file_name, site_address};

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
    fn addresses_of_the_generator_manifest_become_addresses_of_the_page() {
        for (address, changed) in [
            ("a.png", "data/favicon/a.png"),
            ("./a.png", "data/favicon/a.png"),
            ("sub/./a.png", "data/favicon/sub/a.png"),
            ("/data/favicon/a.png", "data/favicon/a.png"),
            ("../../a.png", "a.png"),
            ("../../../../a.png", "a.png"),
            ("../a.png?v=2#top", "data/a.png?v=2#top"),
            ("./", "data/favicon/"),
            ("..", "data/"),
            ("../..", "./"),
            ("/", "./"),
            ("/#Plex", "./#Plex"),
            ("../../?open=%s", "./?open=%s"),
            (
                "https://cdn.example.com/a.png",
                "https://cdn.example.com/a.png",
            ),
            ("data:image/png;base64,AAAA", "data:image/png;base64,AAAA"),
            ("//cdn.example.com/a.png", "//cdn.example.com/a.png"),
            ("a:b/c", "a:b/c"),
        ] {
            assert_eq!(site_address(address), changed, "{address}");
        }
    }
}
