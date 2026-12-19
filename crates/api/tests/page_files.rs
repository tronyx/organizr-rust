//! The HTML pages of the folder `pages` in the data folder, which a tab can show
//! (issue #44, D-251): `GET /pages/{name}` and `GET /page-files`.

#![allow(
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    reason = "helper functions of a test file may panic; the lint settings only exempt test functions"
)]

use std::path::Path;

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use organizr_testkit::engines::on_each_engine;
use organizr_testkit::http::{Answer, As, call, send};
use organizr_testkit::seed;
use serde_json::json;

/// The start of a PNG file, and a little more.
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR-and-so-on";

const NEWSLETTER: &str = "<!doctype html><title>News</title><h1>Recently added</h1>";

/// The application with the given data folder.
fn app_in(database: &organizr_db::Database, data: &Path) -> Router {
    let state = organizr_testkit::state_with(database, organizr_testkit::installed_settings(&[]))
        .with_data_folder(data.to_owned());
    organizr_api::router(state).expect("the route table is valid")
}

/// Writes a file into the folder `pages` of the data folder.
fn page(data: &Path, name: &str, content: &[u8]) {
    let folder = data.join("pages");
    std::fs::create_dir_all(&folder).expect("the folder can be made");
    std::fs::write(folder.join(name), content).expect("the file can be written");
}

/// Asks for a path outside the API, with a cookie when one is given.
async fn get(app: &Router, path: &str, cookie: Option<&str>) -> Answer {
    let mut request = Request::builder()
        .method("GET")
        .uri(path)
        .header("host", "organizr.test");
    if let Some(cookie) = cookie {
        request = request.header("cookie", cookie);
    }
    send(
        app,
        request.body(Body::empty()).expect("the request is valid"),
    )
    .await
}

fn header(answer: &Answer, name: &str) -> Option<String> {
    answer
        .headers
        .get(name)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned)
}

#[tokio::test]
async fn html_page_is_shown_to_a_logged_in_user_in_a_sandbox() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let data = tempfile::tempdir().expect("a folder can be made");
        page(data.path(), "news.html", NEWSLETTER.as_bytes());
        page(data.path(), "Old.HTM", b"<p>old</p>");
        let app = app_in(database, data.path());
        let user = seed::logged_in(database, &app, "una", 4).await;

        let refused = get(&app, "/pages/news.html", None).await;
        assert_eq!(refused.status, StatusCode::UNAUTHORIZED, "{}", refused.body);
        assert!(!refused.body.contains("Recently added"), "{}", refused.body);

        let shown = get(&app, "/pages/news.html", Some(&user)).await;
        assert_eq!(shown.status, StatusCode::OK, "{}", shown.body);
        assert_eq!(shown.body, NEWSLETTER);
        assert_eq!(
            header(&shown, "content-type").as_deref(),
            Some("text/html; charset=utf-8")
        );
        assert_eq!(
            header(&shown, "x-content-type-options").as_deref(),
            Some("nosniff")
        );
        // A page of no site: its scripts run, but cannot act as the person.
        let policy = header(&shown, "content-security-policy").expect("a policy");
        assert!(policy.starts_with("sandbox allow-scripts "), "{policy}");
        assert!(!policy.contains("allow-same-origin"), "{policy}");
        assert!(policy.contains("frame-ancestors 'self'"), "{policy}");

        let old = get(&app, "/pages/Old.HTM", Some(&user)).await;
        assert_eq!(old.status, StatusCode::OK, "{}", old.body);
        assert_eq!(
            header(&old, "content-type").as_deref(),
            Some("text/html; charset=utf-8")
        );
    })
    .await;
}

#[tokio::test]
async fn style_sheets_and_pictures_of_a_page_are_sent_to_everybody() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let data = tempfile::tempdir().expect("a folder can be made");
        page(data.path(), "news.css", b"h1 { color: red }");
        page(data.path(), "poster.png", PNG);
        let app = app_in(database, data.path());

        // The page is a page of no site, so the browser sends no cookie with these.
        let style = get(&app, "/pages/news.css", None).await;
        assert_eq!(style.status, StatusCode::OK, "{}", style.body);
        assert_eq!(style.body, "h1 { color: red }");
        assert_eq!(
            header(&style, "content-type").as_deref(),
            Some("text/css; charset=utf-8")
        );
        assert_eq!(
            header(&style, "x-content-type-options").as_deref(),
            Some("nosniff")
        );

        let picture = get(&app, "/pages/poster.png", None).await;
        assert_eq!(picture.status, StatusCode::OK, "{}", picture.body);
        assert_eq!(
            header(&picture, "content-type").as_deref(),
            Some("image/png")
        );
        assert_eq!(
            header(&picture, "content-security-policy").as_deref(),
            Some("default-src 'none'; sandbox")
        );
    })
    .await;
}

#[tokio::test]
async fn other_files_and_other_folders_are_not_found() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let data = tempfile::tempdir().expect("a folder can be made");
        page(data.path(), "script.js", b"alert(1)");
        page(data.path(), "notes.txt", b"notes");
        page(data.path(), ".hidden.html", b"hidden");
        std::fs::create_dir_all(data.path().join("pages/sub")).expect("the folder can be made");
        std::fs::write(data.path().join("pages/sub/inner.html"), "inner")
            .expect("the file can be written");
        std::fs::write(data.path().join("secret.html"), "secret").expect("the file can be written");
        let app = app_in(database, data.path());
        let user = seed::logged_in(database, &app, "una", 4).await;

        for path in [
            "/pages/script.js",
            "/pages/notes.txt",
            "/pages/.hidden.html",
            "/pages/missing.html",
            "/pages/sub/inner.html",
            "/pages/sub",
            "/pages/..%2Fsecret.html",
            "/pages/%2E%2E%2Fsecret.html",
            "/pages/..%5Csecret.html",
            "/pages/",
        ] {
            let answer = get(&app, path, Some(&user)).await;
            assert_eq!(
                answer.status,
                StatusCode::NOT_FOUND,
                "{path}: {}",
                answer.body
            );
        }
    })
    .await;
}

#[tokio::test]
async fn admin_lists_the_html_pages_by_name() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let data = tempfile::tempdir().expect("a folder can be made");
        let app = app_in(database, data.path());

        // No folder yet: no pages.
        let none = call(&app, As::Admin, "GET", "/page-files", None).await;
        assert_eq!(none.status, StatusCode::OK, "{}", none.body);
        assert_eq!(none.data(), json!([]));

        page(data.path(), "news.html", b"news");
        page(data.path(), "Archive.HTM", b"archive");
        page(data.path(), "banner.html", b"banner");
        page(data.path(), "news.css", b"css");
        page(data.path(), ".hidden.html", b"hidden");
        std::fs::create_dir_all(data.path().join("pages/folder.html"))
            .expect("the folder can be made");

        let listed = call(&app, As::Admin, "GET", "/page-files", None).await;
        assert_eq!(listed.status, StatusCode::OK, "{}", listed.body);
        assert_eq!(
            listed.data(),
            json!(["Archive.HTM", "banner.html", "news.html"])
        );
    })
    .await;
}

#[tokio::test]
async fn only_an_admin_or_a_co_admin_lists_the_pages() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let data = tempfile::tempdir().expect("a folder can be made");
        page(data.path(), "news.html", b"news");
        let app = app_in(database, data.path());
        let co_admin = seed::logged_in(database, &app, "cora", 1).await;
        let super_user = seed::logged_in(database, &app, "sam", 2).await;

        for who in [As::Guest, As::User(&super_user)] {
            let answer = call(&app, who, "GET", "/page-files", None).await;
            assert_eq!(answer.status, StatusCode::UNAUTHORIZED, "{}", answer.body);
            assert_eq!(answer.message(), json!("Not Authorized"));
        }
        let listed = call(&app, As::User(&co_admin), "GET", "/page-files", None).await;
        assert_eq!(listed.status, StatusCode::OK, "{}", listed.body);
        assert_eq!(listed.data(), json!(["news.html"]));
    })
    .await;
}
