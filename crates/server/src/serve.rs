//! The `serve` command: opens the database, loads the settings and serves the API.

use std::ffi::OsString;
use std::io::IsTerminal as _;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, bail};
use organizr_api::allowed_hosts::AllowedHosts;
use organizr_api::client::TrustedProxies;
use organizr_api::install_files;
use organizr_api::log_files;
use organizr_api::{AppState, router};
use organizr_auth::secrets::SecretBox;
use organizr_db::{Database, Engine};
use organizr_settings::Settings;
use tokio::net::TcpListener;
use tracing_subscriber::filter::{FilterExt as _, filter_fn};
use tracing_subscriber::layer::SubscriberExt as _;
use tracing_subscriber::util::SubscriberInitExt as _;
use tracing_subscriber::{EnvFilter, Layer as _};

use crate::database_url;
use crate::log_file::FileLog;

/// The options of `organizr serve`. Each one can also be set in the environment.
///
/// These are the settings the application needs before it can read its database, so they
/// cannot live in the database.
#[derive(Debug, clap::Args)]
pub struct Args {
    /// The address and port to listen on.
    #[arg(long, env = "ORGANIZR_LISTEN", default_value = "0.0.0.0:8080")]
    listen: SocketAddr,

    /// The reverse proxies in front of the application: addresses and networks, separated
    /// by commas, for example `172.18.0.0/16`. The headers `X-Forwarded-For` and
    /// `X-Forwarded-Proto` are believed only from these. Without it, no proxy is trusted.
    #[arg(long, env = "ORGANIZR_TRUSTED_PROXIES", default_value = "")]
    trusted_proxies: String,

    /// The host names of Organizr, separated by commas, with a port where it matters,
    /// for example `organizr.example.com,192.168.1.10:8080`. A service address that is
    /// only a path, such as `/sonarr`, is completed with the host of a request that
    /// names one of them. Without it, such an address names no service (D-154).
    #[arg(long, env = "ORGANIZR_ALLOWED_HOSTS", default_value = "")]
    allowed_hosts: String,

    /// The address of the list of a marketplace for extensions: a JSON file. Without
    /// it, extensions are installed by hand only.
    #[arg(long, env = "ORGANIZR_EXTENSION_MARKETPLACE", default_value = "")]
    extension_marketplace: String,

    /// Whether every page runs the scripts that an Admin stores in the settings "Custom
    /// Javascript" and "Theme Javascript". Such a script runs in the session of every
    /// person who opens the page, guests on the login page too. Off unless set to `1`.
    /// The variable takes `1`, `true`, `yes` or `on`, and `0`, `false`, `no` or `off`.
    #[arg(
        long,
        env = "ORGANIZR_CUSTOM_JS",
        action = clap::ArgAction::SetTrue,
        value_parser = clap::builder::BoolishValueParser::new()
    )]
    custom_js: bool,

    /// Whether the session cookie is for the host of Organizr alone, without a domain,
    /// so that the other hosts of the domain never receive it. Forward auth for an
    /// application on another host then sees no session. Off unless set to `1`: the
    /// cookie is then set for the wider domain too, as in PHP. The variable takes the
    /// same words as `ORGANIZR_CUSTOM_JS`.
    #[arg(
        long,
        env = "ORGANIZR_SESSION_COOKIE_HOST_ONLY",
        action = clap::ArgAction::SetTrue,
        value_parser = clap::builder::BoolishValueParser::new()
    )]
    session_cookie_host_only: bool,

    #[command(flatten)]
    storage: StorageArgs,
}

/// Where the application keeps its data. `serve` and `import` share these options.
#[derive(Debug, clap::Args)]
pub struct StorageArgs {
    /// The folder for the data of the application.
    #[arg(long, env = "ORGANIZR_DATA_DIR", default_value = "data")]
    data_dir: PathBuf,

    /// The database: `sqlite:<file>` or `postgres://user:password@host/database`.
    /// Without it, the application uses the SQLite file `organizr.db` in the data folder.
    #[arg(long, env = "ORGANIZR_DATABASE_URL", hide_env_values = true)]
    database_url: Option<String>,

    /// The file that holds the database URL, such as a Docker or Compose secret. Used
    /// when no database URL is given.
    #[arg(long, env = "ORGANIZR_DATABASE_URL_FILE")]
    database_url_file: Option<PathBuf>,

    /// The file that holds the password of the PostgreSQL database, such as a Docker or
    /// Compose secret. It goes into a database URL that names a user and no password.
    #[arg(long, env = "ORGANIZR_DATABASE_PASSWORD_FILE")]
    database_password_file: Option<PathBuf>,

    /// The key that protects the stored secrets: 64 hex digits. Without it, the
    /// application uses the key file.
    #[arg(long, env = "ORGANIZR_SECRET_KEY", hide_env_values = true)]
    secret_key: Option<String>,

    /// The file that holds the key for the stored secrets. The application makes
    /// the file on its first start. Without this option, the file is `secret.key` in
    /// the data folder.
    #[arg(long, env = "ORGANIZR_SECRET_KEY_FILE")]
    secret_key_file: Option<PathBuf>,
}

impl StorageArgs {
    /// The folder for the data of the application.
    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    /// Whether the database was given (`ORGANIZR_DATABASE_URL` or
    /// `ORGANIZR_DATABASE_URL_FILE`), so the set-up wizard cannot choose it. A password
    /// file alone does not choose the database.
    pub fn database_from_environment(&self) -> bool {
        self.database_url.is_some() || self.database_url_file.is_some()
    }

    /// The database URL that was given: `ORGANIZR_DATABASE_URL` or `--database-url`, else
    /// the file of `ORGANIZR_DATABASE_URL_FILE`, with the password of
    /// `ORGANIZR_DATABASE_PASSWORD_FILE` when that is set. None when no URL was given.
    pub fn database_url(&self) -> anyhow::Result<Option<String>> {
        let url = match (&self.database_url, &self.database_url_file) {
            (Some(url), _) => url.clone(),
            (None, Some(file)) => database_url::read_url_file(file)?,
            (None, None) => return Ok(None),
        };
        self.with_password_file(url).map(Some)
    }

    /// The database URL of the install: the one that was given, else the one that the
    /// set-up wizard stored in the data folder (D-211), else none (the SQLite file of the
    /// data folder).
    pub fn chosen_database_url(&self) -> anyhow::Result<Option<String>> {
        if self.database_from_environment() {
            return self.database_url();
        }
        let stored = install_files::read_database_url(&self.data_dir).with_context(|| {
            format!(
                "cannot read {}",
                install_files::database_url_file(&self.data_dir).display()
            )
        })?;
        match stored {
            Some(url) => self.with_password_file(url).map(Some),
            None if self.database_password_file.is_some() => bail!(
                "ORGANIZR_DATABASE_PASSWORD_FILE needs a PostgreSQL database URL: set ORGANIZR_DATABASE_URL or ORGANIZR_DATABASE_URL_FILE"
            ),
            None => Ok(None),
        }
    }

    /// `url` with the password of `ORGANIZR_DATABASE_PASSWORD_FILE`, when that is set.
    fn with_password_file(&self, url: String) -> anyhow::Result<String> {
        match &self.database_password_file {
            Some(file) => {
                database_url::with_password(&url, &database_url::read_password_file(file)?)
            }
            None => Ok(url),
        }
    }

    /// The file that holds the key for the stored secrets.
    fn key_file(&self) -> PathBuf {
        self.secret_key_file
            .clone()
            .unwrap_or_else(|| self.data_dir.join(crate::secret_key::FILE_NAME))
    }

    /// What seals the stored secrets. The key file is made when it is missing.
    pub fn secrets(&self) -> anyhow::Result<SecretBox> {
        let key = crate::secret_key::load_or_create(self.secret_key.as_deref(), &self.key_file())?;
        SecretBox::new(&key).context("cannot use the key for the stored secrets")
    }

    /// A reminder to keep a copy of the key, which names where the key is.
    pub fn key_reminder(&self) -> String {
        let place = if self.secret_key.is_some() {
            "the key in ORGANIZR_SECRET_KEY".to_owned()
        } else {
            format!("the key file {}", self.key_file().display())
        };
        format!(
            "Keep a copy of {place} in a safe place apart from your backups: \
             the secrets in the database cannot be read without it."
        )
    }
}

/// The warnings and notes that the server logs as it starts.
fn log_start_notes(state: &AppState, args: &Args) {
    // The setting `trustedProxies` counts when the variable names no proxy (D-155).
    let ignore_tfa_local = state.settings().ignore_tfa_local;
    for warning in warnings_without_a_proxy(state.trusted_proxies().is_empty(), ignore_tfa_local) {
        tracing::warn!("{warning}");
    }
    if args.custom_js {
        tracing::warn!(
            "ORGANIZR_CUSTOM_JS is on: every page runs the custom JavaScript of the Admin"
        );
    }
    if args.session_cookie_host_only {
        tracing::info!(
            "ORGANIZR_SESSION_COOKIE_HOST_ONLY is on: the session cookie is for this host alone, so forward auth for other hosts sees no session"
        );
    }
}

/// Deletes the Silo pictures with names of before 0.2.5, which no page uses any more and
/// nothing else deletes. The server does not wait for this.
fn remove_old_silo_pictures(state: &AppState) {
    let Some(cache) = state.picture_cache().cloned() else {
        return;
    };
    tokio::spawn(async move {
        let removed = cache.remove_old_silo_pictures().await;
        if removed > 0 {
            tracing::info!("deleted {removed} Silo pictures that no page uses any more");
        }
    });
}

/// Runs the server until the process is asked to stop.
pub async fn run(args: Args) -> anyhow::Result<()> {
    // Before the log files, the database and the key go into the folder.
    prepare_data_dir(&args.storage.data_dir)?;
    // A backup that was uploaded to the set-up wizard and not imported does not stay (D-211).
    install_files::clear_wizard_uploads(&args.storage.data_dir);
    let log_file = start_logging(&args.storage.data_dir);

    let database = open_database(&args.storage).await?;
    let secrets = args.storage.secrets()?;
    // Settings that PHP's defaults name differently from the key that PHP reads move to
    // that key before the settings are read (D-112).
    let notes = organizr_api::adopt_renamed_settings(&database, &secrets)
        .await
        .context("cannot move the values of renamed settings")?;
    for note in &notes {
        tracing::info!("{note}");
    }
    let settings = load_settings(&database, &secrets).await?;
    let trusted_proxies: TrustedProxies = args
        .trusted_proxies
        .parse()
        .context("the list of trusted proxies is not valid")?;
    let allowed_hosts: AllowedHosts = args
        .allowed_hosts
        .parse()
        .context("the list of allowed hosts is not valid")?;
    let state = AppState::new(database.clone(), settings, secrets)
        .with_trusted_proxies(trusted_proxies)
        .with_allowed_hosts(allowed_hosts)
        // The pictures that people upload, at the place of the PHP application.
        .with_picture_folder(args.storage.data_dir.join("userTabs"))
        // The pictures of other applications that the server fetches and keeps.
        .with_picture_cache(args.storage.data_dir.join("cache"))
        .with_data_folder(args.storage.data_dir.clone())
        .with_key_file(args.storage.key_file())
        .with_database_from_environment(args.storage.database_from_environment())
        .with_custom_js(args.custom_js)
        .with_session_cookie_host_only(args.session_cookie_host_only);
    log_start_notes(&state, &args);
    // The log file follows the `logLevel` and `maxLogFiles` settings from now on.
    log_file.follow(state.settings_watch());
    #[cfg(feature = "wasm-plugins")]
    let state = state.with_extension_marketplace(&args.extension_marketplace);
    #[cfg(not(feature = "wasm-plugins"))]
    if !args.extension_marketplace.is_empty() {
        tracing::warn!("this server was built without extensions, so the marketplace is not used");
    }
    let state = with_setup_code_when_needed(state, &database, &args.storage.data_dir).await?;
    remove_old_silo_pictures(&state);
    // The jobs of the application run in a task of their own, which ends with the server.
    let scheduler = tokio::spawn(crate::scheduler::run(state.clone()));
    // The streams of the chat end when the server stops, so that they do not hold it.
    let chat_hub = std::sync::Arc::clone(state.chat_hub());
    // The set-up wizard can ask the server to stop, so that it starts again on the
    // database that the wizard chose (D-211).
    let restart = state.restart();
    // A blocked address gets only its page, before anything else answers (D-239).
    let blocked =
        axum::middleware::from_fn_with_state(state.clone(), organizr_api::blocked::refuse_blocked);
    let head = page_head(&state);
    // A request for a file of the web interface is answered before it reaches the API.
    let app = router(state)
        .context("the route table is not valid")?
        .layer(axum::middleware::from_fn_with_state(
            head,
            crate::web::serve_files,
        ))
        .layer(blocked)
        // The files of the web interface get a request id too. The router keeps this one.
        .layer(axum::middleware::from_fn(organizr_api::request_id::assign))
        // Only Organizr itself may put an answer of the server in a frame.
        .layer(axum::middleware::from_fn(crate::web::guard_frames));

    let listener = TcpListener::bind(args.listen)
        .await
        .with_context(|| format!("cannot listen on {}", args.listen))?;
    // The address of the socket, not the one asked for: with port 0, the system picks it.
    let address = listener
        .local_addr()
        .context("the address of the server cannot be read")?;
    tracing::info!(%address, version = env!("CARGO_PKG_VERSION"), "Organizr is listening");

    // The address of each connection goes to the application, which needs it to decide
    // whether a forwarding header can be believed.
    crate::connections::serve(
        listener,
        app,
        crate::connections::Limits::of_this_process(),
        {
            let restart = restart.clone();
            async move {
                tokio::select! {
                    () = stop_requested() => {}
                    () = restart.wait() => {}
                }
                chat_hub.close();
            }
        },
    )
    .await
    .context("the server stopped with an error")?;

    tracing::info!("Organizr is stopping");
    scheduler.abort();
    let closed = database
        .close()
        .await
        .context("the database did not close cleanly");
    log_file.flush(LAST_LINES);
    closed?;
    exit_for_a_restart(&restart);
    Ok(())
}

/// Ends the process when the set-up wizard asked for a restart. A container restarts the
/// server with its restart policy. The code is not 0, so a policy that restarts only after
/// a failure restarts it too.
fn exit_for_a_restart(restart: &organizr_api::wizard_state::Restart) {
    if restart.is_requested() {
        eprintln!(
            "Organizr stopped so that it starts again on the database that the set-up wizard chose. \
             If it does not start again by itself, start it."
        );
        std::process::exit(RESTART_EXIT_CODE);
    }
}
/// The state with the set-up code, when the install is not set up yet.
async fn with_setup_code_when_needed(
    mut state: AppState,
    database: &Database,
    data_dir: &Path,
) -> anyhow::Result<AppState> {
    let is_set_up = database
        .install()
        .is_done()
        .await
        .context("cannot read whether the install is set up")?;
    if !is_set_up {
        // The code goes to the log on purpose: only the person who runs the server can
        // read it there, and the set-up wizard asks for it. It is kept in the data folder
        // until the install is set up, so the restart for the database that the wizard
        // chose keeps it (D-211).
        let code = install_files::setup_code(data_dir).context("cannot make the set-up code")?;
        tracing::warn!(
            "this install is not set up; the set-up wizard asks for the set-up code {code}"
        );
        state = state.with_setup_code(code);
    }
    Ok(state)
}

/// The exit code with which the server stops for the restart that the set-up wizard asks
/// for: `EX_TEMPFAIL` of `sysexits.h`, "try again".
const RESTART_EXIT_CODE: i32 = 75;

/// What the log tells at the start when no reverse proxy is trusted, neither by
/// `ORGANIZR_TRUSTED_PROXIES` nor by the setting `trustedProxies`. Then the forwarding
/// headers are ignored, so the server cannot know that a browser came over HTTPS, nor
/// who the caller behind a proxy is.
fn warnings_without_a_proxy(
    no_proxy_is_trusted: bool,
    ignore_tfa_local: bool,
) -> Vec<&'static str> {
    if !no_proxy_is_trusted {
        return Vec::new();
    }
    let mut warnings = vec![
        "no reverse proxy is trusted, so forwarding headers are ignored: behind a proxy \
         over HTTPS, the login cookies are not marked Secure. If a proxy is in front, add \
         it to ORGANIZR_TRUSTED_PROXIES or to the trusted proxies of the settings.",
    ];
    if ignore_tfa_local {
        warnings.push(
            "ignoreTFALocal is on and no reverse proxy is trusted: behind a proxy that \
             sends no X-Forwarded-For header, every caller has the local address of the \
             proxy and logs in without the second factor.",
        );
    }
    warnings
}

/// Whether the log lines get color: only on a terminal, and only when `NO_COLOR` is unset
/// or empty (<https://no-color.org/>). `docker logs` and log collectors get plain text.
pub fn use_color(is_terminal: bool, no_color: Option<OsString>) -> bool {
    is_terminal && no_color.is_none_or(|value| value.is_empty())
}

/// How long the server waits at the end for the last lines of the log file.
const LAST_LINES: Duration = Duration::from_secs(2);

/// Writes log lines to the standard output, and to the log file of the day in the folder
/// `logs` of the data folder. `ORGANIZR_LOG` sets the level of the standard output, for
/// example `debug` or `organizr_api=debug,info`. The default is `info`. The `logLevel`
/// setting sets the level of the file.
fn start_logging(data_dir: &Path) -> FileLog {
    let filter = EnvFilter::try_from_env("ORGANIZR_LOG").unwrap_or_else(|_| EnvFilter::new("info"));
    let (log_file, file_layer) = FileLog::start(log_files::folder(data_dir));
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::fmt::layer()
                .with_ansi(use_color(
                    std::io::stdout().is_terminal(),
                    std::env::var_os("NO_COLOR"),
                ))
                .with_filter(filter.and(filter_fn(crate::log_file::may_reach_the_output))),
        )
        .with(file_layer.with_filter(filter_fn(crate::log_file::may_reach_the_file)))
        .init();
    log_file
}

/// The user that runs the server in the container image (`USER` of docker/Dockerfile).
const IMAGE_USER: u32 = 65_532;

/// Makes the data folder when it is missing, and makes sure that the server can write to
/// it. Without this check, a folder that belongs to another user stops the server later
/// with an error of SQLite that does not name the cause.
pub fn prepare_data_dir(data_dir: &Path) -> anyhow::Result<()> {
    let hint = || {
        format!(
            "The user that runs Organizr must be able to write to it. In the container \
             image that is the user {IMAGE_USER}: give it the folder on the host, for \
             example with `chown -R {IMAGE_USER}:{IMAGE_USER} /path/on/the/host`."
        )
    };
    std::fs::create_dir_all(data_dir).with_context(|| {
        format!(
            "cannot make the data folder {}. {}",
            data_dir.display(),
            hint()
        )
    })?;
    let probe = data_dir.join(format!(".organizr-write-test-{}", std::process::id()));
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe)
        .and_then(|_| std::fs::remove_file(&probe))
        .with_context(|| {
            format!(
                "cannot write to the data folder {}. {}",
                data_dir.display(),
                hint()
            )
        })
}

/// Opens the database and brings its schema up to date.
pub async fn open_database(args: &StorageArgs) -> anyhow::Result<Database> {
    let chosen_by_wizard = !args.database_from_environment();
    let url = if let Some(url) = args.chosen_database_url()? {
        if chosen_by_wizard {
            tracing::info!(
                "the database is the one that the set-up wizard chose ({})",
                install_files::DATABASE_URL_FILE
            );
        }
        url
    } else {
        std::fs::create_dir_all(&args.data_dir).with_context(|| {
            format!("cannot create the data folder {}", args.data_dir.display())
        })?;
        default_database_url(&args.data_dir)
    };

    // The URL can hold a password, so it is not put into an error or a log line.
    let database = Database::connect(&url)
        .await
        .context("cannot open the database")?;
    database
        .migrate()
        .await
        .context("cannot bring the database schema up to date")?;

    let engine = match database.engine() {
        Engine::Sqlite => "SQLite",
        Engine::Postgres => "PostgreSQL",
    };
    tracing::info!(engine, "the database is ready");
    Ok(database)
}

/// The URL of the SQLite file in the data folder.
fn default_database_url(data_dir: &Path) -> String {
    let file = data_dir.join("organizr.db");
    format!("sqlite:{}", file.display().to_string().replace('\\', "/"))
}

/// Reads the settings. A stored entry that cannot be used is logged and left at its default.
pub async fn load_settings(database: &Database, secrets: &SecretBox) -> anyhow::Result<Settings> {
    let (settings, problems) = organizr_api::stored_settings(database, secrets)
        .await
        .context("cannot read the settings")?;
    for problem in &problems {
        tracing::warn!(%problem, "a stored setting is ignored");
    }
    Ok(settings)
}

/// Completes when the process is asked to stop: Ctrl-C, or the terminate signal that
/// `docker stop` sends.
async fn stop_requested() {
    let interrupt = async {
        if let Err(error) = tokio::signal::ctrl_c().await {
            tracing::warn!(%error, "cannot wait for Ctrl-C");
            std::future::pending::<()>().await;
        }
    };

    #[cfg(unix)]
    let terminate = async {
        use tokio::signal::unix::{SignalKind, signal};
        match signal(SignalKind::terminate()) {
            Ok(mut stream) => {
                stream.recv().await;
            }
            Err(error) => {
                tracing::warn!(%error, "cannot wait for the terminate signal");
                std::future::pending::<()>().await;
            }
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = interrupt => {}
        () = terminate => {}
    }
}

/// The Title and the Description of the settings, with which the page names the install
/// (issue #32).
fn page_head(state: &AppState) -> crate::web::PageHead {
    let state = state.clone();
    crate::web::PageHead::new(move || {
        let settings = state.settings();
        (settings.title.clone(), settings.description.clone())
    })
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use clap::Parser;

    use super::{
        Args, default_database_url, prepare_data_dir, use_color, warnings_without_a_proxy,
    };

    #[test]
    fn the_log_has_color_only_on_a_terminal_without_no_color() {
        use std::ffi::OsString;
        assert!(use_color(true, None));
        assert!(use_color(true, Some(OsString::new())));
        assert!(!use_color(true, Some(OsString::from("1"))));
        assert!(!use_color(false, None));
        assert!(!use_color(false, Some(OsString::from("1"))));
    }

    /// The options of `organizr serve`, as a command of their own.
    #[derive(Debug, Parser)]
    struct Serve {
        #[command(flatten)]
        args: Args,
    }

    #[test]
    fn scripts_of_the_admin_are_off_unless_the_operator_turns_them_on() {
        let parsed = |words: &[&str]| {
            Serve::try_parse_from(words)
                .unwrap_or_else(|error| panic!("{error}"))
                .args
                .custom_js
        };
        // The test does not read the environment: no `ORGANIZR_CUSTOM_JS` is set there.
        assert!(!parsed(&["serve"]));
        assert!(parsed(&["serve", "--custom-js"]));
    }

    #[test]
    fn session_cookie_is_for_the_wider_domain_unless_the_operator_says_otherwise() {
        let parsed = |words: &[&str]| {
            Serve::try_parse_from(words)
                .unwrap_or_else(|error| panic!("{error}"))
                .args
                .session_cookie_host_only
        };
        // The test does not read the environment: no such variable is set there.
        assert!(!parsed(&["serve"]));
        assert!(parsed(&["serve", "--session-cookie-host-only"]));
    }

    #[test]
    fn key_reminder_names_where_the_key_is() {
        let reminder = |words: &[&str]| {
            Serve::try_parse_from(words)
                .unwrap_or_else(|error| panic!("{error}"))
                .args
                .storage
                .key_reminder()
        };
        let file = Path::new("/config").join("secret.key");

        assert!(
            reminder(&["serve", "--data-dir", "/config"])
                .starts_with(&format!("Keep a copy of the key file {} ", file.display()))
        );
        assert!(
            reminder(&["serve", "--secret-key-file", "/run/secrets/organizr_key"])
                .contains("the key file /run/secrets/organizr_key in a safe place")
        );
        assert!(
            reminder(&["serve", "--secret-key", &"0".repeat(64)])
                .starts_with("Keep a copy of the key in ORGANIZR_SECRET_KEY ")
        );
    }

    /// The storage options of `words`, with the data folder `data`.
    fn storage(data: &Path, words: &[&str]) -> super::StorageArgs {
        let mut all = vec!["serve", "--data-dir", data.to_str().expect("a path")];
        all.extend_from_slice(words);
        Serve::try_parse_from(all)
            .unwrap_or_else(|error| panic!("{error}"))
            .args
            .storage
    }

    #[test]
    fn database_url_can_come_from_a_file() {
        let dir = tempfile::tempdir().expect("a folder");
        let file = dir.path().join("organizr_db_url");
        std::fs::write(&file, "postgres://organizr:secret@database:5432/organizr\n").unwrap();
        let args = storage(dir.path(), &["--database-url-file", file.to_str().unwrap()]);

        assert!(args.database_from_environment());
        assert_eq!(
            args.chosen_database_url().unwrap().as_deref(),
            Some("postgres://organizr:secret@database:5432/organizr")
        );
        assert_eq!(
            args.database_url().unwrap().as_deref(),
            Some("postgres://organizr:secret@database:5432/organizr")
        );
    }

    #[test]
    fn database_url_variable_wins_over_the_url_file_and_the_wizard() {
        let dir = tempfile::tempdir().expect("a folder");
        let file = dir.path().join("organizr_db_url");
        std::fs::write(&file, "postgres://from-file@database/organizr").unwrap();
        std::fs::write(
            dir.path().join("database.url"),
            "postgres://from-wizard@database/organizr",
        )
        .unwrap();

        let args = storage(
            dir.path(),
            &[
                "--database-url",
                "postgres://from-variable@database/organizr",
                "--database-url-file",
                file.to_str().unwrap(),
            ],
        );
        assert_eq!(
            args.chosen_database_url().unwrap().as_deref(),
            Some("postgres://from-variable@database/organizr")
        );
        let args = storage(dir.path(), &["--database-url-file", file.to_str().unwrap()]);
        assert_eq!(
            args.chosen_database_url().unwrap().as_deref(),
            Some("postgres://from-file@database/organizr")
        );
        let args = storage(dir.path(), &[]);
        assert!(!args.database_from_environment());
        assert_eq!(
            args.chosen_database_url().unwrap().as_deref(),
            Some("postgres://from-wizard@database/organizr")
        );
    }

    #[test]
    fn database_url_file_that_cannot_be_read_stops_the_start() {
        let dir = tempfile::tempdir().expect("a folder");
        let missing = dir.path().join("missing");
        let args = storage(
            dir.path(),
            &["--database-url-file", missing.to_str().unwrap()],
        );
        let error = format!("{:#}", args.chosen_database_url().unwrap_err());
        assert!(
            error.contains("cannot read the database URL file"),
            "{error}"
        );
    }

    #[test]
    fn database_password_can_come_from_a_file() {
        let dir = tempfile::tempdir().expect("a folder");
        let password = dir.path().join("organizr_db_password");
        std::fs::write(&password, "p@ss word\n").unwrap();
        let args = storage(
            dir.path(),
            &[
                "--database-url",
                "postgres://organizr@database:5432/organizr",
                "--database-password-file",
                password.to_str().unwrap(),
            ],
        );
        let expected = "postgres://organizr:p%40ss%20word@database:5432/organizr";
        assert_eq!(
            args.chosen_database_url().unwrap().as_deref(),
            Some(expected)
        );
        assert_eq!(args.database_url().unwrap().as_deref(), Some(expected));

        // It goes with the URL file and with the URL of the wizard too.
        let url = dir.path().join("organizr_db_url");
        std::fs::write(&url, "postgres://organizr@database/organizr").unwrap();
        let args = storage(
            dir.path(),
            &[
                "--database-url-file",
                url.to_str().unwrap(),
                "--database-password-file",
                password.to_str().unwrap(),
            ],
        );
        assert_eq!(
            args.chosen_database_url().unwrap().as_deref(),
            Some("postgres://organizr:p%40ss%20word@database/organizr")
        );
        std::fs::write(
            dir.path().join("database.url"),
            "postgres://organizr@database/wizard",
        )
        .unwrap();
        let args = storage(
            dir.path(),
            &["--database-password-file", password.to_str().unwrap()],
        );
        assert!(
            !args.database_from_environment(),
            "a password alone does not choose the database"
        );
        assert_eq!(
            args.chosen_database_url().unwrap().as_deref(),
            Some("postgres://organizr:p%40ss%20word@database/wizard")
        );
    }

    #[test]
    fn database_password_file_without_a_postgres_url_stops_the_start() {
        let dir = tempfile::tempdir().expect("a folder");
        let password = dir.path().join("organizr_db_password");
        std::fs::write(&password, "secret-password").unwrap();
        let args = storage(
            dir.path(),
            &["--database-password-file", password.to_str().unwrap()],
        );
        let error = format!("{:#}", args.chosen_database_url().unwrap_err());
        assert!(
            error.contains("ORGANIZR_DATABASE_PASSWORD_FILE needs"),
            "{error}"
        );
        assert!(!error.contains("secret-password"), "{error}");
    }

    #[test]
    fn missing_trusted_proxy_is_told_once_with_what_it_costs() {
        // With a trusted proxy, nothing is told.
        assert_eq!(warnings_without_a_proxy(false, false), Vec::<&str>::new());
        assert_eq!(warnings_without_a_proxy(false, true), Vec::<&str>::new());
        // Without one, the cookies lose the Secure flag behind a proxy over HTTPS.
        let cookies = warnings_without_a_proxy(true, false);
        assert_eq!(cookies.len(), 1);
        assert!(cookies[0].contains("Secure"), "{}", cookies[0]);
        assert!(
            cookies[0].contains("ORGANIZR_TRUSTED_PROXIES"),
            "{}",
            cookies[0]
        );
        // With `ignoreTFALocal` on, every caller may also skip the second factor.
        let both = warnings_without_a_proxy(true, true);
        assert_eq!(both.len(), 2);
        assert!(both[1].contains("ignoreTFALocal"), "{}", both[1]);
    }

    #[test]
    fn default_database_is_a_file_in_the_data_folder() {
        assert_eq!(
            default_database_url(Path::new("/config")),
            "sqlite:/config/organizr.db"
        );
        assert_eq!(
            default_database_url(Path::new("data")),
            "sqlite:data/organizr.db"
        );
    }

    #[test]
    fn data_folder_is_made_and_left_without_the_test_file() {
        let parent = tempfile::tempdir().expect("a folder");
        let data = parent.path().join("data");

        prepare_data_dir(&data).expect("the folder can be used");

        assert!(data.is_dir());
        let left: Vec<_> = std::fs::read_dir(&data).expect("readable").collect();
        assert_eq!(left.len(), 0, "the test file is removed");
    }

    #[cfg(unix)]
    #[test]
    fn data_folder_that_the_server_cannot_write_to_stops_it_with_the_reason() {
        use std::os::unix::fs::PermissionsExt;

        let data = tempfile::tempdir().expect("a folder");
        let read_only = std::fs::Permissions::from_mode(0o555);
        std::fs::set_permissions(data.path(), read_only).expect("permissions can be set");

        let error = prepare_data_dir(data.path()).expect_err("the folder is read-only");
        let text = format!("{error:#}");

        std::fs::set_permissions(data.path(), std::fs::Permissions::from_mode(0o755))
            .expect("permissions can be set back");
        assert!(text.contains("cannot write to the data folder"), "{text}");
        assert!(text.contains("65532"), "{text}");
    }

    #[test]
    fn windows_paths_are_written_with_forward_slashes() {
        assert_eq!(
            default_database_url(Path::new(r"C:\Organizr\data")),
            "sqlite:C:/Organizr/data/organizr.db"
        );
    }
}
