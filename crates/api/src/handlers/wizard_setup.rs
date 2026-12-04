//! The steps of the set-up wizard before the first account (D-211): the choice of the
//! database, and the move of a PHP Organizr install from the backup that PHP made.
//!
//! Every route here needs the set-up code, as `POST /wizard` does, and closes once the
//! install has a user. The one exception is the download of the key file right after an
//! import, which needs the token that the import answered with instead.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

use axum::body::Body;
use axum::extract::multipart::MultipartRejection;
use axum::extract::{Multipart, Query, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use organizr_db::{Database, Engine};
use organizr_import::{ImportRequest, report::Report};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::io::AsyncWriteExt as _;

use crate::api_data::ApiData;
use crate::envelope::Envelope;
use crate::error::ApiError;
use crate::handlers::wizard::engine_name;
use crate::install_files;
use crate::php_backup::{self, LARGEST_UPLOAD};
use crate::state::AppState;
use crate::wizard_state::UploadedBackup;

/// The header that carries the set-up code of an upload, so it is checked before the body.
pub const SETUP_CODE_HEADER: &str = "x-setup-code";

/// How long a test of a database may take.
const DATABASE_TIME_LIMIT: Duration = Duration::from_secs(15);

/// How long the server tries to reach the host and port of a database.
const REACH_TIME_LIMIT: Duration = Duration::from_secs(5);

/// How long the server waits after its answer before it stops for the restart, so that
/// the answer reaches the browser.
const RESTART_DELAY: Duration = Duration::from_millis(500);

fn refused(status: StatusCode, message: impl Into<String>) -> Response {
    Envelope::error(status, message, false).into_response()
}

fn already_set_up() -> Response {
    refused(
        StatusCode::UNAUTHORIZED,
        "Endpoint disabled as database already exists",
    )
}

/// The refusal of a request of the wizard, or nothing when the install is not set up and
/// the code is right.
async fn check(state: &AppState, code: &str) -> Result<Option<Response>, ApiError> {
    if state.database().install().is_done().await? {
        return Ok(Some(already_set_up()));
    }
    if !state.setup_code().is_some_and(|known| known.matches(code)) {
        return Ok(Some(refused(
            StatusCode::FORBIDDEN,
            "Setup code is missing or wrong. The server log shows the code",
        )));
    }
    Ok(None)
}

/// `GET /wizard/database`: which database the server uses, and whether the wizard may
/// choose one. Needs no code: the engine is in `GET /status` too.
pub async fn database_state(State(state): State<AppState>) -> Result<Response, ApiError> {
    let chosen_in_wizard = state
        .data_folder()
        .is_some_and(|folder| install_files::database_url_file(folder).is_file());
    Ok(Envelope::success(json!({
        "engine": engine_name(state.database().engine()),
        "fromEnvironment": state.database_from_environment(),
        "chosenInWizard": chosen_in_wizard,
        "setUp": state.database().install().is_done().await?,
    }))
    .into_response())
}

/// `POST /wizard/code`: whether the set-up code is right, so the wizard can say so at its
/// first step.
pub async fn check_code(
    State(state): State<AppState>,
    data: ApiData,
) -> Result<Response, ApiError> {
    let code = data.text("setupCode").unwrap_or_default();
    if let Some(refusal) = check(&state, &code).await? {
        return Ok(refusal);
    }
    Ok(Envelope::success(true).into_response())
}

/// How the connection to PostgreSQL is encrypted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Encryption {
    Off,
    Require,
    Verify,
}

/// The PostgreSQL database of a form of the wizard.
#[derive(Debug)]
struct PostgresForm {
    host: String,
    port: u16,
    database: String,
    user: String,
    password: String,
    encryption: Encryption,
}

/// Each byte that is not a letter, a digit or `-._~` as `%XX`, as a URL needs it.
fn encoded(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            out.push(char::from(byte));
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

impl PostgresForm {
    /// Reads the form, or says what is missing.
    fn read(data: &ApiData) -> Result<Self, String> {
        let field = |name: &str| data.text(name).unwrap_or_default().trim().to_owned();
        let host = field("host");
        let is_host = !host.is_empty()
            && host.len() <= 253
            && host
                .chars()
                .all(|character| character.is_ascii_alphanumeric() || "-._:[]".contains(character));
        if !is_host {
            return Err("[host] must be a host name or an address".to_owned());
        }
        let port_text = field("port");
        let port = if port_text.is_empty() {
            5432
        } else {
            port_text
                .parse::<u16>()
                .ok()
                .filter(|port| *port > 0)
                .ok_or_else(|| "[port] must be a number from 1 to 65535".to_owned())?
        };
        let database = field("database");
        if database.is_empty() {
            return Err("[database] cannot be empty".to_owned());
        }
        let user = field("user");
        if user.is_empty() {
            return Err("[user] cannot be empty".to_owned());
        }
        let encryption = match field("encryption").as_str() {
            "" | "off" => Encryption::Off,
            "require" => Encryption::Require,
            "verify" => Encryption::Verify,
            _ => return Err("[encryption] must be off, require or verify".to_owned()),
        };
        Ok(Self {
            host,
            port,
            database,
            user,
            // A password keeps its spaces.
            password: data.text("password").unwrap_or_default(),
            encryption,
        })
    }

    /// The URL of the database. It holds the password.
    fn url(&self) -> String {
        // An IPv6 address stands in brackets.
        let host = if self.host.contains(':') && !self.host.starts_with('[') {
            format!("[{}]", self.host)
        } else {
            self.host.clone()
        };
        let mode = match self.encryption {
            Encryption::Off => "disable",
            Encryption::Require => "require",
            Encryption::Verify => "verify-full",
        };
        format!(
            "postgres://{}:{}@{host}:{}/{}?sslmode={mode}",
            encoded(&self.user),
            encoded(&self.password),
            self.port,
            encoded(&self.database),
        )
    }
}

/// The text of an error of the database in plain words, without the password.
fn plain_database_error(error: &str, password: &str) -> String {
    let lower = error.to_lowercase();
    let reason = if lower.contains("password authentication failed")
        || lower.contains("authentication")
    {
        "PostgreSQL refused the user name or the password"
    } else if lower.contains("does not exist") && lower.contains("database") {
        "PostgreSQL has no database of that name. Make it first, for example with POSTGRES_DB of the postgres image"
    } else if lower.contains("permission denied") {
        "the user may not create tables in that database"
    } else if lower.contains("tls") || lower.contains("ssl") || lower.contains("certificate") {
        "the encryption did not work: try another Encryption setting"
    } else if lower.contains("refused")
        || lower.contains("timed out")
        || lower.contains("lookup")
        || lower.contains("resolve")
        || lower.contains("unreachable")
        || lower.contains("no route")
    {
        "PostgreSQL cannot be reached at that host and port"
    } else {
        ""
    };
    if !reason.is_empty() {
        return reason.to_owned();
    }
    let mut text = error.to_owned();
    if !password.is_empty() {
        text = text.replace(password, "***");
    }
    format!("the database cannot be used: {text}")
}

/// Connects to the database of the form, brings its tables up to date (as every start
/// does), and checks that it holds no install. The answer is the open database, or why
/// it cannot be used.
async fn try_database(form: &PostgresForm) -> Result<Database, String> {
    // The pool of the database tries again and again when nothing answers, until its
    // time is over. A plain connection first names a wrong host or port at once.
    let host = form.host.trim_start_matches('[').trim_end_matches(']');
    match tokio::time::timeout(
        REACH_TIME_LIMIT,
        tokio::net::TcpStream::connect((host, form.port)),
    )
    .await
    {
        Ok(Ok(_)) => {}
        Ok(Err(_)) | Err(_) => {
            return Err("PostgreSQL cannot be reached at that host and port".to_owned());
        }
    }
    let url = form.url();
    let attempt = async {
        let database = Database::connect(&url)
            .await
            .map_err(|error| plain_database_error(&error.to_string(), &form.password))?;
        database
            .migrate()
            .await
            .map_err(|error| plain_database_error(&error.to_string(), &form.password))?;
        let empty = database
            .import()
            .is_possible()
            .await
            .map_err(|error| plain_database_error(&error.to_string(), &form.password))?;
        if !empty {
            return Err(
                "this database already holds an Organizr install. Use an empty database".to_owned(),
            );
        }
        Ok(database)
    };
    tokio::time::timeout(DATABASE_TIME_LIMIT, attempt)
        .await
        .unwrap_or_else(|_| Err("PostgreSQL did not answer in time".to_owned()))
}

/// The refusal when the wizard may not choose the database.
fn cannot_choose(state: &AppState) -> Option<Response> {
    if state.database_from_environment() {
        return Some(refused(
            StatusCode::CONFLICT,
            "ORGANIZR_DATABASE_URL chooses the database of this server, so the wizard cannot",
        ));
    }
    if state.data_folder().is_none() {
        return Some(refused(
            StatusCode::CONFLICT,
            "this server has no data folder to keep the choice in",
        ));
    }
    None
}

/// `POST /wizard/database/test`: checks a PostgreSQL database of the form.
pub async fn test_database(
    State(state): State<AppState>,
    data: ApiData,
) -> Result<Response, ApiError> {
    if let Some(refusal) = check(&state, &data.text("setupCode").unwrap_or_default()).await? {
        return Ok(refusal);
    }
    if let Some(refusal) = cannot_choose(&state) {
        return Ok(refusal);
    }
    let form = match PostgresForm::read(&data) {
        Ok(form) => form,
        Err(message) => return Ok(refused(StatusCode::UNPROCESSABLE_ENTITY, message)),
    };
    match try_database(&form).await {
        Ok(database) => {
            let _ = database.close().await;
            Ok(Envelope::success(true)
                .with_message("PostgreSQL can be used")
                .into_response())
        }
        Err(message) => Ok(refused(StatusCode::UNPROCESSABLE_ENTITY, message)),
    }
}

/// Asks the server to restart a moment after the answer.
fn restart_soon(state: &AppState) {
    let restart = state.restart();
    tokio::spawn(async move {
        tokio::time::sleep(RESTART_DELAY).await;
        restart.request();
    });
}

/// `POST /wizard/database`: checks the PostgreSQL database of the form, keeps it in the
/// data folder, and restarts the server on it.
pub async fn choose_database(
    State(state): State<AppState>,
    data: ApiData,
) -> Result<Response, ApiError> {
    if let Some(refusal) = check(&state, &data.text("setupCode").unwrap_or_default()).await? {
        return Ok(refusal);
    }
    if let Some(refusal) = cannot_choose(&state) {
        return Ok(refusal);
    }
    let form = match PostgresForm::read(&data) {
        Ok(form) => form,
        Err(message) => return Ok(refused(StatusCode::UNPROCESSABLE_ENTITY, message)),
    };
    let database = match try_database(&form).await {
        Ok(database) => database,
        Err(message) => return Ok(refused(StatusCode::UNPROCESSABLE_ENTITY, message)),
    };
    let _ = database.close().await;
    let Some(folder) = state.data_folder() else {
        return Ok(refused(
            StatusCode::CONFLICT,
            "this server has no data folder",
        ));
    };
    if let Err(error) = install_files::write_database_url(folder, &form.url()) {
        tracing::error!(%error, "the database that the wizard chose cannot be kept");
        return Ok(refused(
            StatusCode::INTERNAL_SERVER_ERROR,
            "the choice cannot be written to the data folder",
        ));
    }
    tracing::warn!(
        "the set-up wizard chose a PostgreSQL database; the server stops to start again on it"
    );
    restart_soon(&state);
    Ok(Envelope::success(json!({"restarting": true}))
        .with_message("Organizr starts again on PostgreSQL")
        .into_response())
}

/// `DELETE /wizard/database`: forgets the database that the wizard chose, and restarts
/// the server on the SQLite file of the data folder when it runs on that database.
pub async fn forget_database(
    State(state): State<AppState>,
    data: ApiData,
) -> Result<Response, ApiError> {
    if let Some(refusal) = check(&state, &data.text("setupCode").unwrap_or_default()).await? {
        return Ok(refusal);
    }
    if let Some(refusal) = cannot_choose(&state) {
        return Ok(refusal);
    }
    let Some(folder) = state.data_folder() else {
        return Ok(refused(
            StatusCode::CONFLICT,
            "this server has no data folder",
        ));
    };
    let had_a_choice = install_files::database_url_file(folder).is_file();
    if let Err(error) = install_files::remove_database_url(folder) {
        tracing::error!(%error, "the database that the wizard chose cannot be forgotten");
        return Ok(refused(
            StatusCode::INTERNAL_SERVER_ERROR,
            "the choice cannot be removed from the data folder",
        ));
    }
    let restarting = had_a_choice && state.database().engine() != Engine::Sqlite;
    if restarting {
        tracing::warn!(
            "the set-up wizard went back to SQLite; the server stops to start again on it"
        );
        restart_soon(&state);
    }
    Ok(Envelope::success(json!({"restarting": restarting})).into_response())
}

/// The report of an import as the wizard shows it.
fn report_json(report: &Report) -> Value {
    json!({
        "dryRun": report.dry_run,
        "counts": {
            "groups": report.groups,
            "users": report.users,
            "categories": report.categories,
            "tabs": report.tabs,
            "bookmarkCategories": report.bookmark_categories,
            "bookmarks": report.bookmarks,
            "invites": report.invites,
            "chatMessages": report.chat_messages,
            "settings": report.settings,
            "pictures": report.pictures,
            "otherFiles": report.other_files,
        },
        "sessions": report.sessions,
        "breaking": report.breaking,
        "repairs": report.repairs,
        "skipped": report.skipped,
        "legacySettings": report.legacy_settings,
        "retiredSettings": report.retired_settings,
        "tablesNotImported": report
            .tables_not_imported
            .iter()
            .map(|(table, rows)| json!({"table": table, "rows": rows}))
            .collect::<Vec<_>>(),
        "phpFiles": report.php_files,
        "missingPictures": report.missing_pictures,
        "notes": report.notes,
        "text": report.to_string(),
    })
}

/// The folder of the uploads in the data folder.
fn upload_folder(data_folder: &Path) -> PathBuf {
    data_folder.join(install_files::UPLOAD_FOLDER)
}

/// Removes an earlier upload. A missing folder is fine.
pub fn clear_uploads(data_folder: &Path) {
    install_files::clear_wizard_uploads(data_folder);
}

/// `POST /wizard/import/upload`: takes the backup of PHP Organizr in the field `backup`,
/// unpacks it, and answers the report of a dry run. The code comes in the header
/// `X-Setup-Code`, so a wrong one is refused before the body is read.
pub async fn upload_backup(
    State(state): State<AppState>,
    headers: HeaderMap,
    parts: Result<Multipart, MultipartRejection>,
) -> Result<Response, ApiError> {
    let code = headers
        .get(SETUP_CODE_HEADER)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default();
    if let Some(refusal) = check(&state, code).await? {
        return Ok(refusal);
    }
    let Some(data_folder) = state.data_folder().map(Path::to_owned) else {
        return Ok(refused(
            StatusCode::CONFLICT,
            "this server has no data folder",
        ));
    };
    let Ok(mut parts) = parts else {
        return Ok(refused(
            StatusCode::UNPROCESSABLE_ENTITY,
            "No File was uploaded",
        ));
    };
    // One upload or import at a time.
    let mut upload = state.wizard_work().upload.lock().await;
    *upload = None;
    clear_uploads(&data_folder);
    let folder = upload_folder(&data_folder);
    let archive = folder.join("backup.zip");
    let answer = match store_upload(&mut parts, &folder, &archive).await {
        Ok(Ok(())) => None,
        Ok(Err(StoredError::TooLarge)) => Some(refused(
            StatusCode::PAYLOAD_TOO_LARGE,
            "this backup is larger than 500 MB",
        )),
        Ok(Err(StoredError::Missing)) => Some(refused(
            StatusCode::UNPROCESSABLE_ENTITY,
            "No File was uploaded",
        )),
        Ok(Err(StoredError::Broken)) => Some(refused(
            StatusCode::BAD_REQUEST,
            "the upload broke off. Try again",
        )),
        Err(error) => {
            tracing::error!(%error, "an uploaded backup cannot be stored");
            Some(refused(
                StatusCode::INTERNAL_SERVER_ERROR,
                "the backup cannot be stored in the data folder",
            ))
        }
    };
    if let Some(answer) = answer {
        clear_uploads(&data_folder);
        return Ok(answer);
    }

    let root = folder.join("old");
    let unpacked = {
        let (archive, root) = (archive.clone(), root.clone());
        match tokio::task::spawn_blocking(move || php_backup::unpack(&archive, &root)).await {
            Ok(unpacked) => unpacked,
            Err(error) => {
                tracing::error!(%error, "the unpacking of a backup stopped");
                clear_uploads(&data_folder);
                return Ok(refused(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "the backup cannot be unpacked",
                ));
            }
        }
    };
    let _ = tokio::fs::remove_file(&archive).await;
    let backup = match unpacked {
        Ok(backup) => backup,
        Err(error) => {
            clear_uploads(&data_folder);
            let status = match error {
                php_backup::BackupError::Io(_) => StatusCode::INTERNAL_SERVER_ERROR,
                php_backup::BackupError::TooLarge(_) => StatusCode::PAYLOAD_TOO_LARGE,
                _ => StatusCode::UNPROCESSABLE_ENTITY,
            };
            return Ok(refused(status, error.to_string()));
        }
    };
    match dry_run(&state, &backup).await {
        Ok(report) => {
            tracing::info!("a backup of PHP Organizr was uploaded to the set-up wizard");
            *upload = Some(backup);
            Ok(Envelope::success(report_json(&report)).into_response())
        }
        Err(message) => {
            clear_uploads(&data_folder);
            Ok(refused(StatusCode::UNPROCESSABLE_ENTITY, message))
        }
    }
}

/// The largest picture that the wizard takes for one that a backup is missing.
pub const LARGEST_PICTURE: usize = 10 * 1024 * 1024;

/// `POST /wizard/import/picture`: takes a picture that the uploaded backup is missing,
/// in the field `picture`, for the path of the old install in the field `path`. The
/// backup of PHP Organizr holds only its folder `data`, so the pictures in
/// `plugins/images` are not in it. Only a path that the dry run names as missing is
/// taken. Answers the report of a new dry run.
pub async fn upload_picture(
    State(state): State<AppState>,
    headers: HeaderMap,
    parts: Result<Multipart, MultipartRejection>,
) -> Result<Response, ApiError> {
    let code = headers
        .get(SETUP_CODE_HEADER)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default();
    if let Some(refusal) = check(&state, code).await? {
        return Ok(refusal);
    }
    let upload = state.wizard_work().upload.lock().await;
    let Some(backup) = upload.as_ref() else {
        return Ok(refused(
            StatusCode::CONFLICT,
            "no backup was uploaded. Upload the backup of PHP Organizr first",
        ));
    };
    let read = match parts {
        Ok(mut parts) => read_picture(&mut parts).await,
        Err(_) => None,
    };
    let Some((path, picture)) = read else {
        return Ok(refused(
            StatusCode::UNPROCESSABLE_ENTITY,
            "No File was uploaded",
        ));
    };
    let missing = match dry_run(&state, backup).await {
        Ok(report) => report.missing_pictures,
        Err(message) => return Ok(refused(StatusCode::UNPROCESSABLE_ENTITY, message)),
    };
    // The list of the dry run holds only paths inside `plugins/images` of the install.
    if !missing.contains(&path) || !organizr_import::files::is_picture(&path) {
        return Ok(refused(
            StatusCode::UNPROCESSABLE_ENTITY,
            "the backup is not missing this picture",
        ));
    }
    let target = backup.root.join(&path);
    let written = match target.parent() {
        Some(folder) => match tokio::fs::create_dir_all(folder).await {
            Ok(()) => tokio::fs::write(&target, &picture).await,
            Err(error) => Err(error),
        },
        None => Ok(()),
    };
    if let Err(error) = written {
        tracing::error!(%error, "an uploaded picture cannot be stored");
        return Ok(refused(
            StatusCode::INTERNAL_SERVER_ERROR,
            "the picture cannot be stored in the data folder",
        ));
    }
    match dry_run(&state, backup).await {
        Ok(report) => Ok(Envelope::success(report_json(&report)).into_response()),
        Err(message) => Ok(refused(StatusCode::UNPROCESSABLE_ENTITY, message)),
    }
}

/// The fields `path` and `picture` of an upload, or `None` when one is missing or the
/// upload broke off.
async fn read_picture(parts: &mut Multipart) -> Option<(String, axum::body::Bytes)> {
    let (mut path, mut picture) = (None, None);
    while let Ok(Some(field)) = parts.next_field().await {
        match field.name() {
            Some("path") => path = Some(field.text().await.ok()?.trim().to_owned()),
            Some("picture") => picture = Some(field.bytes().await.ok()?),
            _ => {}
        }
    }
    Some((path?, picture?))
}

enum StoredError {
    TooLarge,
    Missing,
    Broken,
}

/// Writes the field `backup` of the upload to `archive` in `folder`, at most
/// [`LARGEST_UPLOAD`] bytes.
async fn store_upload(
    parts: &mut Multipart,
    folder: &Path,
    archive: &Path,
) -> std::io::Result<Result<(), StoredError>> {
    tokio::fs::create_dir_all(folder).await?;
    let mut file = tokio::fs::File::create(archive).await?;
    let mut size: u64 = 0;
    let mut found = false;
    while let Ok(Some(mut field)) = parts.next_field().await {
        if field.name() != Some("backup") {
            continue;
        }
        found = true;
        loop {
            match field.chunk().await {
                Ok(Some(chunk)) => {
                    size += chunk.len() as u64;
                    if size > LARGEST_UPLOAD {
                        return Ok(Err(StoredError::TooLarge));
                    }
                    file.write_all(&chunk).await?;
                }
                Ok(None) => break,
                Err(_) => return Ok(Err(StoredError::Broken)),
            }
        }
        break;
    }
    file.flush().await?;
    Ok(if found {
        Ok(())
    } else {
        Err(StoredError::Missing)
    })
}

fn request_of(backup: &UploadedBackup) -> ImportRequest<'_> {
    ImportRequest {
        from: &backup.root,
        database_file: Some(&backup.database_file),
    }
}

async fn dry_run(state: &AppState, backup: &UploadedBackup) -> Result<Report, String> {
    organizr_import::dry_run(request_of(backup), state.secrets())
        .await
        .map_err(|error| error.to_string())
}

/// `POST /wizard/import`: imports the backup that was uploaded into the database of the
/// server, and answers the report and the token for the download of the key file.
pub async fn run_import(
    State(state): State<AppState>,
    data: ApiData,
) -> Result<Response, ApiError> {
    if let Some(refusal) = check(&state, &data.text("setupCode").unwrap_or_default()).await? {
        return Ok(refusal);
    }
    let Some(data_folder) = state.data_folder().map(Path::to_owned) else {
        return Ok(refused(
            StatusCode::CONFLICT,
            "this server has no data folder",
        ));
    };
    let mut upload = state.wizard_work().upload.lock().await;
    let Some(backup) = upload.clone() else {
        return Ok(refused(
            StatusCode::CONFLICT,
            "no backup was uploaded. Upload the backup of PHP Organizr first",
        ));
    };
    let source = match organizr_import::read(request_of(&backup)).await {
        Ok(source) => source,
        Err(error) => return Ok(refused(StatusCode::UNPROCESSABLE_ENTITY, error.to_string())),
    };
    let report = match organizr_import::store(
        &source,
        state.database(),
        state.secrets(),
        &data_folder,
    )
    .await
    {
        Ok(report) => report,
        // The upload stays, so another try needs no new upload.
        Err(error) => {
            tracing::warn!(%error, "the import of the set-up wizard failed");
            return Ok(refused(StatusCode::UNPROCESSABLE_ENTITY, error.to_string()));
        }
    };
    *upload = None;
    clear_uploads(&data_folder);
    install_files::forget_setup_code(&data_folder);
    for problem in state.reload_settings().await? {
        tracing::warn!(%problem, "a stored setting is ignored");
    }
    tracing::info!("the set-up wizard imported a PHP Organizr install");

    // The key file can be downloaded once the import is done, until the first login.
    let token = state
        .key_file()
        .filter(|file| file.is_file())
        .and_then(|_| new_token())
        .inspect(|token| state.wizard_work().set_key_token(token));
    let mut answer = report_json(&report);
    if let Some(object) = answer.as_object_mut() {
        object.insert("keyToken".to_owned(), json!(token));
    }
    Ok(Envelope::success(answer).into_response())
}

/// A token of 32 random bytes, as hex.
fn new_token() -> Option<String> {
    let mut bytes = [0_u8; 32];
    getrandom::fill(&mut bytes).ok()?;
    Some(hex::encode(bytes))
}

#[derive(Debug, Deserialize)]
pub struct KeyQuery {
    token: Option<String>,
}

/// `GET /wizard/secret-key?token=...`: the key file, for the token that the import
/// answered with. It works until the first login or a restart.
pub async fn download_key(
    State(state): State<AppState>,
    Query(query): Query<KeyQuery>,
) -> Result<Response, ApiError> {
    let token = query.token.unwrap_or_default();
    if !state.wizard_work().key_token_matches(&token) {
        return Ok(refused(
            StatusCode::FORBIDDEN,
            "the key can be downloaded only right after the import, before the first login",
        ));
    }
    let Some(file) = state.key_file() else {
        return Ok(refused(
            StatusCode::NOT_FOUND,
            "this server keeps no key file",
        ));
    };
    let Ok(key) = tokio::fs::read(&file).await else {
        return Ok(refused(
            StatusCode::NOT_FOUND,
            "the key file cannot be read",
        ));
    };
    tracing::info!("the key file was downloaded after the import");
    Ok((
        [
            (header::CONTENT_TYPE, "application/octet-stream"),
            (
                header::CONTENT_DISPOSITION,
                "attachment; filename=\"secret.key\"",
            ),
            (header::CACHE_CONTROL, "no-store"),
        ],
        Body::from(key),
    )
        .into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_encodes_the_parts_and_names_the_encryption() {
        let form = PostgresForm {
            host: "db".to_owned(),
            port: 5432,
            database: "organizr".to_owned(),
            user: "orga nizr".to_owned(),
            password: "p@ss:w/rd".to_owned(),
            encryption: Encryption::Off,
        };
        assert_eq!(
            form.url(),
            "postgres://orga%20nizr:p%40ss%3Aw%2Frd@db:5432/organizr?sslmode=disable"
        );
        let form = PostgresForm {
            host: "::1".to_owned(),
            encryption: Encryption::Verify,
            ..form
        };
        assert!(form.url().contains("@[::1]:5432/"));
        assert!(form.url().ends_with("?sslmode=verify-full"));
    }

    #[test]
    fn database_errors_read_plainly_and_never_hold_the_password() {
        assert_eq!(
            plain_database_error(
                "error returned from database: password authentication failed for user \"x\"",
                "pw"
            ),
            "PostgreSQL refused the user name or the password"
        );
        assert!(
            plain_database_error(
                "error communicating with database: Connection refused (os error 111)",
                "pw"
            )
            .contains("cannot be reached")
        );
        let other = plain_database_error("something odd about secret-pw", "secret-pw");
        assert!(!other.contains("secret-pw"));
    }
}
