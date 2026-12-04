//! The HTTP API of Organizr: router, response envelope, extractors, error type and handlers.

pub mod allowed_hosts;
pub mod api_data;
pub mod backup;
pub mod caller;
pub mod client;
pub mod cookie_domain;
pub mod cookies;
pub mod cron;
pub mod device_cookie;
pub mod envelope;
pub mod error;
pub mod fav_icon;
mod handlers;
pub mod install_files;
pub mod log_files;
pub mod look;
pub mod php_backup;
pub mod php_json;
pub mod php_url;
pub mod picture_cache;
pub mod ping;
mod renamed_settings;
pub mod request_id;
mod router;
mod same_origin;
pub mod silo_refusals;
pub mod slim_route;
mod state;
pub mod update_check;
pub mod wizard_state;

pub use crate::handlers::backups::create_backup;
pub use crate::renamed_settings::adopt_renamed_settings;
pub use crate::router::{API_BASE, router};
pub use crate::state::{AppState, SettingsWatch, stored_settings};
pub use crate::update_check::check_for_update;
