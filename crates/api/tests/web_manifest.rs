//! `GET /manifest.webmanifest`: the web app manifest that lets a browser install
//! Organizr (issue #30).
//!
//! The server makes it from the Title and its own icons. When the setting `favIcon` links
//! a manifest in the folder `data/favicon`, as a favicon generator writes it for PHP
//! Organizr, that file is sent instead, with the addresses of this site.

#![allow(
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    reason = "helper functions of a test file may panic; the lint settings only exempt test functions"
)]

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use organizr_testkit::engines::on_each_engine;
use organizr_testkit::http::{Answer, send};
use organizr_testkit::seed;
use serde_json::{Value, json};

async fn get(app: &Router, path: &str) -> Answer {
    let request = Request::builder()
        .method("GET")
        .uri(path)
        .header("host", "organizr.test")
        .body(Body::empty())
        .expect("the request is valid");
    send(app, request).await
}

/// The app of an install with the settings and, when given, a data folder.
fn app_with(
    database: &organizr_db::Database,
    settings: &[(&str, Value)],
    data: Option<&std::path::Path>,
) -> Router {
    let mut state =
        organizr_testkit::state_with(database, organizr_testkit::installed_settings(settings));
    if let Some(data) = data {
        state = state.with_data_folder(data.to_owned());
    }
    organizr_api::router(state).expect("the route table is valid")
}

/// The manifest that the app sends, after the checks that every answer passes.
async fn manifest(app: &Router) -> Value {
    let sent = get(app, "/manifest.webmanifest").await;
    assert_eq!(sent.status, StatusCode::OK, "{}", sent.body);
    let header = |name: &str| {
        sent.headers
            .get(name)
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned)
    };
    assert_eq!(
        header("content-type").as_deref(),
        Some("application/manifest+json")
    );
    assert_eq!(header("x-content-type-options").as_deref(), Some("nosniff"));
    // As every answer of the API: a new Title or favicon set shows at the next visit.
    assert_eq!(
        header("cache-control").as_deref(),
        Some("no-store, no-cache, must-revalidate")
    );
    serde_json::from_str(&sent.body).expect("the manifest is JSON")
}

/// The icons of Organizr itself.
fn built_in_icons() -> Value {
    json!([
        {
            "src": "plugins/images/favicon/android-chrome-192x192.png",
            "sizes": "192x192",
            "type": "image/png"
        },
        {
            "src": "plugins/images/favicon/android-chrome-512x512.png",
            "sizes": "512x512",
            "type": "image/png"
        }
    ])
}

#[tokio::test]
async fn built_in_manifest_names_the_install_and_opens_organizr_as_an_app() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let app = app_with(database, &[("title", json!("Media at home"))], None);

        assert_eq!(
            manifest(&app).await,
            json!({
                "id": "./",
                "name": "Media at home",
                "short_name": "Media at home",
                "description": "One start page for your home server",
                "start_url": "./",
                "scope": "./",
                "display": "standalone",
                "background_color": "#1f1f1f",
                "theme_color": "#1f1f1f",
                "icons": built_in_icons()
            })
        );
    })
    .await;
}

/// The demo screenshots for the rich install dialog of a browser.
fn demo_screenshots() -> Value {
    json!([
        {
            "src": "screenshots/install-wide.webp",
            "sizes": "1440x900",
            "type": "image/webp",
            "form_factor": "wide",
            "label": "The homepage of Organizr on a computer"
        },
        {
            "src": "screenshots/install-narrow.webp",
            "sizes": "412x892",
            "type": "image/webp",
            "form_factor": "narrow",
            "label": "The homepage of Organizr on a phone"
        }
    ])
}

#[tokio::test]
async fn default_title_brings_demo_screenshots_for_the_rich_install_dialog() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        // The default of a new install, the default of PHP Organizr, and an empty Title.
        for title in ["Organizr V2", "Organizr", " "] {
            let app = app_with(database, &[("title", json!(title))], None);
            assert_eq!(
                manifest(&app).await["screenshots"],
                demo_screenshots(),
                "{title}"
            );
        }
    })
    .await;
}

#[tokio::test]
async fn named_install_or_custom_screenshots_get_no_demo_screenshots() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let app = app_with(database, &[("title", json!("Media at home"))], None);
        assert_eq!(manifest(&app).await.get("screenshots"), None);

        // A generator manifest that names the app.
        let data = data_with_manifest("site.webmanifest", r#"{"name": "My Server"}"#);
        let app = app_with(
            database,
            &[
                ("title", json!("Organizr V2")),
                ("favIcon", generator_html("data/favicon/site.webmanifest")),
            ],
            Some(data.path()),
        );
        assert_eq!(manifest(&app).await.get("screenshots"), None);

        // A generator manifest with screenshots of its own keeps them.
        let data = data_with_manifest(
            "site.webmanifest",
            r#"{"screenshots": [{"src": "mine.png", "form_factor": "wide"}]}"#,
        );
        let app = app_with(
            database,
            &[
                ("title", json!("Organizr V2")),
                ("favIcon", generator_html("data/favicon/site.webmanifest")),
            ],
            Some(data.path()),
        );
        assert_eq!(
            manifest(&app).await["screenshots"],
            json!([{"src": "data/favicon/mine.png", "form_factor": "wide"}])
        );
    })
    .await;
}

#[tokio::test]
async fn empty_title_gives_the_name_organizr() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let app = app_with(database, &[("title", json!("  "))], None);

        let sent = manifest(&app).await;
        assert_eq!(sent["name"], json!("Organizr"));
        assert_eq!(sent["short_name"], json!("Organizr"));
    })
    .await;
}

/// The setting `favIcon` as a favicon generator writes it.
fn generator_html(manifest_href: &str) -> Value {
    json!(format!(
        r##"<link rel="apple-touch-icon" sizes="180x180" href="data/favicon/apple-touch-icon.png">
<link rel="icon" type="image/png" sizes="32x32" href="data/favicon/favicon-32x32.png">
<link rel="manifest" href="{manifest_href}">
<meta name="theme-color" content="#ffffff">"##
    ))
}

/// A data folder with a manifest of a favicon generator in `favicon`.
fn data_with_manifest(name: &str, content: &str) -> tempfile::TempDir {
    let data = tempfile::tempdir().expect("a folder can be made");
    let icons = data.path().join("favicon");
    std::fs::create_dir_all(&icons).expect("the folder can be made");
    std::fs::write(icons.join(name), content).expect("the file can be written");
    data
}

#[tokio::test]
async fn manifest_of_a_favicon_generator_is_sent_with_the_addresses_of_this_site() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let data = data_with_manifest(
            "site.webmanifest",
            r##"{
                "id": "https://elsewhere.example/app",
                "name": "My Server",
                "short_name": "Server",
                "description": "Everything at home",
                "start_url": "https://elsewhere.example/",
                "scope": "/",
                "display": "minimal-ui",
                "display_override": ["window-controls-overlay", "standalone"],
                "theme_color": "#112233",
                "background_color": "#445566",
                "orientation": "any",
                "categories": ["utilities"],
                "related_applications": [{"platform": "play", "id": "x"}],
                "icons": [
                    {"src": "android-chrome-192x192.png", "sizes": "192x192", "type": "image/png"},
                    {"src": "/data/favicon/android-chrome-512x512.png", "sizes": "512x512", "type": "image/png", "purpose": "any maskable"},
                    {"src": "https://cdn.example.com/icon.png", "sizes": "256x256"},
                    {"src": "./icons/../mono.png", "purpose": "monochrome"},
                    {"src": "data:image/png;base64,AAAA"}
                ],
                "screenshots": [
                    {"src": "wide.png", "sizes": "1280x720", "type": "image/png", "form_factor": "wide", "label": "Home"},
                    {"src": "../../plugins/images/narrow.png", "sizes": "720x1280", "type": "image/png"}
                ],
                "shortcuts": [
                    {"name": "Plex", "url": "../../#Plex", "icons": [{"src": "plex.png", "sizes": "96x96"}]},
                    {"name": "Settings", "short_name": "Set", "description": "The settings", "url": "/#Settings"},
                    {"name": "Elsewhere", "url": "https://elsewhere.example/"}
                ],
                "share_target": {"action": "../../share", "method": "GET", "params": {"title": "t"}},
                "protocol_handlers": [{"protocol": "web+organizr", "url": "../../?open=%s"}]
            }"##,
        );
        let app = app_with(
            database,
            &[
                ("title", json!("Media at home")),
                ("favIcon", generator_html("data/favicon/site.webmanifest")),
            ],
            Some(data.path()),
        );

        assert_eq!(
            manifest(&app).await,
            json!({
                "id": "./",
                "name": "My Server",
                "short_name": "Server",
                "description": "Everything at home",
                "start_url": "./",
                "scope": "./",
                "display": "minimal-ui",
                "display_override": ["window-controls-overlay", "standalone"],
                "theme_color": "#112233",
                "background_color": "#445566",
                "orientation": "any",
                "categories": ["utilities"],
                "related_applications": [{"platform": "play", "id": "x"}],
                "icons": [
                    {
                        "src": "data/favicon/android-chrome-192x192.png",
                        "sizes": "192x192",
                        "type": "image/png"
                    },
                    {
                        "src": "data/favicon/android-chrome-512x512.png",
                        "sizes": "512x512",
                        "type": "image/png",
                        "purpose": "any maskable"
                    },
                    {"src": "https://cdn.example.com/icon.png", "sizes": "256x256"},
                    {"src": "data/favicon/mono.png", "purpose": "monochrome"},
                    {"src": "data:image/png;base64,AAAA"}
                ],
                "screenshots": [
                    {"src": "data/favicon/wide.png", "sizes": "1280x720", "type": "image/png", "form_factor": "wide", "label": "Home"},
                    {"src": "plugins/images/narrow.png", "sizes": "720x1280", "type": "image/png"}
                ],
                "shortcuts": [
                    {"name": "Plex", "url": "./#Plex", "icons": [{"src": "data/favicon/plex.png", "sizes": "96x96"}]},
                    {"name": "Settings", "short_name": "Set", "description": "The settings", "url": "./#Settings"},
                    {"name": "Elsewhere", "url": "https://elsewhere.example/"}
                ],
                "share_target": {"action": "share", "method": "GET", "params": {"title": "t"}},
                "protocol_handlers": [{"protocol": "web+organizr", "url": "./?open=%s"}]
            })
        );
    })
    .await;
}

#[tokio::test]
async fn missing_or_empty_parts_of_a_generator_manifest_get_the_built_in_values() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        // The manifest of PHP Organizr's own favicon set has an empty name.
        let data = data_with_manifest(
            "site.webmanifest",
            r#"{"name": "", "short_name": " ", "display": "kiosk", "icons": []}"#,
        );
        let app = app_with(
            database,
            &[
                ("title", json!("Media at home")),
                ("favIcon", generator_html("/data/favicon/site.webmanifest")),
            ],
            Some(data.path()),
        );

        assert_eq!(
            manifest(&app).await,
            json!({
                "id": "./",
                "name": "Media at home",
                "short_name": "Media at home",
                "description": "One start page for your home server",
                "start_url": "./",
                "scope": "./",
                // What the file says is sent as it is, even when a browser doesn't know it.
                "display": "kiosk",
                "background_color": "#1f1f1f",
                "theme_color": "#1f1f1f",
                "icons": built_in_icons()
            })
        );
    })
    .await;
}

#[tokio::test]
async fn manifest_link_outside_the_favicon_folder_or_a_broken_file_is_not_used() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let data = data_with_manifest("site.webmanifest", r#"{"name": "My Server"}"#);
        std::fs::write(
            data.path().join("favicon").join("broken.json"),
            "{ not json",
        )
        .expect("the file can be written");
        std::fs::write(
            data.path().join("outside.webmanifest"),
            r#"{"name": "Outside"}"#,
        )
        .expect("the file can be written");
        for href in [
            "https://example.com/site.webmanifest",
            "data/favicon/../outside.webmanifest",
            "data/favicon/sub/site.webmanifest",
            "data/userTabs/site.webmanifest",
            "data/favicon/missing.webmanifest",
            "data/favicon/broken.json",
        ] {
            let app = app_with(
                database,
                &[
                    ("title", json!("Media at home")),
                    ("favIcon", generator_html(href)),
                ],
                Some(data.path()),
            );
            assert_eq!(
                manifest(&app).await["name"],
                json!("Media at home"),
                "{href}"
            );
        }
    })
    .await;
}

#[tokio::test]
async fn generator_manifest_is_still_not_sent_from_the_favicon_folder() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let data = data_with_manifest("site.webmanifest", r#"{"name": "My Server"}"#);
        let app = app_with(
            database,
            &[("favIcon", generator_html("data/favicon/site.webmanifest"))],
            Some(data.path()),
        );

        // The page links /manifest.webmanifest, which reads the file; the file itself
        // stays out of reach, as the other files of the generator.
        let answer = get(&app, "/data/favicon/site.webmanifest").await;
        assert_eq!(answer.status, StatusCode::NOT_FOUND, "{}", answer.body);
    })
    .await;
}
