//! HTML pages that a tab can show, from the folder `pages` of the data folder (issue
//! #44, D-251).
//!
//! In the container image of PHP Organizr, its web server sends every file that a
//! person puts into the web folder, so a tab could show a page such as a newsletter of
//! Tautulli. Here the folder `pages` of the data folder takes that place:
//! `GET /pages/{name}` sends an HTML page, a style sheet or a picture from it, and
//! `GET /page-files` lists the HTML pages for the Tab Editor.
//!
//! An HTML page is sent only to a logged-in user, and as a page of no site, as a custom
//! HTML item of the homepage (D-61): its scripts run, but they cannot read the cookies
//! of Organizr or call its routes as the person. Because the page is of no site, the
//! browser sends no cookie when it asks for the style sheets and the pictures of the
//! page, so those are sent to everybody, as the uploaded pictures are.

use std::path::PathBuf;

use axum::Extension;
use axum::body::Body;
use axum::extract::{Path, State};
use axum::http::{HeaderValue, header};
use axum::response::Response;
use organizr_domain::GroupLevel;

use crate::caller::Caller;
use crate::envelope::Envelope;
use crate::error::ApiError;
use crate::handlers::fields::Refusal;
use crate::handlers::homepage::html::POLICY;
use crate::handlers::images::{is_safe_name, send_picture, shown_type};
use crate::state::AppState;

/// The folder of the pages in the data folder, and the start of their address.
pub(crate) const PAGES_FOLDER: &str = "pages";

/// The level a caller needs to list the pages: that of the Tab Editor.
const MANAGER: GroupLevel = GroupLevel::CO_ADMIN;

/// What a file of the folder is, by the ending of its name.
#[derive(Debug, PartialEq, Eq)]
enum Kind {
    /// An HTML page: `html` or `htm`.
    Page,
    /// A style sheet: `css`.
    StyleSheet,
    /// A picture, with its content type.
    Picture(&'static str),
}

/// The kind of a file by the ending of its name, in any letter case. Other files are
/// not sent.
fn kind(name: &str) -> Option<Kind> {
    let (_, ending) = name.rsplit_once('.')?;
    match ending.to_ascii_lowercase().as_str() {
        "html" | "htm" => Some(Kind::Page),
        "css" => Some(Kind::StyleSheet),
        _ => shown_type(name).map(Kind::Picture),
    }
}

/// The file of the folder with the given name, when the name is nothing but a name.
fn file(state: &AppState, name: &str) -> Option<PathBuf> {
    state
        .data_folder()
        .filter(|_| is_safe_name(name))
        .map(|folder| folder.join(PAGES_FOLDER).join(name))
}

/// `GET /pages/{name}`: a page of the folder, or a style sheet or a picture of a page.
pub async fn show(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
    Path(name): Path<String>,
    uri: axum::http::Uri,
) -> Result<Response, ApiError> {
    let not_found = || ApiError::NotFound {
        endpoint: uri.path().to_owned(),
        method: "GET".to_owned(),
    };
    let kind = kind(&name).ok_or_else(not_found)?;
    let file = file(&state, &name).ok_or_else(not_found)?;
    let (content_type, policy) = match kind {
        Kind::Picture(content_type) => return send_picture(&file, content_type, not_found).await,
        Kind::Page => {
            caller.require(GroupLevel::LOGGED_IN)?;
            ("text/html; charset=utf-8", Some(POLICY))
        }
        Kind::StyleSheet => ("text/css; charset=utf-8", None),
    };
    // A folder with the name of a page is no page either.
    let content = match tokio::fs::read(&file).await {
        Ok(content) => content,
        Err(error)
            if matches!(
                error.kind(),
                std::io::ErrorKind::NotFound | std::io::ErrorKind::IsADirectory
            ) || file.is_dir() =>
        {
            return Err(not_found());
        }
        Err(error) => return Err(ApiError::PagesFolder(error)),
    };
    let mut response = Response::new(Body::from(content));
    let headers = response.headers_mut();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    if let Some(policy) = policy {
        headers.insert(
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static(policy),
        );
    }
    Ok(response)
}

/// The names of the HTML pages in the folder, sorted without regard to letter case.
async fn page_names(state: &AppState) -> std::io::Result<Vec<String>> {
    let Some(folder) = state.data_folder() else {
        return Ok(Vec::new());
    };
    let mut entries = match tokio::fs::read_dir(folder.join(PAGES_FOLDER)).await {
        Ok(entries) => entries,
        // Nobody made the folder yet.
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let mut names = Vec::new();
    while let Some(entry) = entries.next_entry().await? {
        // A link to a file counts as the file, as `show` reads it.
        let is_file = tokio::fs::metadata(entry.path())
            .await
            .is_ok_and(|metadata| metadata.is_file());
        if let Some(name) = entry.file_name().to_str()
            && is_file
            && is_safe_name(name)
            && kind(name) == Some(Kind::Page)
        {
            names.push(name.to_owned());
        }
    }
    names.sort_by_cached_key(|name| name.to_ascii_lowercase());
    Ok(names)
}

/// `GET /page-files`: the names of the HTML pages of the folder, for the Tab Editor.
pub async fn list(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
) -> Result<Envelope<Vec<String>>, Refusal> {
    caller.require(MANAGER)?;
    let names = page_names(&state).await.map_err(ApiError::PagesFolder)?;
    Ok(Envelope::success(names))
}

#[cfg(test)]
mod tests {
    use super::{Kind, kind};

    #[test]
    fn a_file_is_a_page_a_style_sheet_or_a_picture_by_its_ending() {
        assert_eq!(kind("news.html"), Some(Kind::Page));
        assert_eq!(kind("OLD.HTM"), Some(Kind::Page));
        assert_eq!(kind("news.Css"), Some(Kind::StyleSheet));
        assert_eq!(kind("poster.jpg"), Some(Kind::Picture("image/jpeg")));
        assert_eq!(kind("logo.svg"), Some(Kind::Picture("image/svg+xml")));
        for name in ["script.js", "notes.txt", "html", "page.html.bak", "file"] {
            assert_eq!(kind(name), None, "{name}");
        }
    }
}
