//! The Rust application must answer the recorded requests as the PHP application did.
//!
//! Each test replays one group of `parity/cases` on every database engine. See
//! `organizr_testkit::replay` for what a replay compares and how a difference is allowed.

#![allow(
    clippy::expect_used,
    reason = "helper functions of a test file may panic; the lint settings only exempt test functions"
)]

use organizr_db::{Database, Engine};
use organizr_testkit::engines::on_each_engine;
use organizr_testkit::replay::Replay;
use organizr_testkit::{NO_LOGIN_LIMIT, app, installed_app, installed_app_with, seed};
use serde_json::{Value, json};

/// The differences that every status answer has.
fn status_differences(replay: Replay, case: &str, database: &Database) -> Replay {
    // There is no PHP, so the PHP version has a fixed value.
    let replay = replay.deviation("D-21", case, "/response/data/php", json!("n/a"));
    // The answer names the database engine, which the set-up wizard cannot choose.
    let engine = match database.engine() {
        Engine::Sqlite => "sqlite",
        Engine::Postgres => "postgresql",
    };
    let replay = replay.deviation_adds("D-46", case, "/response/data", "database", json!(engine));
    if cfg!(windows) {
        replay.environment(
            "the recording was made on Linux and this test runs on Windows",
            case,
            "/response/data/os",
            json!("win"),
        )
    } else {
        replay
    }
}

/// The switches of the links of the login page (D-216) and the text of the page for a new
/// password (D-237), which PHP writes into the page.
fn login_page_differences(replay: Replay, case: &str) -> Replay {
    let replay =
        ["hideRegistration", "disableRecoverPass"]
            .into_iter()
            .fold(replay, |replay, key| {
                replay.deviation_adds(
                    "D-216",
                    case,
                    "/response/data/settings/login",
                    key,
                    json!(false),
                )
            });
    replay.deviation_adds(
        "D-237",
        case,
        "/response/data/settings/login",
        "customForgotPassText",
        json!(""),
    )
}

/// The parts of a launch answer that only Admins and Co-Admins get filled: what the last
/// version check found (D-23), and the group of the settings that opens first (D-241).
fn admin_launch_parts(replay: Replay, case: &str) -> Replay {
    // What the last version check found, for Admins and Co-Admins (D-23).
    let update = if ["launch_as_admin", "launch_with_tabs"].contains(&case) {
        json!({
            "current": env!("CARGO_PKG_VERSION"),
            "latest": null,
            "updateAvailable": false,
            "releaseUrl": null,
        })
    } else {
        Value::Null
    };
    let replay = replay.deviation_adds("D-23", case, "/response/data", "update", update);
    // Which group of the settings opens first, for Admins and Co-Admins (D-241).
    let first_group = if ["launch_as_admin", "launch_with_tabs"].contains(&case) {
        json!(5)
    } else {
        json!("")
    };
    replay.deviation_adds(
        "D-241",
        case,
        "/response/data/settings/misc",
        "defaultSettingsTab",
        first_group,
    )
}

/// The differences that every launch answer has.
fn launch_differences(replay: Replay, case: &str) -> Replay {
    let replay = seerr_names(replay, case);
    let version = json!(env!("CARGO_PKG_VERSION"));
    let mut replay = replay
        // There is no PHP, so the PHP version and the PHP user have fixed values.
        .deviation("D-21", case, "/response/data/status/php", json!("n/a"))
        .deviation("D-21", case, "/response/data/status/php_user", json!("n/a"))
        .environment(
            "the recording was made with Organizr 2.1.5000; this is another version",
            case,
            "/response/data/version",
            version.clone(),
        )
        .environment(
            "the recording was made with Organizr 2.1.5000; this is another version",
            case,
            "/response/data/status/version",
            version,
        )
        // The switch for the scripts of the Admin, and the checked icon links (D-93).
        .deviation_adds(
            "D-93",
            case,
            "/response/data/appearance",
            "customJsEnabled",
            json!(false),
        )
        .deviation_adds(
            "D-93",
            case,
            "/response/data/appearance",
            "favIcons",
            json!([]),
        );
    if cfg!(windows) {
        replay = replay.environment(
            "the recording was made on Linux and this test runs on Windows",
            case,
            "/response/data/status/os",
            json!("win"),
        );
    }
    // The recording of a group that changed no setting has these lists in the order of
    // the default settings.
    if UNSORTED_LAUNCHES.contains(&case) {
        for list in ["settings/homepage/refresh", "plugins", "plugins/includes"] {
            replay = replay.deviation_sorts_keys("D-50", case, &format!("/response/data/{list}"));
        }
    }
    // The login page and the logout read the settings of the OpenID Connect login here.
    let replay = replay.deviation_adds(
        "D-88",
        case,
        "/response/data/settings/login",
        "oidc",
        json!({"enabled": false, "autoRedirect": "", "logoutURL": ""}),
    );
    let replay = login_page_differences(replay, case);
    let replay = admin_launch_parts(replay, case);
    // The look that applies to the caller: every recorded install has the default theme
    // and style, and no recorded caller chose a look (D-125).
    let replay = replay.deviation_adds(
        "D-125",
        case,
        "/response/data",
        "look",
        json!({"layout": "og", "theme": "Organizr", "colorSet": "dark", "source": "default"}),
    );
    // The switch and the level of the Plex Libraries plugin of this application (D-121).
    // A launch whose lists D-50 sorts gets them added as they are; the sort places them.
    let plugin_keys = [
        (
            "/response/data/plugins",
            "PLEXLIBRARIES-enabled",
            json!(false),
        ),
        (
            "/response/data/plugins/includes",
            "PLEXLIBRARIES-Auth-include",
            json!("4"),
        ),
    ];
    let sorted_later = UNSORTED_LAUNCHES.contains(&case);
    let replay = plugin_keys
        .into_iter()
        .fold(replay, |replay, (pointer, key, value)| {
            if sorted_later {
                replay.deviation_adds("D-121", case, pointer, key, value)
            } else {
                replay.deviation_adds_in_order("D-121", case, pointer, key, value)
            }
        });
    let replay = own_item_differences(replay, case, sorted_later);
    // The switches of Shuck Stop, which was removed (D-116).
    let replay = SHUCK_STOP_SWITCHES.iter().fold(replay, |replay, key| {
        replay.deviation_without("D-116", case, &format!("/response/data/plugins/{key}"))
    });
    let replay = without_removed_settings(replay, case);
    // There is no configuration file whose path could be sent.
    replay.deviation_without("D-29", case, "/response/data/status/userConfigPath")
}

/// The settings that were removed (D-236), where a launch lists them.
fn without_removed_settings(replay: Replay, case: &str) -> Replay {
    organizr_settings::REMOVED_SETTINGS
        .iter()
        .filter_map(|key| launch_place(key).map(|place| format!("{place}/{key}")))
        .fold(replay, |replay, pointer| {
            replay.deviation_without("D-236", case, &pointer)
        })
}

/// Where a launch lists a setting: the settings of the plugins that end in `-include`,
/// the places of the homepage items, and the refresh times.
fn launch_place(key: &str) -> Option<&'static str> {
    if key.contains("-include") {
        Some("/response/data/plugins/includes")
    } else if key.starts_with("homepageOrder") {
        Some("/response/data/settings/homepage/order")
    } else if key.ends_with("Refresh") || key.ends_with("RefreshTimeout") {
        Some("/response/data/settings/homepage/refresh")
    } else {
        None
    }
}

/// The keys of Overseerr in a launch, which have the name Seerr here (D-225): its settings
/// and its parts of the homepage and the single sign-on.
fn seerr_names(replay: Replay, case: &str) -> Replay {
    let renames: Vec<(&str, &str)> = organizr_settings::RENAMED_SETTINGS
        .into_iter()
        .filter(|(php, _)| php.to_lowercase().contains("overseerr"))
        .chain([("overseerr", "seerr")])
        .collect();
    replay.deviation_renames_keys("D-225", case, &renames)
}

/// The Netronome item of this application in a launch (D-128): its time between two
/// loads, and its place after the places of PHP.
fn netronome_differences(replay: Replay, case: &str, sorted_later: bool) -> Replay {
    let refresh = "/response/data/settings/homepage/refresh";
    let (key, value) = ("homepageNetronomeRefresh", json!("300000"));
    let replay = if sorted_later {
        replay.deviation_adds("D-128", case, refresh, key, value)
    } else {
        replay.deviation_adds_in_order("D-128", case, refresh, key, value)
    };
    replay.deviation_adds(
        "D-128",
        case,
        "/response/data/settings/homepage/order",
        "homepageOrderNetronome",
        json!("49"),
    )
}

/// The homepage items of this application in a launch: Netronome (D-128), `GeoMetrikks`
/// (D-215), Shelfmark (D-227), Quven (D-228), Silo (D-229) and Radarr Recommendations
/// (D-252).
fn own_item_differences(replay: Replay, case: &str, sorted_later: bool) -> Replay {
    let replay = netronome_differences(replay, case, sorted_later);
    let replay = geometrikks_differences(replay, case, sorted_later);
    let replay = shelfmark_differences(replay, case, sorted_later);
    let replay = quven_differences(replay, case, sorted_later);
    let replay = silo_differences(replay, case);
    radarr_recommendations_differences(replay, case, sorted_later)
}

/// The Radarr Recommendations item of this application in a launch (D-252): its time
/// between two loads, and its place after the places of PHP.
fn radarr_recommendations_differences(replay: Replay, case: &str, sorted_later: bool) -> Replay {
    let refresh = "/response/data/settings/homepage/refresh";
    let (key, value) = ("homepageRadarrRecommendationsRefresh", json!("3600000"));
    let replay = if sorted_later {
        replay.deviation_adds("D-252", case, refresh, key, value)
    } else {
        replay.deviation_adds_in_order("D-252", case, refresh, key, value)
    };
    replay.deviation_adds(
        "D-252",
        case,
        "/response/data/settings/homepage/order",
        "homepageOrderRadarrRecommendations",
        json!("55"),
    )
}

/// The Shelfmark item of this application in a launch (D-227): its time between two loads,
/// and its place after the places of PHP.
fn shelfmark_differences(replay: Replay, case: &str, sorted_later: bool) -> Replay {
    let refresh = "/response/data/settings/homepage/refresh";
    let (key, value) = ("homepageShelfmarkRefresh", json!("10000"));
    let replay = if sorted_later {
        replay.deviation_adds("D-227", case, refresh, key, value)
    } else {
        replay.deviation_adds_in_order("D-227", case, refresh, key, value)
    };
    replay.deviation_adds(
        "D-227",
        case,
        "/response/data/settings/homepage/order",
        "homepageOrdershelfmark",
        json!("51"),
    )
}

/// The Quven item of this application in a launch (D-228): its time between two loads, and
/// its place after the places of PHP.
fn quven_differences(replay: Replay, case: &str, sorted_later: bool) -> Replay {
    let refresh = "/response/data/settings/homepage/refresh";
    let (key, value) = ("homepageQuvenRefresh", json!("10000"));
    let replay = if sorted_later {
        replay.deviation_adds("D-228", case, refresh, key, value)
    } else {
        replay.deviation_adds_in_order("D-228", case, refresh, key, value)
    };
    replay.deviation_adds(
        "D-228",
        case,
        "/response/data/settings/homepage/order",
        "homepageOrderquven",
        json!("52"),
    )
}

/// The `GeoMetrikks` item of this application in a launch (D-215): its time between two
/// loads, and its place after the places of PHP.
fn geometrikks_differences(replay: Replay, case: &str, sorted_later: bool) -> Replay {
    let refresh = "/response/data/settings/homepage/refresh";
    let (key, value) = ("homepageGeoMetrikksRefresh", json!("60000"));
    let replay = if sorted_later {
        replay.deviation_adds("D-215", case, refresh, key, value)
    } else {
        replay.deviation_adds_in_order("D-215", case, refresh, key, value)
    };
    replay.deviation_adds(
        "D-215",
        case,
        "/response/data/settings/homepage/order",
        "homepageOrderGeoMetrikks",
        json!("50"),
    )
}

/// The Silo items of this application in a launch (D-229): their places after the places
/// of PHP. They share the times between two loads of the other media servers. The single
/// sign-on to Silo is listed with the other applications for the Debug Area (D-231).
fn silo_differences(replay: Replay, case: &str) -> Replay {
    let order = "/response/data/settings/homepage/order";
    [
        ("homepageOrdersilonowplaying", json!("53")),
        ("homepageOrdersilorecent", json!("54")),
    ]
    .into_iter()
    .fold(replay, |replay, (key, value)| {
        replay.deviation_adds("D-229", case, order, key, value)
    })
    .deviation_adds(
        "D-231",
        case,
        "/response/data/settings/sso",
        "silo",
        json!({"enabled": false, "cookie": false, "url": false}),
    )
}

/// The switches of Shuck Stop that PHP lists among the switches of the plugins.
const SHUCK_STOP_SWITCHES: [&str; 2] = ["SHUCKSTOP-enabled", "SHUCKSTOP-cron-run-enabled"];

/// The settings of Shuck Stop of PHP's defaults, which were removed with it (D-116).
const SHUCK_STOP_SETTINGS: [&str; 14] = [
    "SHUCKSTOP-enabled",
    "SHUCKSTOP-cron-run-enabled",
    "SHUCKSTOP-cron-run-schedule",
    "SHUCKSTOP-emails",
    "SHUCKSTOP-easystore",
    "SHUCKSTOP-my-book",
    "SHUCKSTOP-elements",
    "SHUCKSTOP-8",
    "SHUCKSTOP-10",
    "SHUCKSTOP-12",
    "SHUCKSTOP-14",
    "SHUCKSTOP-16",
    "SHUCKSTOP-18",
    "SHUCKSTOP-20",
];

/// The launch cases that were recorded before PHP wrote its configuration file anew.
const UNSORTED_LAUNCHES: [&str; 5] = [
    "launch_before_the_set_up",
    "launch_as_guest",
    "launch_as_guest_with_a_trailing_slash",
    "launch_as_admin",
    "launch_with_cookies_of_other_services",
];

/// Where the launch answer holds the tables of the PHP application, for an admin.
const SCHEMA: &str = "/response/data/settings/misc/schema";

/// The switches of a tab that PHP sends as `null` when they were never set. Here a
/// switch is 0 or 1.
const TAB_SWITCHES: [&str; 4] = ["splash", "ping", "timeout", "preload"];

/// The cookie difference that every answer has: there is no PHP session.
fn without_php_session(replay: Replay) -> Replay {
    replay.without_cookie("D-27", "PHPSESSID")
}

#[tokio::test]
async fn fresh_install_answers_like_php() {
    on_each_engine(async |database| {
        let mut replay = without_php_session(Replay::group("fresh_install"));
        for case in [
            "status",
            "status_before_the_set_up",
            "status_after_the_set_up",
        ] {
            replay = status_differences(replay, case, database);
        }
        // The admin sees no token, and which session is the one of the request (D-18).
        // The only session is the one that the set-up started.
        let me = "me_after_the_set_up";
        let session = "/response/data/tokenList/0";
        replay = replay
            .deviation("D-18", me, "/response/data/token", Value::Null)
            .deviation("D-18", me, &format!("{session}/token"), Value::Null)
            .deviation_adds("D-18", me, session, "current", json!(true));

        for case in [
            "launch_before_the_set_up",
            "launch_as_guest",
            "launch_as_guest_with_a_trailing_slash",
            "launch_as_admin",
            "launch_with_cookies_of_other_services",
        ] {
            replay = launch_differences(replay, case);
        }
        // The set-up of this application starts a new install on the modern layout (D-125).
        for case in [
            "launch_as_guest",
            "launch_as_guest_with_a_trailing_slash",
            "launch_as_admin",
            "launch_with_cookies_of_other_services",
        ] {
            replay = replay.deviation(
                "D-125",
                case,
                "/response/data/look",
                json!({"layout": "modern", "theme": "organizr", "colorSet": "dark", "source": "default"}),
            );
        }
        // The case sends `connect.sid`, the cookie of a Seerr session, which PHP never
        // sees. Here the launch data says that the browser has it (D-222).
        replay = replay.deviation(
            "D-222",
            "launch_with_cookies_of_other_services",
            "/response/data/settings/sso/seerr/cookie",
            json!(true),
        );
        // The admin in the launch answer, as in `me_after_the_set_up` (D-18).
        let launch = "launch_as_admin";
        let session = "/response/data/user/tokenList/0";
        replay = replay
            .deviation("D-18", launch, "/response/data/user/token", Value::Null)
            .deviation("D-18", launch, &format!("{session}/token"), Value::Null)
            .deviation_adds("D-18", launch, session, "current", json!(true))
            // PHP sends the SQL text of its tables to an admin.
            .deviation("D-50", launch, SCHEMA, json!([]));
        // The one tab an admin sees after the set-up is "Settings". The set-up of PHP
        // leaves its switches empty (`null`). Here a switch is on or off.
        for switch in TAB_SWITCHES {
            replay = replay.deviation(
                "D-28",
                launch,
                &format!("/response/data/tabs/0/{switch}"),
                json!(0),
            );
        }

        // The application starts on a database without an install. The recorded
        // requests carry the set-up code of the test applications, which PHP ignores.
        replay.run(&app(database)).await;
    })
    .await;
}

#[tokio::test]
async fn basic_routes_answer_like_php() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let replay = Replay::group("basics");
        let replay = status_differences(replay, "status", database);
        let replay = status_differences(replay, "status_with_trailing_slash", database);
        let replay = without_php_session(replay);

        replay.run(&app(database)).await;
    })
    .await;
}

#[tokio::test]
async fn login_answers_like_php() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let replay = without_php_session(Replay::group("login"));
        // The group fails more logins from one address than the login limit allows. PHP
        // has no limit on the server; the group `lockout` is about the limit.
        let app = installed_app_with(database, &[("loginAttempts", json!(NO_LOGIN_LIMIT))]);

        replay.run(&app).await;
    })
    .await;
}

#[tokio::test]
async fn logout_answers_like_php() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let replay = without_php_session(Replay::group("logout"));

        replay.run(&installed_app(database)).await;
    })
    .await;
}

#[tokio::test]
async fn session_routes_answer_like_php() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        seed::wizard_session(database).await;
        let mut replay = without_php_session(Replay::group("session"));
        // Session 1 is the one of the set-up wizard, 2 is browser A and 3 is browser B.
        //
        // `GET /token/me` holds no token, and says which session is the one of the
        // request. PHP shows the tokens of all sessions of the user.
        for (case, sessions, current) in [
            ("me_in_browser_a", 3, 1),
            ("me_in_browser_a_after_the_delete", 2, 1),
        ] {
            replay = replay.deviation("D-18", case, "/response/data/token", Value::Null);
            for index in 0..sessions {
                let entry = format!("/response/data/tokenList/{index}");
                replay = replay
                    .deviation("D-18", case, &format!("{entry}/token"), Value::Null)
                    .deviation_adds("D-18", case, &entry, "current", json!(index == current));
            }
        }
        // `POST /token/validate` gives back the token that the caller sent, but not the
        // tokens of the other sessions of the user.
        for case in [
            "validate_token_in_the_query",
            "validate_token_in_a_form",
            "validate_token_of_another_browser",
        ] {
            for index in [0, 2] {
                let token = format!("/response/data/tokenList/{index}/token");
                replay = replay.deviation("D-02", case, &token, Value::Null);
            }
        }

        replay.run(&installed_app(database)).await;
    })
    .await;
}

#[tokio::test]
async fn login_limit_answers_like_php() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        // PHP remembers a lock-out in a cookie of the browser. Here the server remembers.
        let replay =
            without_php_session(Replay::group("lockout")).without_cookie("D-04", "lockout");

        replay.run(&installed_app(database)).await;
    })
    .await;
}

#[tokio::test]
async fn api_key_answers_like_php() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let replay = without_php_session(Replay::group("api_key"));

        replay.run(&installed_app(database)).await;
    })
    .await;
}

#[tokio::test]
async fn registration_answers_like_php() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        // The registration password of the recording, stored as the set-up stores it.
        let hash = organizr_auth::password::hash("let-new-users-in")
            .expect("the registration password can be hashed");
        let app = installed_app_with(database, &[("registrationPassword", json!(hash.expose()))]);
        let replay = without_php_session(Replay::group("register"));

        replay.run(&app).await;
    })
    .await;
}

/// The local address of the recorded tab "Local" as the list of tabs shows it to a
/// script with the API key. `komga` is the value of the cookie `komga_token`.
fn placeholders_filled_in(komga: &str) -> String {
    format!(
        "http://organizr.test/Organizr API/organizr api//Admin/0/{komga}/{{other}}/organizr.test"
    )
}

#[tokio::test]
async fn tab_routes_answer_like_php() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let mut replay = without_php_session(Replay::group("tabs"));

        // Every answer that shows a tab whose switches were never set.
        for case in [
            "tabs",
            "tab",
            "tab_with_a_leading_zero_in_the_id",
            "added_tab",
            "tab_with_spaces_cut_off",
            "tab_with_numbers_as_text",
            "tab_with_placeholders",
            "tab_with_true_and_false",
            "tab_from_a_form",
            "tab_with_null_for_address_and_image",
            "tabs_after_adding",
            "tabs_with_a_komga_cookie",
            "tab_with_html_in_the_name",
            "tab_with_changed_texts",
            "tabs_after_changing_the_default",
            "tab_changed_to_null",
            "tabs_after_ordering",
            "tabs_after_deleting",
        ] {
            replay = replay.deviation_for_nulls("D-28", case, &TAB_SWITCHES, json!(0));
        }
        replay = replay
            // PHP asks a guest for the form key first. Here a request that does not come
            // from another site goes on to the check of the level.
            .deviation(
                "D-03",
                "add_as_guest",
                "/response/message",
                json!("Not Authorized"),
            )
            // Text is stored as it was sent, not with HTML entities.
            .deviation(
                "D-24",
                "tab_with_html_in_the_name",
                "/response/data/name",
                json!("A & <b>"),
            )
            // The local address of the tab "Local" holds every placeholder.
            // `{username_lower}` gives the name in lower case here.
            .deviation(
                "D-47",
                "tabs_after_adding",
                "/response/data/tabs/6/url_local",
                json!(placeholders_filled_in("")),
            )
            .deviation(
                "D-47",
                "tabs_with_a_komga_cookie",
                "/response/data/tabs/6/url_local",
                json!(placeholders_filled_in("komga-value")),
            )
            .deviation(
                "D-47",
                "tabs_after_changing_the_default",
                "/response/data/tabs/6/url_local",
                json!(placeholders_filled_in("")),
            )
            .deviation(
                "D-47",
                "tabs_after_ordering",
                "/response/data/tabs/1/url_local",
                json!(placeholders_filled_in("")),
            )
            .deviation(
                "D-47",
                "tabs_after_deleting",
                "/response/data/tabs/1/url_local",
                json!(placeholders_filled_in("")),
            )
            // The same tab in the menu of the script with the API key.
            .deviation(
                "D-47",
                "launch_with_tabs",
                "/response/data/tabs/4/url_local",
                json!(placeholders_filled_in("")),
            )
            .deviation(
                "D-47",
                "launch_with_tabs",
                "/response/data/tabs/4/access_url",
                json!(placeholders_filled_in("")),
            );
        replay = replay.deviation("D-50", "launch_with_tabs", SCHEMA, json!([]));
        for case in ["launch_with_tabs_as_guest", "launch_with_tabs"] {
            replay = launch_differences(replay, case).deviation_for_nulls(
                "D-28",
                case,
                &TAB_SWITCHES,
                json!(0),
            );
        }

        replay.run(&installed_app(database)).await;
    })
    .await;
}

#[tokio::test]
async fn category_routes_answer_like_php() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let mut replay = without_php_session(Replay::group("categories"));

        // The list of categories is the list of the tab editor. It shows the two tabs of
        // the set-up, whose switches were never set.
        for case in [
            "categories",
            "categories_after_adding",
            "categories_with_html_in_a_name",
            "categories_after_changing_the_default",
            "categories_after_changing",
            "categories_after_ordering",
            "categories_after_cleaning_up",
        ] {
            replay = replay.deviation_for_nulls("D-28", case, &TAB_SWITCHES, json!(0));
        }
        replay = replay
            // PHP asks a guest for the form key first. Here a request that does not come
            // from another site goes on to the check of the level.
            .deviation(
                "D-03",
                "add_as_guest",
                "/response/message",
                json!("Not Authorized"),
            )
            // Text is stored as it was sent, not with HTML entities.
            .deviation(
                "D-24",
                "categories_with_html_in_a_name",
                "/response/data/categories/8/category",
                json!("A & <b>"),
            );

        replay.run(&installed_app(database)).await;
    })
    .await;
}

/// The name and the picture of the group that the recorder adds with markup in both, as
/// this application stores them: as they were sent.
const MARKUP_NAME: &str = "<b>Bold</b> & co";
const MARKUP_IMAGE: &str = "a&b.png";

#[tokio::test]
async fn group_routes_answer_like_php() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        // The recorder runs this group after the group `register`.
        seed::registered_users(database).await;
        let mut replay = without_php_session(Replay::group("groups"))
            // PHP asks a guest for the form key first. Here a request that does not come
            // from another site goes on to the check of the level.
            .deviation(
                "D-03",
                "add_as_guest",
                "/response/message",
                json!("Not Authorized"),
            )
            // A user that was never locked has `null` in PHP.
            .deviation_for_nulls("D-52", "groups_with_users", &["locked"], json!(0))
            // In PHP a new default group leaves the old one as a second default group.
            .deviation(
                "D-51",
                "groups_after_adding_a_default",
                "/response/data/4/default",
                json!(0),
            );
        // The hash of a password does not leave the server.
        replay = replay.deviation_hides("D-05", "groups_with_users", &["password"]);
        // Text is stored as it was sent, not with HTML entities.
        for (case, place) in [
            ("groups_after_adding", 10),
            ("groups_after_adding_a_default", 10),
            ("groups_after_the_default_is_back", 10),
            ("groups_after_a_new_default", 10),
            ("groups_after_changing", 10),
            ("groups_after_deleting", 9),
        ] {
            let group = format!("/response/data/{place}");
            replay = replay
                .deviation("D-24", case, &format!("{group}/group"), json!(MARKUP_NAME))
                .deviation("D-24", case, &format!("{group}/image"), json!(MARKUP_IMAGE));
        }

        replay.run(&installed_app(database)).await;
    })
    .await;
}

/// The cases of the group `users` whose answer shows users.
const CASES_WITH_USERS: [&str; 12] = [
    "users",
    "users_with_groups",
    "user",
    "user_added",
    "user_added_with_more_fields",
    "users_after_adding",
    "user_after_own_changes",
    "user_locked",
    "users_after_changing",
    "co_admin_lists_the_users",
    "users_at_the_end",
    "user_deleted",
];

/// The picture of "zoe" after the clean-up of the recorder, which PHP stores with an
/// HTML entity.
const ZOE_IMAGE: &str =
    "https://www.gravatar.com/avatar/76cec4168e20ad317a8afb3a81ae3fce?s=100&d=mm";

#[tokio::test]
async fn user_routes_answer_like_php() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        // The recorder runs this group after the group `register`.
        seed::registered_users(database).await;
        // A new password set with the API key ends the sessions of the user (D-146). In
        // PHP the session of the jar went on, so the replay logs that browser in again.
        let replay = Replay::group("users")
            // A new password of the own account needs the current one (D-185);
            // tests/users.rs of the API holds the refusals.
            .deviation_sends(
                "D-185",
                "change_own_password",
                "currentPassword",
                json!(seed::ZOE_PASSWORD),
            )
            .deviation_logs_in_after(
                "D-146",
                "change_password",
                "abe",
                json!({"username": "abel", "password": "a new password of abe"}),
            );
        let mut replay = without_php_session(replay);
        for case in CASES_WITH_USERS {
            // The answer for a user that does not exist has no user in it.
            if case == "user_deleted" {
                continue;
            }
            replay = replay
                // The hash of a password does not leave the server.
                .deviation_hides("D-05", case, &["password"]);
            // A user that was never locked has `null` in PHP. One case shows a locked user
            // alone.
            if case != "user_locked" {
                replay = replay.deviation_for_nulls("D-52", case, &["locked"], json!(0));
            }
        }
        // Text is stored as it was sent, not with HTML entities.
        for case in ["users_after_changing", "co_admin_lists_the_users"] {
            replay = replay.deviation("D-24", case, "/response/data/6/image", json!("<b>.png"));
        }
        replay = replay.deviation(
            "D-24",
            "users_at_the_end",
            "/response/data/2/image",
            json!(ZOE_IMAGE),
        );

        replay.run(&installed_app(database)).await;
    })
    .await;
}

/// The keys of the PHP configuration that are no settings here: the version of the
/// configuration file, and where and how PHP finds its database.
const PHP_ONLY_CONFIG: [&str; 8] = [
    "configVersion",
    "dbHost",
    "dbLocation",
    "dbName",
    "dbPassword",
    "dbUsername",
    "driver",
    "organizrHash",
];

/// The settings of the homepage items of this application that PHP has not: `GeoMetrikks`
/// (D-215), Silo (D-229) and Radarr Recommendations (D-252).
fn own_item_settings(replay: Replay, case: &str, data: &str) -> Replay {
    let replay = silo_settings(geometrikks_settings(replay, case, data), case, data);
    radarr_recommendations_settings(replay, case, data)
}

/// The settings of the Radarr Recommendations item, which this application has and PHP
/// does not (D-252).
fn radarr_recommendations_settings(mut replay: Replay, case: &str, data: &str) -> Replay {
    for (key, value) in [
        ("homepageOrderRadarrRecommendations", json!("55")),
        ("homepageRadarrRecommendationsActionAuth", json!("1")),
        ("homepageRadarrRecommendationsAuth", json!("1")),
        ("homepageRadarrRecommendationsEnabled", json!(false)),
        ("homepageRadarrRecommendationsInstall", json!("")),
        ("homepageRadarrRecommendationsLimit", json!("20")),
        ("homepageRadarrRecommendationsQualityProfile", json!("")),
        ("homepageRadarrRecommendationsRefresh", json!("3600000")),
        ("homepageRadarrRecommendationsRootFolder", json!("")),
        ("homepageRadarrRecommendationsSearch", json!(true)),
        (
            "homepageRadarrRecommendationsHeader",
            json!("Recommendations"),
        ),
    ] {
        replay = replay.deviation_adds_in_order("D-252", case, data, key, value);
    }
    replay
}

/// The settings of the Silo item (D-229) and of single sign-on to Silo (D-231), which this
/// application has and PHP does not.
fn silo_settings(mut replay: Replay, case: &str, data: &str) -> Replay {
    for (key, value) in [
        ("homepageOrdersilonowplaying", json!("53")),
        ("homepageOrdersilorecent", json!("54")),
        ("homepageSiloAuth", json!("1")),
        ("homepageSiloEnabled", json!(false)),
        ("homepageSiloLink", json!("http://hostname:port/item/{id}")),
        ("homepageSiloRecent", json!(false)),
        ("homepageSiloRecentAuth", json!("1")),
        ("homepageSiloStreams", json!(false)),
        ("homepageSiloStreamsAuth", json!("1")),
        ("siloDisableCertCheck", json!(false)),
        ("siloToken", json!("")),
        ("siloURL", json!("")),
        ("siloUseCustomCertificate", json!(false)),
    ] {
        replay = replay.deviation_adds_in_order("D-229", case, data, key, value);
    }
    // The switch of single sign-on to Silo (D-231).
    replay.deviation_adds_in_order("D-231", case, data, "ssoSilo", json!(false))
}

/// The settings of the `GeoMetrikks` item, which this application has and PHP does not
/// (D-215).
fn geometrikks_settings(mut replay: Replay, case: &str, data: &str) -> Replay {
    for (key, value) in [
        ("geoMetrikksApiKey", json!("")),
        ("geoMetrikksDisableCertCheck", json!(false)),
        ("geoMetrikksURL", json!("")),
        ("geoMetrikksUseCustomCertificate", json!(false)),
        ("homepageGeoMetrikksAuth", json!("1")),
        ("homepageGeoMetrikksCrowdsec", json!(false)),
        ("homepageGeoMetrikksEnabled", json!(false)),
        ("homepageGeoMetrikksHeader", json!("GeoMetrikks")),
        ("homepageGeoMetrikksHeaderToggle", json!(true)),
        ("homepageGeoMetrikksIngestion", json!(false)),
        ("homepageGeoMetrikksInstances", json!(false)),
        ("homepageGeoMetrikksOrigin", json!(true)),
        ("homepageGeoMetrikksPerformance", json!(true)),
        ("homepageGeoMetrikksRefresh", json!("60000")),
        ("homepageGeoMetrikksStatus", json!(true)),
        ("homepageGeoMetrikksTraffic", json!(true)),
        ("homepageGeoMetrikksWindow", json!("24h")),
        ("homepageOrderGeoMetrikks", json!("50")),
    ] {
        replay = replay.deviation_adds_in_order("D-215", case, data, key, value);
    }
    replay
}

/// The settings of the Shelfmark item, which this application has and PHP does not
/// (D-227).
fn shelfmark_settings(mut replay: Replay, case: &str, data: &str) -> Replay {
    for (key, value) in [
        ("homepageOrdershelfmark", json!("51")),
        ("homepageShelfmarkAuth", json!("1")),
        ("homepageShelfmarkCombine", json!(false)),
        ("homepageShelfmarkEnabled", json!(false)),
        ("homepageShelfmarkRefresh", json!("10000")),
        ("homepageShelfmarkShowType", json!(true)),
        ("shelfmarkDisableCertCheck", json!(false)),
        ("shelfmarkToken", json!("")),
        ("shelfmarkURL", json!("")),
        ("shelfmarkUseCustomCertificate", json!(false)),
    ] {
        replay = replay.deviation_adds_in_order("D-227", case, data, key, value);
    }
    replay
}

/// The settings of the Quven item, which this application has and PHP does not (D-228).
fn quven_settings(mut replay: Replay, case: &str, data: &str) -> Replay {
    for (key, value) in [
        ("homepageOrderquven", json!("52")),
        ("homepageQuvenAuth", json!("1")),
        ("homepageQuvenEnabled", json!(false)),
        ("homepageQuvenRefresh", json!("10000")),
        ("homepageQuvenStatistics", json!(true)),
        ("homepageQuvenStreams", json!(true)),
        ("quvenDisableCertCheck", json!(false)),
        ("quvenToken", json!("")),
        ("quvenURL", json!("")),
        ("quvenUseCustomCertificate", json!(false)),
    ] {
        replay = replay.deviation_adds_in_order("D-228", case, data, key, value);
    }
    replay
}

/// The token and the settings of each chart of the Netdata item on its v3 API, which this
/// application has and PHP does not (D-201).
fn netdata_settings(replay: Replay, case: &str, data: &str) -> Replay {
    let mut keys = vec!["netdataToken".to_owned()];
    for number in 1..=7 {
        for name in [
            "ColorMode",
            "Context",
            "Critical",
            "Dimensions",
            "Instance",
            "Max",
            "Warning",
        ] {
            keys.push(format!("netdata{number}{name}"));
        }
    }
    keys.iter().fold(replay, |replay, key| {
        replay.deviation_adds_in_order("D-201", case, data, key, json!(""))
    })
}

/// The settings that have another key here than in PHP, in the answer of `GET /config`:
/// those of Prowlarr are under the names that PHP reads, not the names of its defaults
/// (D-112), and those of Overseerr have the name Seerr (D-225).
fn renamed_settings(mut replay: Replay, case: &str, data: &str) -> Replay {
    for (php_default, read) in organizr_settings::RENAMED_SETTINGS {
        let default = organizr_settings::Settings::defaults()
            .get(read)
            .expect("a setting");
        let id = if php_default.starts_with("Prowlarr") {
            "D-112"
        } else {
            "D-225"
        };
        replay = replay
            .deviation_without(id, case, &format!("{data}/{php_default}"))
            .deviation_adds_in_order(id, case, data, read, default);
    }
    replay
}

#[tokio::test]
async fn config_routes_answer_like_php() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let all = "config";
        let data = "/response/data";
        let mut replay = without_php_session(Replay::group("config"))
            // A secret is not shown. The recorder gave the install a registration password.
            .deviation(
                "D-06",
                all,
                &format!("{data}/registrationPassword"),
                json!("***Secure***"),
            )
            // qBittorrent has no version 1 of its API since 4.2.
            .deviation(
                "D-206",
                all,
                &format!("{data}/qBittorrentApiVersion"),
                json!("2"),
            );
        for key in PHP_ONLY_CONFIG {
            replay = replay.deviation_without("D-53", all, &format!("{data}/{key}"));
        }
        for key in SHUCK_STOP_SETTINGS {
            replay = replay.deviation_without("D-116", all, &format!("{data}/{key}"));
        }
        // The settings of the Plex Libraries plugin of this application.
        for (key, value) in [
            ("PLEXLIBRARIES-Auth-include", json!("4")),
            ("PLEXLIBRARIES-enabled", json!(false)),
            ("PLEXLIBRARIES-librariesToInclude", json!("")),
        ] {
            replay = replay.deviation_adds_in_order("D-121", all, data, key, value);
        }
        // The layout and the modern theme of this application (D-125).
        for (key, value) in [
            ("layout", json!("og")),
            ("modernColorSet", json!("dark")),
            ("modernTheme", json!("organizr")),
        ] {
            replay = replay.deviation_adds_in_order("D-125", all, data, key, value);
        }
        // The allowed hosts and the trusted proxies of this application (D-155).
        for key in ["allowedHosts", "trustedProxies"] {
            replay = replay.deviation_adds_in_order("D-155", all, data, key, json!(""));
        }
        // The notice of an import of this application (D-158).
        replay = replay.deviation_adds_in_order("D-158", all, data, "importNotice", json!(""));
        // The settings of the Netronome item of this application (D-128).
        for (key, value) in [
            ("homepageNetronomeAuth", json!("1")),
            ("homepageNetronomeEnabled", json!(false)),
            ("homepageNetronomeHeader", json!("Netronome")),
            ("homepageNetronomeHeaderToggle", json!(true)),
            ("homepageNetronomeRefresh", json!("300000")),
            ("homepageNetronomeTimeRange", json!("week")),
            ("homepageOrderNetronome", json!("49")),
            ("netronomeDisableCertCheck", json!(false)),
            ("netronomeURL", json!("")),
            ("netronomeUseCustomCertificate", json!(false)),
        ] {
            replay = replay.deviation_adds_in_order("D-128", all, data, key, value);
        }
        // The settings of the `GeoMetrikks`, Silo and Radarr Recommendations items (D-215,
        // D-229, D-252) and of Netdata.
        replay = netdata_settings(own_item_settings(replay, all, data), all, data);
        // The settings of the Shelfmark item (D-227).
        replay = shelfmark_settings(replay, all, data);
        // The settings of the Quven item (D-228).
        replay = quven_settings(replay, all, data);
        // The place name and the AQI scale of the weather item on Open-Meteo (D-202).
        for (key, value) in [
            ("homepageWeatherAndAirAqiScale", json!("us")),
            ("homepageWeatherAndAirPlace", json!("")),
        ] {
            replay = replay.deviation_adds_in_order("D-202", all, data, key, value);
        }
        // The API key of qBittorrent 5.2 and later (D-212).
        replay = replay.deviation_adds_in_order("D-212", all, data, "qBittorrentApiKey", json!(""));
        // The layout of the page of the bookmark plugin (D-226).
        replay =
            replay.deviation_adds_in_order("D-226", all, data, "BOOKMARK-layout", json!("rows"));
        // Each custom HTML item has a switch that PHP does not have.
        for number in 1..=8 {
            replay = replay.deviation_adds_in_order(
                "D-76",
                all,
                data,
                &format!("homepageCustomHTML0{number}Trusted"),
                json!(false),
            );
        }
        // The login of AdGuard Home, which PHP reads but has no default for.
        for key in ["adGuardUsername", "adGuardPassword"] {
            replay = replay.deviation_adds_in_order("D-102", all, data, key, json!(""));
        }
        replay = removed_config_settings(renamed_settings(replay, all, data), all, data);

        // The install of the recorder at this point: set up, with a registration password.
        let app = installed_app_with(
            database,
            &[
                ("license", json!("personal")),
                ("registrationPassword", json!("the hash of a password")),
            ],
        );
        replay.run(&app).await;
    })
    .await;
}

/// The settings that this application never read, which were removed (D-236). The
/// recorder took two of them as its examples: asked alone, each is no setting; next to
/// others, it is left out of the request.
fn removed_config_settings(mut replay: Replay, all: &str, data: &str) -> Replay {
    for key in organizr_settings::REMOVED_SETTINGS {
        replay = replay.deviation_without("D-236", all, &format!("{data}/{key}"));
    }
    for case in [
        "item_switch_that_is_off",
        "item_number",
        "change_switch",
        "item_after_changing_a_switch",
    ] {
        replay = replay.deviation_case("D-236", case);
    }
    for case in ["change_switch_as_text", "clean_up"] {
        replay = replay.deviation_omits("D-236", case, "lockScreen");
    }
    replay
}

/// The pictures for tabs that PHP's do not have: the logo of Seerr (D-225), which follows
/// `sabnzbd.png`, and 11 more logos (D-238), each at the place of its name. Each list of
/// the pictures holds them, and each count of all pictures is 12 more.
fn pictures_not_in_php(mut replay: Replay) -> Replay {
    let recording: Value = serde_json::from_str(include_str!("../../../parity/cases/images.json"))
        .expect("the recording is JSON");
    let cases = recording
        .pointer("/cases")
        .and_then(Value::as_array)
        .expect("a list of cases");
    let body = |name: &str| -> Value {
        let text = cases
            .iter()
            .find(|case| case.pointer("/name") == Some(&json!(name)))
            .and_then(|case| case.pointer("/response/body"))
            .and_then(Value::as_str)
            .expect("the case is recorded with a body");
        serde_json::from_str(text).expect("the body is JSON")
    };
    for case in ["images", "images_after_uploading", "images_at_the_end"] {
        let mut list = body(case)
            .pointer("/response/data")
            .and_then(Value::as_array)
            .expect("a list of pictures")
            .clone();
        let place = list
            .iter()
            .position(|picture| picture == "plugins/images/tabs/sabnzbd.png")
            .expect("the list has sabnzbd.png");
        list.insert(place + 1, json!("plugins/images/tabs/seerr.png"));
        // The list follows the names of the files, without regard to letter case.
        for name in ADDED_PICTURES {
            let lower = name.to_lowercase();
            let place = list
                .iter()
                .position(|picture| {
                    let text = picture.as_str().unwrap_or_default();
                    let file = text.rsplit('/').next().unwrap_or(text);
                    file.to_lowercase() > lower
                })
                .unwrap_or(list.len());
            list.insert(place, json!(format!("plugins/images/tabs/{name}")));
        }
        if case == "images" {
            // The first page of the chooser: 20 pictures by default.
            let first: Vec<Value> = list
                .iter()
                .take(20)
                .map(|picture| {
                    let text = picture.as_str().unwrap_or_default();
                    json!({"id": text, "text": text.rsplit('/').next().unwrap_or(text)})
                })
                .collect();
            replay = replay.deviation("D-238", "select", "/response/data/results", json!(first));
        }
        replay = replay.deviation("D-238", case, "/response/data", Value::Array(list));
    }
    for case in ["select", "select_second_page", "select_page_after_the_last"] {
        let total = body(case)
            .pointer("/response/data/total")
            .and_then(Value::as_u64)
            .expect("a count");
        // One for the Seerr logo (D-225), and the 11 more logos (D-238).
        let more = 1 + ADDED_PICTURES.len() as u64;
        replay = replay.deviation("D-238", case, "/response/data/total", json!(total + more));
    }
    replay
}

/// The 11 logos that come with this application and not with PHP (D-238).
const ADDED_PICTURES: [&str; 11] = [
    "clonarr.png",
    "dashbrr.png",
    "komodo.png",
    "nagios.png",
    "notifiarr.png",
    "qui.png",
    "readynas.png",
    "snipe-it.png",
    "tdarr.png",
    "tracearr.png",
    "vcenter.png",
];

#[tokio::test]
async fn picture_routes_answer_like_php() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let folder = tempfile::tempdir().expect("a temporary folder can be created");
        let replay = pictures_not_in_php(without_php_session(Replay::group("images")));

        replay
            .run(&organizr_testkit::installed_app_in(database, folder.path()))
            .await;
    })
    .await;
}

#[tokio::test]
async fn ping_routes_answer_like_php() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        // No recorded target answers, and none is the address to check of a tab. PHP
        // probes each one and gets no answer. Here none is probed (D-08).
        let replay = without_php_session(Replay::group("ping"));

        replay.run(&installed_app(database)).await;
    })
    .await;
}

#[tokio::test]
async fn second_factor_routes_answer_like_php() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        let replay = without_php_session(Replay::group("two_factor"))
            // A change of the own second factor needs the password of the account
            // (D-186); tests/two_factor.rs of the API holds the refusals.
            .deviation_sends("D-186", "save", "password", json!(seed::ADMIN_PASSWORD))
            .deviation_sends("D-186", "remove", "password", json!(seed::ADMIN_PASSWORD))
            // The QR code is a picture inside the answer. PHP sends the address of a
            // service of Google that draws it, and that address holds the secret.
            .deviation(
                "D-57",
                "create",
                "/response/data/url",
                json!(organizr_testkit::replay::PICTURE),
            );

        replay.run(&installed_app(database)).await;
    })
    .await;
}

/// One e-mail that the PHP application sent while the group `mail` was recorded.
#[derive(serde::Deserialize)]
struct RecordedMail {
    to: Vec<RecordedAddress>,
    bcc: Vec<RecordedAddress>,
    subject: String,
    html: String,
}

#[derive(serde::Deserialize)]
struct RecordedAddress {
    #[serde(rename = "Name")]
    name: String,
    #[serde(rename = "Address")]
    address: String,
}

#[derive(serde::Deserialize)]
struct RecordedMails {
    mails: Vec<RecordedMail>,
}

/// The HTML of an e-mail in the form that can be compared: the mail program of PHP ends
/// each line with a carriage return and a line feed and adds a line break at the end,
/// and the new password is random.
fn comparable(html: &str, password: Option<&str>) -> String {
    let html = html.trim_end().replace("\r\n", "\n");
    match password {
        Some(password) => html.replace(password, "<password>"),
        None => html,
    }
}

#[tokio::test]
async fn mail_routes_answer_like_php() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        // The recorder runs this group last, after the group that registers users.
        seed::registered_users(database).await;
        let mut replay = without_php_session(Replay::group("mail"))
            // PHP asks this one route for the form key before it looks at the caller.
            .deviation(
                "D-03",
                "send_as_guest",
                "/response/message",
                json!("Not Authorized"),
            );
        // PHP gives no reason for an e-mail that it did not send.
        for case in ["send_without_a_body", "send_without_recipients"] {
            replay = replay.deviation(
                "D-58",
                case,
                "/response/message",
                json!("the e-mail has no recipient"),
            );
        }
        // PHP takes the address of the site in an e-mail from the request. Here it comes
        // from the setting only (D-138), so the setting holds the host of the recording,
        // and the e-mails are compared byte for byte. The second request for a new
        // password comes too soon after the first one (D-58).
        let site = [("PHPMAILER-domain", json!("http://organizr.test/"))];
        let (app, outbox) = organizr_testkit::installed_app_with_outbox(database, &site);

        replay.run(&app).await;

        // The e-mails are those of PHP: the same recipients, subjects and HTML.
        let recorded: RecordedMails =
            serde_json::from_str(include_str!("../../../parity/cases/mail_messages.json"))
                .expect("the recorded e-mails are JSON");
        // PHP sent a second new password at once, which this application does not.
        let expected: Vec<&RecordedMail> = recorded
            .mails
            .iter()
            .enumerate()
            .filter(|(index, _)| *index != 1)
            .map(|(_, mail)| mail)
            .collect();
        let sent = outbox.wait_for(expected.len()).await;
        assert_eq!(sent.len(), expected.len());
        for (mail, expected) in sent.iter().zip(expected) {
            let to: Vec<(String, String)> = mail
                .to
                .iter()
                .map(|to| (to.name.clone().unwrap_or_default(), to.address.clone()))
                .collect();
            let expected_to: Vec<(String, String)> = expected
                .to
                .iter()
                .map(|to| (to.name.clone(), to.address.clone()))
                .collect();
            assert_eq!(to, expected_to, "{}", expected.subject);
            let expected_bcc: Vec<&str> = expected
                .bcc
                .iter()
                .map(|bcc| bcc.address.as_str())
                .collect();
            assert_eq!(mail.bcc, expected_bcc, "{}", expected.subject);
            assert_eq!(mail.subject, expected.subject);
            // The new password stands after these words in the e-mail.
            let password = mail
                .html
                .split_once("Here is your new password: ")
                .and_then(|(_, rest)| rest.split_once('<'))
                .map(|(password, _)| password);
            let (ours, theirs) = (
                comparable(&mail.html, password),
                comparable(&expected.html, None),
            );
            let differs_at = ours
                .bytes()
                .zip(theirs.bytes())
                .position(|(ours, theirs)| ours != theirs)
                .unwrap_or_else(|| ours.len().min(theirs.len()));
            let from = differs_at.saturating_sub(60);
            assert!(
                ours == theirs,
                "the e-mail `{}` differs at byte {differs_at}:
  PHP:  {:?}
  Rust: {:?}",
                expected.subject,
                theirs.get(from..(differs_at + 80).min(theirs.len())),
                ours.get(from..(differs_at + 80).min(ours.len())),
            );
        }
        let server = &outbox.servers()[0];
        assert_eq!((server.host.as_str(), server.port), ("mailpit", 1025));
        assert_eq!(server.sender_name, "Parity Organizr");
        assert_eq!(server.sender_address, "organizr@example.com");
        assert_eq!(server.credentials, None);
    })
    .await;
}

#[tokio::test]
async fn forward_auth_routes_answer_like_php() {
    on_each_engine(async |database| {
        seed::installed(database).await;
        // The recorder runs this group after the group that registers users.
        seed::registered_users(database).await;
        // With a group in the path, the query can no longer lower the group or add an
        // allow list (D-136); tests/forward_auth.rs of the API holds the new answers.
        let replay = [
            "guest_short_form_group_in_the_query",
            "short_form_allow_in_the_query",
            "short_form_kind_in_the_query",
            "long_form_allow_in_the_query",
        ]
        .into_iter()
        .fold(Replay::group("forward_auth"), |replay, case| {
            replay.deviation_case("D-136", case)
        });
        // The address to come back to is encoded in the redirect to the login (D-171);
        // tests/forward_auth.rs of the API holds the new address.
        let replay = ["traefik_guest_refused", "traefik_user_refused"]
            .into_iter()
            .fold(replay, |replay, case| replay.deviation_case("D-171", case));
        let replay = without_php_session(replay);
        // Some cases carry the headers of a reverse proxy. PHP believes every sender of
        // such headers. This application believes a proxy that is listed as trusted
        // (D-01), so for the replay the address of the recorder is one.
        let proxy = std::net::IpAddr::from(organizr_testkit::replay::RECORDER_ADDRESS.0);
        let state =
            organizr_testkit::state_with(database, organizr_testkit::installed_settings(&[]))
                .with_trusted_proxies(proxy.to_string().parse().expect("the address is valid"));
        let app = organizr_api::router(state).expect("the route table is valid");

        replay.run(&app).await;
    })
    .await;
}
