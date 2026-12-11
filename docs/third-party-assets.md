# 🎨 Pictures, fonts and translations from other projects

[← All documentation](README.md)

Organizr ships pictures, fonts and translations that other people made. This page lists them, where they come from, and the terms under which their makers publish them. It's for anyone who redistributes the image or wonders about a license.

## 🧭 Where the files come from

| Files | Source | How they get here |
|---|---|---|
| Pictures in `web/public/plugins/images/` | Organizr 2.1.5000, the PHP application that this project replaces, one logo from the dashboard icons of homarr-labs, the logos of GeoMetrikks, Seerr, Shelfmark, Quven and Silo from their projects, and 11 logos from the PHP install of the owner of this project | `web/tools/import-organizr-assets.py` for the folders `tabs`, `categories`, `groups`, `homepage` and `organizr`; copied by hand for the rest (see below) |
| Language files in `web/public/langpack/` | Organizr 2.1.5000 | `web/tools/import-organizr-langpacks.py` |
| Icon fonts in `web/src/icons/` | Organizr 2.1.5000, which bundles them from their projects | `web/tools/import-organizr-assets.py` |
| Fonts of the modern themes | The npm packages of Fontsource | `web/package.json`, bundled by the build |
| Interface icons (Lucide) | The npm package `@lucide/svelte` | `web/package.json`, bundled by the build |

A tab, a category or a group of an old install names its picture by path or icon name, so an install that you import keeps its pictures and icons.

## 🌄 Pictures

The folder `web/public/plugins/images` holds 235 files:

| Place | Files | What they are |
|---|---|---|
| `tabs/` | 185 | Logos of applications and services: 180 for tabs, among them the Seerr logo of the homepage item and 11 logos added later, and the Netronome, GeoMetrikks, Shelfmark, Quven and Silo logos of the homepage items |
| `categories/` | 1 | The picture of the category "Unsorted" |
| `groups/` | 22 | Pictures for groups of users |
| `homepage/` | 7 | Stand-in pictures of the homepage, such as "Poster coming soon" (`no-list.png`) |
| `organizr/` | 8 | Logos of Organizr |
| `favicon/` | 2 | The icons of the installed app, 192 and 512 pixels, from the manifest |
| `plugins/` | 7 | The card pictures of the seven built-in plugins: Bookmark, Chat, Health Checks, Invites, E-mail, Plex Libraries and Speed Test |
| `bookmark.png`, `default_user.png`, `login-register.jpg` | 3 | The bookmark picture, the picture of a user without one, and the default wallpaper of the login page and the lock screen |

All of them but 17 come from Organizr 2.1.5000. Five plugin pictures of the PHP plugins, the three loose files and the two icons in `favicon/` were copied from its `plugins/images` and plugin folders. `plugins/plexLibraries.png` is a copy of `tabs/plex.png`, because PHP has no built-in Plex Libraries plugin (D-121 in [the deviations](deviations.md)). `plugins/php-mailer.png`, a blue envelope, was drawn for this project, because the PHP card shows the logo of the PHPMailer library, which this project doesn't use (D-223).

Six of the exceptions are `tabs/netronome.png`, `tabs/geometrikks.png`, `tabs/seerr.png`, `tabs/shelfmark.png`, `tabs/quven.png` and `tabs/silo.png`. All but `tabs/seerr.png` aren't offered as tab pictures. `tabs/netronome.png` is the logo of [Netronome](https://github.com/autobrr/netronome) for the Netronome homepage item (its tile in the Homepage Order and its card in the settings). It comes from the [dashboard icons of homarr-labs](https://github.com/homarr-labs/dashboard-icons), which are published under the Apache License 2.0 (D-128). `tabs/geometrikks.png` is the icon of [GeoMetrikks](https://github.com/GilbN/geometrikks) for the GeoMetrikks homepage item, used in the same two places. It comes from GeoMetrikks, which is published under the MIT License, Copyright (c) 2026 GilbN (D-215). `tabs/seerr.png` is the logo of [Seerr](https://github.com/seerr-team/seerr), the new name of Overseerr, for the Seerr homepage item, used in the same two places, and it is also offered as a tab picture. It is `public/android-chrome-512x512.png` of the Seerr project, cut to the logo and scaled to 474 by 474 pixels. Seerr is published under the MIT License, Copyright (c) 2020 sct (D-225). The old `tabs/overseerr.png` of Organizr stays, for tabs that use it. `tabs/shelfmark.png` is the logo of [Shelfmark](https://github.com/calibrain/shelfmark) for the Shelfmark homepage item, used in the same two places. It is `src/frontend/public/logo.png` of the Shelfmark project, cut to the logo and scaled to 256 by 256 pixels. Shelfmark is published under the MIT License, Copyright (c) 2024 CaliBrain (D-227). `tabs/quven.png` is the logo of [Quven](https://quven.tv) for the Quven homepage item, used in the same two places. It is `apple-touch-icon.png` of the Quven website, 180 by 180 pixels. Quven is not open source, and its logo has no open license: it is the trademark of Quven, used only to name the service, like the other logos of applications here (D-228). `tabs/silo.png` is the official icon of [Silo](https://github.com/Silo-Server/silo-server) (`assets/icon.png`, unmodified) for the Silo homepage items, used in the same two places and on the link that opens a stream in Silo. Silo's code is published under the AGPL-3.0, which does not cover its name and logo; its [trademark policy](https://github.com/Silo-Server/silo-server/blob/main/TRADEMARK.md) allows a project that works with Silo to include the unmodified icon to list Silo as a server type. The logo is a trademark of Silo Media L.L.C. (D-229).

Eleven more tab pictures were added at the request of the owner of this project: `clonarr.png`, `dashbrr.png`, `komodo.png`, `nagios.png`, `notifiarr.png`, `qui.png`, `readynas.png`, `snipe-it.png`, `tdarr.png`, `tracearr.png` and `vcenter.png`. They are the logos of Clonarr, Dashbrr, Komodo, Nagios, Notifiarr, qui, ReadyNAS, Snipe-IT, Tdarr, Tracearr and vCenter, which the owner had added by hand to a PHP Organizr install, and they are offered as tab pictures (D-238). Each is the trademark of its owner, used only to name the application, like the other logos here.

The pictures come with Organizr, which is published under the GNU General Public License, version 3. A logo of an application or a service is a trademark of its owner. Organizr uses it only to show a link to that application or service.

The server sends these pictures at the same paths as PHP Organizr, for example `plugins/images/tabs/plex.png`. Either picture folder also leads to the pictures of the other: `data/userTabs/plex.png` leads to the picture of the application, and `plugins/images/tabs/<name>` sends an uploaded picture that the application doesn't have (D-238).

The icon of the browser tab, `web/public/favicon.svg`, and the animated art of the scene themes (`web/src/scenes/`) were made for this project, as inline drawings in its own code. The demo screenshots of the install dialog, `web/public/screenshots/`, are pictures of this project's own homepage with the sample data of its tests (D-247).

## 🌍 Language files

The folder `web/public/langpack` holds the 32 language files of Organizr, one for each language, with the English texts of the interface and their translations. The people of the Organizr community wrote the translations. They come with Organizr, under the GNU General Public License, version 3.

## 🔣 Icon fonts

The folder `web/src/icons` holds five icon fonts. For each font, the import script writes a style sheet with the names of the icons as PHP Organizr stores them.

| Family | Stored as | Project | Terms |
|---|---|---|---|
| Font Awesome 4.7 | `fontawesome::<name>` | Font Awesome by Dave Gandy | Font: SIL OFL 1.1. Code: MIT |
| Themify Icons | `themify::<name>` | Themify Icons by Themify | Font: SIL OFL 1.1. Code: MIT |
| Material Design Icons 1.8.36 | `materialize::<name>` | materialdesignicons.com | Community icons: SIL OFL 1.1. Icons by Google: Apache 2.0 |
| Simple Line Icons | `simpleline::<name>` | Simple Line Icons by Sabbir Ahmed and others | MIT |
| Weather Icons | `weathericon::<name>` | Weather Icons by Erik Flowers | Font: SIL OFL 1.1. Code: MIT |

Besides tab and category pictures, the Weather Icons font also draws the sky of the Weather and air homepage item: its current weather, the hours and the days (`web/src/pages/homepage/weatherCodes.ts`).

The script also copies the icon list of PHP Organizr, with the names of the icons to show, to `crates/api/src/handlers/icons.json`. The route `GET /icon` sends it.

> [!NOTE]
> The source of Organizr holds these fonts without a license file. The terms in the table are the terms that each project publishes. Check them again before you publish a release.

## 🔤 Fonts of the modern themes

The modern layout loads these fonts from npm packages of [Fontsource](https://fontsource.org/), version 5.3.0. The build bundles the font files, so the page loads nothing from another site. Each package is published under the SIL Open Font License 1.1 (`OFL-1.1` in its `package.json`).

| Family | Package | Used by |
|---|---|---|
| Rubik | `@fontsource-variable/rubik` | The text of the interface |
| Plus Jakarta Sans | `@fontsource-variable/plus-jakarta-sans` | The Silo theme |
| Cinzel | `@fontsource-variable/cinzel` | Page headings of the Nocturne theme |
| Sedgwick Ave Display | `@fontsource/sedgwick-ave-display` | Page headings of the Riot theme |
| Pirata One | `@fontsource/pirata-one` | Page headings of the Tempest theme |
| Orbitron | `@fontsource-variable/orbitron` | Page headings of the Circuit theme |
| Share Tech Mono | `@fontsource/share-tech-mono` | Badges and code of the Circuit theme |
| Fredoka | `@fontsource-variable/fredoka` | The text of the Prism theme |

A scene theme loads its font only while that theme is on.

## 🔘 Interface icons

The buttons and menus of the interface draw their icons with [Lucide](https://lucide.dev/) (`@lucide/svelte`), published under the ISC license.

## 🔄 How to update the files

Do this only when the reference version of Organizr changes:

1. Build the image of the parity reference:

   ```bash
   docker compose -f parity/oracle/compose.yml build
   ```

2. In the root of the repository, run both import scripts:

   ```bash
   python web/tools/import-organizr-assets.py
   python web/tools/import-organizr-langpacks.py
   ```

3. Put back what the script removed. It empties `web/public/plugins/images` before it copies, and writes the two picture lists from what it copied. Run `git status`: the folders `plugins/` and `favicon/`, the three loose files, `tabs/netronome.png`, `tabs/geometrikks.png`, `tabs/seerr.png`, `tabs/shelfmark.png`, `tabs/quven.png` and `tabs/silo.png` show as deleted. Bring each one back with `git restore <path>`, and put their lines back into `crates/import/src/bundled_images.txt` (`git diff` shows them). Leave `netronome.png`, `geometrikks.png`, `shelfmark.png`, `quven.png` and `silo.png` out of `crates/api/src/handlers/bundled_tab_images.txt`: they aren't offered as tab pictures. Put `seerr.png` back into it, after `sabnzbd.png`.
4. Run the tests of the web interface and of the server (see [CONTRIBUTING](../CONTRIBUTING.md)).
5. Commit the changed files.

The fonts of the modern themes and Lucide update with the other web libraries (see [Releases and images](releases.md)).
