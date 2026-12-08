# 🧹 Settings that could be removed

[← All documentation](README.md)

> [!NOTE]
> **Internal notes for contributors.** You don't need this page to run Organizr. It lists the settings that came over from PHP Organizr 2.1.5000 and that this version stores but never reads. They're kept for now. Each one is a candidate to remove, or, in the last group, to build.

Checked against the code on 2026-11-29 (and on 2026-12-02 for the login page): 81 of the 971 settings in `crates/settings/src/registry.rs` had no effect: nothing in the server or the web interface read them. Settings whose names are built while the server runs, such as `customHTML01` to `customHTML08` or the `netdata1Title` family, are read and aren't listed. On 2026-12-08, 69 of them were removed ([D-236](deviations.md)); 12 are left.

## 🗑️ Shown on a page, and nothing would be missed (2)

These show on a settings page, but changing them does nothing.

| Page | Settings |
|---|---|
| System Settings › Logs | `includeDatabaseQueriesInDebug`, `slackLogLevel` |

## 🛠️ Shown on a page, and PHP features that aren't built yet (10)

These worked in PHP. Each one can be built, or removed with its field.

| Settings | What it did in PHP |
|---|---|
| `customForgotPassText` | Changes the text of "Forgot password" |
| `blacklisted`, `blacklistedMessage` | Refuses the listed IP addresses at login, with a message |
| `matchUserIP` | Ties a session to the IP address it started from |
| `defaultSettingsTab` | Which settings page opens first |
| `ldapType` | The kind of LDAP server (Active Directory or OpenLDAP) |
| `calendarLocale`, `calendarTimeFormat` | The language of the calendar, and 12- or 24-hour times |
| `homepageEmbyLiveTVTrackerDaysShown` | How many days the Emby Live TV item shows |
| `homepageJellyStatShowRecentActivity` | Whether the Jellystat item shows recent activity |

## 🔧 How to remove one

Two ways, from light to complete:

1. **Hide it**: take its field off the settings page, and list it in `HIDDEN_KEYS` of `web/src/settings/forms/coverage.test.ts`. The server keeps it. This is what was done for the auth proxy.
2. **Remove it**: take it out of `registry.rs`, so `GET /config` no longer lists it. An import then reports it under "Settings that this application does not need", and a value already stored is deleted at start-up, as was done for the Shuck Stop settings ([D-116](deviations.md)). The parity replay of `/config` changes, so it needs an entry in [the deviations](deviations.md).
