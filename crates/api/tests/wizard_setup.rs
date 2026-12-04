//! The steps of the set-up wizard before the first account (D-211): the choice of the
//! database, and the move of a PHP Organizr install from the backup that PHP made.

#![allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "helper functions of a test file may panic; the lint settings only exempt test functions"
)]

use std::io::Write as _;
use std::path::Path;
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::http::Request;
use organizr_api::{AppState, install_files, router};
use organizr_db::Database;
use organizr_settings::Settings;
use organizr_testkit::engines::{fresh_postgres, on_each_engine};
use organizr_testkit::http::{Answer, request, send};
use organizr_testkit::{seed, state_with};
use sea_orm::ConnectionTrait as _;
use serde_json::{Value, json};
use zip::write::SimpleFileOptions;

const CONFIG: &str = include_str!("../../import/tests/fixtures/legacy/config.php");
const DATABASE: &str = include_str!("../../import/tests/fixtures/legacy/organizr.sql");

/// The application with a data folder and a key file, and its state.
fn wizard_app(database: &Database, data: &Path) -> (Router, AppState) {
    std::fs::write(data.join("secret.key"), "the key of the tests\n").expect("writable");
    let state = state_with(database, Settings::defaults())
        .with_data_folder(data.to_owned())
        .with_key_file(data.join("secret.key"));
    (
        router(state.clone()).expect("the route table is valid"),
        state,
    )
}

async fn post(app: &Router, path: &str, body: &Value) -> Answer {
    send(
        app,
        request(
            "POST",
            path,
            &[("content-type", "application/json")],
            &body.to_string(),
        ),
    )
    .await
}

fn with_code(body: &Value) -> Value {
    let mut body = body.clone();
    body.as_object_mut()
        .expect("an object")
        .insert("setupCode".to_owned(), json!(seed::SETUP_CODE));
    body
}

/// A backup as PHP Organizr makes it: the SQLite database at the top, the files of
/// `data` below it.
async fn php_backup(folder: &Path) -> Vec<u8> {
    let database = folder.join("parity.db");
    let url = format!(
        "sqlite:{}?mode=rwc",
        database.display().to_string().replace('\\', "/")
    );
    let connection = sea_orm::Database::connect(url).await.expect("a file");
    connection
        .execute_unprepared(DATABASE)
        .await
        .expect("the statements run");
    connection.close().await.expect("closes");
    let mut archive = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default();
    archive.start_file("parity.db", options).expect("an entry");
    archive
        .write_all(&std::fs::read(&database).expect("readable"))
        .expect("written");
    archive
        .start_file("config/config.php", options)
        .expect("an entry");
    archive.write_all(CONFIG.as_bytes()).expect("written");
    archive
        .start_file("userTabs/own-logo.png", options)
        .expect("an entry");
    archive
        .write_all(b"\x89PNG\r\n\x1a\nnot really")
        .expect("written");
    archive.finish().expect("closes").into_inner()
}

async fn upload(app: &Router, code: &str, file: &[u8]) -> Answer {
    let boundary = "organizr-test-boundary";
    let mut body = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"backup\"; filename=\"backup.zip\"\r\nContent-Type: application/zip\r\n\r\n"
    )
    .into_bytes();
    body.extend_from_slice(file);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    let request = Request::builder()
        .method("POST")
        .uri("/api/v2/wizard/import/upload")
        .header("host", "organizr.example.com")
        .header(
            "content-type",
            format!("multipart/form-data; boundary={boundary}"),
        )
        .header("x-setup-code", code)
        .body(Body::from(body))
        .expect("a request");
    send(app, request).await
}

#[tokio::test]
async fn wizard_tells_the_database_and_checks_the_code() {
    on_each_engine(async |database| {
        let data = tempfile::tempdir().expect("a folder");
        let (app, _) = wizard_app(database, data.path());
        let state = send(&app, request("GET", "/api/v2/wizard/database", &[], "")).await;
        assert_eq!(state.status, 200, "{}", state.body);
        assert_eq!(state.data()["fromEnvironment"], json!(false));
        assert_eq!(state.data()["chosenInWizard"], json!(false));
        assert_eq!(state.data()["setUp"], json!(false));

        let wrong = post(
            &app,
            "/api/v2/wizard/code",
            &json!({"setupCode": "AAAA-AAAA-AAAA"}),
        )
        .await;
        assert_eq!(wrong.status, 403);
        let right = post(
            &app,
            "/api/v2/wizard/code",
            &json!({"setupCode": "parktyparkty"}),
        )
        .await;
        assert_eq!(right.status, 200, "{}", right.body);

        seed::installed(database).await;
        let closed = post(&app, "/api/v2/wizard/code", &with_code(&json!({}))).await;
        assert_eq!(closed.status, 401);
    })
    .await;
}

#[tokio::test]
async fn postgres_form_is_checked_and_a_server_out_of_reach_is_named() {
    on_each_engine(async |database| {
        let data = tempfile::tempdir().expect("a folder");
        let (app, state) = wizard_app(database, data.path());
        let form = json!({"host": "127.0.0.1", "port": "1", "database": "organizr", "user": "organizr", "password": "secret-pw"});

        let without_code = post(&app, "/api/v2/wizard/database/test", &form).await;
        assert_eq!(without_code.status, 403);
        let no_host = post(
            &app,
            "/api/v2/wizard/database/test",
            &with_code(&json!({"host": "db/../x", "database": "d", "user": "u"})),
        )
        .await;
        assert_eq!(no_host.status, 422);
        assert_eq!(no_host.message(), json!("[host] must be a host name or an address"));

        let out_of_reach = post(&app, "/api/v2/wizard/database/test", &with_code(&form)).await;
        assert_eq!(out_of_reach.status, 422, "{}", out_of_reach.body);
        let message = out_of_reach.message().as_str().unwrap_or_default().to_owned();
        assert!(!message.contains("secret-pw"), "{message}");

        // A failed choice keeps nothing and does not restart.
        let chosen = post(&app, "/api/v2/wizard/database", &with_code(&form)).await;
        assert_eq!(chosen.status, 422);
        assert!(!install_files::database_url_file(data.path()).exists());
        assert!(!state.restart().is_requested());
    })
    .await;
}

#[tokio::test]
async fn database_of_the_environment_cannot_be_changed() {
    on_each_engine(async |database| {
        let data = tempfile::tempdir().expect("a folder");
        let state = state_with(database, Settings::defaults())
            .with_data_folder(data.path().to_owned())
            .with_database_from_environment(true);
        let app = router(state).expect("valid");
        let form = json!({"host": "db", "database": "d", "user": "u", "password": "p"});
        let refused = post(&app, "/api/v2/wizard/database", &with_code(&form)).await;
        assert_eq!(refused.status, 409);
        let shown = send(&app, request("GET", "/api/v2/wizard/database", &[], "")).await;
        assert_eq!(shown.data()["fromEnvironment"], json!(true));
    })
    .await;
}

/// The parts of a URL `postgres://user:password@host:port/name`.
fn parts_of(url: &str) -> Value {
    let rest = url
        .strip_prefix("postgres://")
        .or_else(|| url.strip_prefix("postgresql://"))
        .expect("a PostgreSQL URL");
    let (login, place) = rest.rsplit_once('@').expect("a login");
    let (user, password) = login.split_once(':').unwrap_or((login, ""));
    let (address, name) = place.split_once('/').expect("a database");
    let name = name.split('?').next().unwrap_or(name);
    let (host, port) = address.rsplit_once(':').unwrap_or((address, "5432"));
    json!({"host": host, "port": port, "database": name, "user": user, "password": password})
}

#[tokio::test]
async fn postgres_that_works_is_kept_and_the_server_restarts() {
    let Some(target) = fresh_postgres().await else {
        return;
    };
    let data = tempfile::tempdir().expect("a folder");
    let file = data.path().join("organizr.db");
    let current = Database::connect(&format!(
        "sqlite:{}",
        file.display().to_string().replace('\\', "/")
    ))
    .await
    .expect("SQLite opens");
    current.migrate().await.expect("migrates");
    let (app, state) = wizard_app(&current, data.path());
    let form = with_code(&parts_of(&target.url));

    let tested = post(&app, "/api/v2/wizard/database/test", &form).await;
    assert_eq!(tested.status, 200, "{}", tested.body);
    let chosen = post(&app, "/api/v2/wizard/database", &form).await;
    assert_eq!(chosen.status, 200, "{}", chosen.body);
    assert_eq!(chosen.data(), json!({"restarting": true}));
    let kept = install_files::read_database_url(data.path())
        .expect("readable")
        .expect("kept");
    assert!(kept.starts_with("postgres://"), "the URL is kept");
    tokio::time::sleep(Duration::from_millis(800)).await;
    assert!(state.restart().is_requested());

    // Going back: the file is removed. This server runs on SQLite, so it need not restart.
    let back = post(&app, "/api/v2/wizard/database", &json!({})).await;
    assert_eq!(back.status, 403);
    let request = request(
        "DELETE",
        "/api/v2/wizard/database",
        &[("content-type", "application/json")],
        &with_code(&json!({})).to_string(),
    );
    let back = send(&app, request).await;
    assert_eq!(back.status, 200, "{}", back.body);
    assert_eq!(back.data(), json!({"restarting": false}));
    assert!(!install_files::database_url_file(data.path()).exists());
    current.close().await.expect("closes");
    target.remove().await;
}

#[tokio::test]
async fn backup_of_php_is_reported_imported_and_hands_out_the_key() {
    on_each_engine(async |database| {
        let data = tempfile::tempdir().expect("a folder");
        let work = tempfile::tempdir().expect("a folder");
        let (app, state) = wizard_app(database, data.path());
        let backup = php_backup(work.path()).await;

        let wrong = upload(&app, "AAAA-AAAA-AAAA", &backup).await;
        assert_eq!(wrong.status, 403);
        assert!(!data.path().join("wizard-import").exists());
        let early = post(&app, "/api/v2/wizard/import", &with_code(&json!({}))).await;
        assert_eq!(early.status, 409, "{}", early.body);

        let report = upload(&app, seed::SETUP_CODE, &backup).await;
        assert_eq!(report.status, 200, "{}", report.body);
        assert_eq!(report.data()["dryRun"], json!(true));
        assert!(
            report.data()["counts"]["users"]
                .as_u64()
                .unwrap_or_default()
                > 0
        );
        assert!(
            report.data()["text"]
                .as_str()
                .is_some_and(|text| text.contains("Dry run"))
        );
        // The dry run wrote nothing.
        assert!(!database.install().is_done().await.expect("answers"));

        let imported = post(&app, "/api/v2/wizard/import", &with_code(&json!({}))).await;
        assert_eq!(imported.status, 200, "{}", imported.body);
        assert_eq!(imported.data()["dryRun"], json!(false));
        assert!(database.install().is_done().await.expect("answers"));
        assert!(data.path().join("userTabs/own-logo.png").is_file());
        assert!(
            !data.path().join("wizard-import").exists(),
            "the upload is removed"
        );
        let token = imported.data()["keyToken"]
            .as_str()
            .expect("a token")
            .to_owned();

        // The key file, as often as needed, until the first login.
        for _ in 0..2 {
            let key = send(
                &app,
                request(
                    "GET",
                    &format!("/api/v2/wizard/secret-key?token={token}"),
                    &[],
                    "",
                ),
            )
            .await;
            assert_eq!(key.status, 200, "{}", key.body);
            assert_eq!(key.body, "the key of the tests\n");
        }
        let wrong_token = send(
            &app,
            request("GET", "/api/v2/wizard/secret-key?token=nope", &[], ""),
        )
        .await;
        assert_eq!(wrong_token.status, 403);
        state.forget_key_download();
        let after_login = send(
            &app,
            request(
                "GET",
                &format!("/api/v2/wizard/secret-key?token={token}"),
                &[],
                "",
            ),
        )
        .await;
        assert_eq!(after_login.status, 403);

        // The install is set up: the wizard is closed.
        let again = upload(&app, seed::SETUP_CODE, &backup).await;
        assert_eq!(again.status, 401);
    })
    .await;
}

#[tokio::test]
async fn upload_that_is_no_backup_of_php_is_refused_with_a_reason() {
    on_each_engine(async |database| {
        let data = tempfile::tempdir().expect("a folder");
        let (app, _) = wizard_app(database, data.path());
        let answer = upload(&app, seed::SETUP_CODE, b"not a zip at all").await;
        assert_eq!(answer.status, 422, "{}", answer.body);
        assert!(
            answer
                .message()
                .as_str()
                .is_some_and(|message| message.contains("no zip archive")),
            "{}",
            answer.body
        );
        assert!(!data.path().join("wizard-import").exists());
    })
    .await;
}

async fn upload_picture(app: &Router, code: &str, path: &str, file: &[u8]) -> Answer {
    let boundary = "organizr-test-boundary";
    let mut body = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"path\"\r\n\r\n{path}\r\n--{boundary}\r\nContent-Disposition: form-data; name=\"picture\"; filename=\"picture.png\"\r\nContent-Type: image/png\r\n\r\n"
    )
    .into_bytes();
    body.extend_from_slice(file);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    let request = Request::builder()
        .method("POST")
        .uri("/api/v2/wizard/import/picture")
        .header("host", "organizr.example.com")
        .header(
            "content-type",
            format!("multipart/form-data; boundary={boundary}"),
        )
        .header("x-setup-code", code)
        .body(Body::from(body))
        .expect("a request");
    send(app, request).await
}

/// The backup of PHP holds only `data`: the pictures in `plugins/images` are missing.
/// The wizard names them and takes each one, and the import then copies it.
#[tokio::test]
async fn pictures_missing_from_the_backup_can_be_uploaded() {
    on_each_engine(async |database| {
        let data = tempfile::tempdir().expect("a folder");
        let work = tempfile::tempdir().expect("a folder");
        let (app, _) = wizard_app(database, data.path());
        let backup = php_backup(work.path()).await;
        let report = upload(&app, seed::SETUP_CODE, &backup).await;
        assert_eq!(report.status, 200, "{}", report.body);
        let editors = "plugins/images/groups/editors.png";
        assert!(
            report.data()["missingPictures"]
                .as_array()
                .expect("a list")
                .contains(&json!(editors)),
            "{}",
            report.body
        );

        let picture = b"\x89PNG\r\n\x1a\nthe editors";
        let wrong = upload_picture(&app, "AAAA-AAAA-AAAA", editors, picture).await;
        assert_eq!(wrong.status, 403);
        // Only a picture that the backup is missing, so no other file of the folder.
        for path in [
            "plugins/images/groups/other.png",
            "../escape.png",
            "plugins/images/tabs/../../config.php",
        ] {
            let refused = upload_picture(&app, seed::SETUP_CODE, path, picture).await;
            assert_eq!(refused.status, 422, "{path}: {}", refused.body);
        }

        let taken = upload_picture(&app, seed::SETUP_CODE, editors, picture).await;
        assert_eq!(taken.status, 200, "{}", taken.body);
        assert_eq!(taken.data()["dryRun"], json!(true));
        assert!(
            !taken.data()["missingPictures"]
                .as_array()
                .expect("a list")
                .contains(&json!(editors)),
            "{}",
            taken.body
        );

        let imported = post(&app, "/api/v2/wizard/import", &with_code(&json!({}))).await;
        assert_eq!(imported.status, 200, "{}", imported.body);
        assert_eq!(
            std::fs::read(data.path().join("userTabs/editors.png")).expect("copied"),
            picture
        );
    })
    .await;
}
