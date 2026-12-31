# 📜 Changelog

The notable changes to Organizr Rust, newest first.

Each release gets an entry here, dated, with its version. Changes waiting on `develop`, which the image `ghcr.io/tronyx/organizr-rust:develop` holds, are listed under **Unreleased**.

## Unreleased

## 0.3.3 (2026-12-31)

Images: `ghcr.io/tronyx/organizr-rust:0.3.3` and `ghcr.io/tronyx/organizr-rust:latest`, also on Docker Hub as `tronyx/organizr-rust:0.3.3` and `tronyx/organizr-rust:latest`.

### Fixed

- The box **Stay logged in on this device** of the login page starts as the **Remember Me** setting says, which is ticked by default, as in PHP Organizr. It always started empty, so a login with a password or with Plex lasted one day, not the days of **Remember Me Length**, unless you ticked the box each time.
- With port 0 in `ORGANIZR_LISTEN`, where the system picks a free port, the log names the port that the server got. It named port 0.

## 0.3.2 (2026-12-29)

Images: `ghcr.io/tronyx/organizr-rust:0.3.2` and `ghcr.io/tronyx/organizr-rust:latest`, also on Docker Hub as `tronyx/organizr-rust:0.3.2` and `tronyx/organizr-rust:latest`.

### Changed

- The libraries of the web interface are updated: the icons (Lucide 1.95.0), and the tools that build and check it, such as Vite 8.4.5. Organizr looks and works as in 0.3.1.

## 0.3.1 (2026-12-29)

Images: `ghcr.io/tronyx/organizr-rust:0.3.1` and `ghcr.io/tronyx/organizr-rust:latest`, also on Docker Hub as `tronyx/organizr-rust:0.3.1` and `tronyx/organizr-rust:latest`.

### Added

- What plays now on **Silo** also shows who watches its live TV: the program, the channel with its logo, and how the stream plays (D-254).

### Fixed

- Logins to Silo, by its login back end and by single sign-on, name the address of the browser. Silo limits the sign-ins of each address and counted all users of Organizr as one, so several people who logged in within the same minute could be refused. Silo must trust Organizr's address, which it does by default on a private IPv4 network: see [Logging in with Silo](docs/login-services.md#-silo) (D-230, D-231).
- **Recently added** of Silo keeps the films and series that the main profile has watched or marked as not interesting. They disappeared from the list for everybody (D-229).

## 0.3.0 (2026-12-28)

Images: `ghcr.io/tronyx/organizr-rust:0.3.0` and `ghcr.io/tronyx/organizr-rust:latest`, also on Docker Hub as `tronyx/organizr-rust:0.3.0` and `tronyx/organizr-rust:latest`.

### Added

- A new homepage item, **Radarr Recommendations**: a row of posters with the films that Radarr recommends from your library. Click a poster for the details. People in the **Minimum Group to Add or Exclude** can add a film with **Add to Radarr**, which asks first, or take it off the list with **Exclude**. Switch it on in the new **Recommendations** section of the Radarr settings, where you also pick the install, the root folder, the quality profile and whether Radarr searches for an added film, and change the title of the row. PHP Organizr has no such item (issue #51, D-252).
- Two variables keep the PostgreSQL password out of the environment and the data folder, for example in a Docker or Compose secret: `ORGANIZR_DATABASE_PASSWORD_FILE` reads only the password from a file and puts it into a database URL without one, and `ORGANIZR_DATABASE_URL_FILE` reads the whole URL from a file. `move-to-postgres` and the other commands read them too. See [Choosing a database](docs/choosing-a-database.md#-keep-the-password-in-a-docker-secret) (issue #53, D-46).

### Changed

- The `develop` image is built and published on each push to `develop` that changes the image, not only on request.

### Fixed

- The log on the standard output has color only when it is a terminal. `docker logs` and log collectors such as Loki or Dozzle got color codes in every line, so a search for a field such as `engine="PostgreSQL"` found nothing. `NO_COLOR` turns color off on a terminal too (issue #54).
- The notice that a new version is out stays closed once you close it, until a newer version comes out. It came back each time the page loaded (issue #52).
- A backup holds the PostgreSQL database URL that the set-up wizard chose without its password, so whoever can download a backup, a Co-Admin too, can no longer read the password of the database from it. A restore puts the URL back only when the data folder has none, and then says how to give the password (issue #53, D-253).
- The settings window of a homepage item shows the name of the item once, in the bar with **Save**, as PHP Organizr does. It showed the name twice.

## 0.2.9 (2026-12-23)

Images: `ghcr.io/tronyx/organizr-rust:0.2.9` and `ghcr.io/tronyx/organizr-rust:latest`, also on Docker Hub as `tronyx/organizr-rust:0.2.9` and `tronyx/organizr-rust:latest`.

### Fixed

- On the modern layout, the **Active Streams** items of Plex, Emby, Jellyfin and Silo take no space when nothing plays, as in PHP Organizr. Before, they left an empty box (issue #48).
- The **Settings** tab is as you left it when you come back from another tab, as in PHP Organizr: the same page, the same vertical tab, the place you scrolled to, and the changes you haven't saved yet. Before, it always opened the **Tab Editor**, and going to another tab with unsaved changes asked you to save them first. A window that is open in the settings closes when you go to another tab, and the live update of the log waits until you come back. A reload of the page starts the settings again (issue #49).
- The **Settings** tab first opens the group that **Default Settings Tab** (Settings › System Settings › General) names, on its first page, as in PHP Organizr. The default is System Settings, which opens on **About**. Before, only the **Settings** link of the user menu followed the setting, and the tab always opened the **Tab Editor** (D-241).

## 0.2.8 (2026-12-19)

Images: `ghcr.io/tronyx/organizr-rust:0.2.8` and `ghcr.io/tronyx/organizr-rust:latest`, also on Docker Hub as `tronyx/organizr-rust:0.2.8` and `tronyx/organizr-rust:latest`.

### Added

- A tab can show an HTML page of your own, such as a newsletter that Tautulli writes. Put the file in the folder `pages` of the data folder (`/config/pages` in the container) and set the tab's address to `/pages/<file name>`. The **Address** field of the tab dialog lists the pages of the folder. Only logged-in users see a page, and its scripts can't act as the person who looks at it, as with a custom HTML item. PHP Organizr's image showed any file you put in its web folder (issue #44, D-251).

### Security

- The plugin runtime Wasmtime is at 48.0.12, which fixes RUSTSEC-2026-0691, RUSTSEC-2026-0692 and RUSTSEC-2026-0693. With 48.0.11, a WASM plugin could crash the server.

## 0.2.7 (2026-12-17)

Images: `ghcr.io/tronyx/organizr-rust:0.2.7` and `ghcr.io/tronyx/organizr-rust:latest`, also on Docker Hub as `tronyx/organizr-rust:0.2.7` and `tronyx/organizr-rust:latest`.

### Fixed

- **iFrame Allow** and **iFrame Sandbox** (**Settings › Tab Editor › Tab Options**) list their choices by name, as in PHP Organizr, and show a chosen value by its name. A name of a choice that you type, such as `Allow Passkey Login`, is saved as its value, such as `publickey-credentials-get`. Before, both fields showed no choices and saved what you typed as it was, so a typed name did nothing (issue #41, D-250).

## 0.2.6 (2026-12-16)

Images: `ghcr.io/tronyx/organizr-rust:0.2.6` and `ghcr.io/tronyx/organizr-rust:latest`, also on Docker Hub as `tronyx/organizr-rust:0.2.6` and `tronyx/organizr-rust:latest`.

### Added

- **iFrame Allow** offers **Allow Passkey Login** and **Allow Passkey Enrollment**, so a login page inside a tab can use passkeys (D-249).

### Fixed

- Tab frames, and bookmarks that open inside Organizr, now use the **iFrame Sandbox** and **iFrame Allow** settings, as in PHP Organizr. Before, every frame could only go full screen and had no sandbox. If you narrowed **iFrame Sandbox** in PHP Organizr, check it after the update: an application that needs a value you left out stops working in its tab.

## 0.2.5 (2026-12-12)

Images: `ghcr.io/tronyx/organizr-rust:0.2.5` and `ghcr.io/tronyx/organizr-rust:latest`, also on Docker Hub as `tronyx/organizr-rust:0.2.5` and `tronyx/organizr-rust:latest`.

### Fixed

- The Quven item shares simultaneous refreshes, reuses unchanged server and library data, and pauses for a minute when Quven reports too many requests.
- Silo no longer shows posters from a previous server or profile. Temporary posters use at most 32 MiB of cache memory.
- At start, Organizr deletes the Silo pictures that earlier versions cached under the old names, which nothing uses anymore. Other cached pictures stay.
- When a bookmark change succeeds but the list fails to refresh, **Reload bookmarks** retries only the read.
- Dragging a bookmark over a category no longer changes the bookmark order. Leaving an editor cancels an unfinished drag.
- Homepage items wait for a slow refresh to finish before starting another.
- The calendar distinguishes morning and evening in Japanese and Korean and omits leftover words and punctuation in week titles.
- JellyStat shows the correct first, last and most recent plays when dates have different time zone offsets or fractional seconds.
- An earlier failed search no longer clears the results of **Search My Media**.
- **Next** and **Previous** in the request dialog keep using the displayed search until you submit a new one.
- **Homepage Order** disables **Save** after the server accepts the change, even if a new settings read would fail.
- A new bookmark category no longer brings back the hidden bookmarks of a deleted category by taking its number. Giving a category that number on purpose still brings them back (D-248).

## 0.2.4 (2026-12-11)

Images: `ghcr.io/tronyx/organizr-rust:0.2.4` and `ghcr.io/tronyx/organizr-rust:latest`, also on Docker Hub as `tronyx/organizr-rust:0.2.4` and `tronyx/organizr-rust:latest`.

### Fixed

- The page names the install in its HTML, as in PHP Organizr: the server writes the **Title** into the title and the app-name tags, and the **Meta Description** into the description tag, so link previews and search engines show them (issue #32).
- The Netdata item shows its charts at the next refresh after Netdata is updated to a version with the v3 API, instead of up to 5 minutes later.

## 0.2.3 (2026-12-11)

Images: `ghcr.io/tronyx/organizr-rust:0.2.3` and `ghcr.io/tronyx/organizr-rust:latest`, also on Docker Hub as `tronyx/organizr-rust:0.2.3` and `tronyx/organizr-rust:latest`.

### Added

- A browser can install Organizr as an app. The server makes a web app manifest from the Title, with the Organizr icons, and a manifest that a favicon generator put into `data/favicon` and that **Fav Icon Code** links is sent instead, with all its parts, such as screenshots and shortcuts (issue #30, D-246).
- While the Title is the default, the install dialog of Chrome and Edge shows two demo screenshots of the homepage and a description (D-247).

## 0.2.2 (2026-12-10)

Images: `ghcr.io/tronyx/organizr-rust:0.2.2` and `ghcr.io/tronyx/organizr-rust:latest`, also on Docker Hub as `tronyx/organizr-rust:0.2.2` and `tronyx/organizr-rust:latest`.

### Security

- The image runs on a newer build of its distroless base, with glibc 2.41-12+deb13u6 for CVE-2026-136270, which 0.2.1 still had.

## 0.2.1 (2026-12-10)

Images: `ghcr.io/tronyx/organizr-rust:0.2.1` and `ghcr.io/tronyx/organizr-rust:latest`, also on Docker Hub as `tronyx/organizr-rust:0.2.1` and `tronyx/organizr-rust:latest`.

### Added

- **Settings › Tab Editor › Bookmarks**: while the bookmark plugin is on, its editor is a page of the Tab Editor, as in PHP Organizr, so you no longer need to open it from its plugin card. PHP Organizr has two pages there, Bookmark Tabs and Bookmark Categories; here both are on one page (issue #27, D-68).
- The bookmarks and their categories can be sorted: drag the grip in front of one to another place, or press Up or Down on the grip, as in the Tab Editor. Before, the editor had no way to change the order (issue #27).

### Security

- The e-mail library `lettre` is at 0.11.26, for RUSTSEC-2026-0666: turning the line endings of a long text body into CRLF took time that grew with the square of its lines. The bodies of Organizr's e-mails come from the templates that an Admin sets. The same release fixes RUSTSEC-2026-0665, in a file transport that Organizr doesn't use.
- The image still has glibc 2.41-12+deb13u5 from its distroless base, with CVE-2026-136270: the variable `OUTPUT_CHARSET` isn't sanitized. Organizr runs without root and the image has no setuid programs, so only whoever starts the container sets that variable. The next image after distroless rebuilds will have the fix.

## 0.2.0 (2026-12-08)

Images: `ghcr.io/tronyx/organizr-rust:0.2.0` and `ghcr.io/tronyx/organizr-rust:latest`, also on Docker Hub as `tronyx/organizr-rust:0.2.0` and `tronyx/organizr-rust:latest`.

### Added

- **Custom Recover Password Text** (Settings › System Settings › Login & Security) now shows on the page for a new password, in place of its own sentence. It may hold links to web pages and e-mail addresses, bold, italic, paragraphs and line breaks; other HTML, scripts included, is left out, because a Co-Admin can change it and the page is public. PHP Organizr shows any HTML there (D-237).
- 11 more logos for tabs and other pictures: Clonarr, Dashbrr, Komodo, Nagios, Notifiarr, qui, ReadyNAS, Snipe-IT, Tdarr, Tracearr and vCenter (D-238).
- **Blacklisted IP's** (Settings › System Settings › Login & Security) now works: a listed address or network, such as `203.0.113.0/24`, gets only the **Message for blocked IPs**, on every page and in the API. Behind a reverse proxy, the proxy must be a trusted proxy. The message keeps links, bold, italic, paragraphs and line breaks. Organizr refuses to save a list that holds your own address, and only the Admin can change the list. PHP Organizr took host names too, believed a forwarded address from anyone, and let a Co-Admin block the Admin (D-239).
- **Match User IP** (Settings › System Settings › Login & Security) now works: a sign-in only works from the network it started on, the same first three numbers of an IPv4 address or the same first half of an IPv6 address, so a stolen session cookie fails elsewhere. Devices on a local network aren't checked. PHP Organizr asked for the exact address and believed a forwarded address from anyone (D-240).
- **Default Settings Tab** (Settings › System Settings › General) now works: the **Settings** link of the user menu opens the chosen group, on its first page. As in PHP Organizr, the default is System Settings, which opens on About; before, Settings always opened Tab Editor (D-241).
- **LDAP Backend Type** (Settings › System Settings › Sign-in) now works: when the sign-in name isn't a full DN, such as `robin@example.com` or `EXAMPLE\robin` for Active Directory, Organizr searches the Base DN for the account, by `userPrincipalName` or `sAMAccountName` for Active Directory and by `uid` for OpenLDAP and Free IPA, and gives a new account the e-mail address of the entry. PHP Organizr read the address only with a full DN, so these accounts got none (D-242).
- **Time Format** and **Locale** of the calendar (in the forms of Sonarr, Radarr, Lidarr, CouchPotato, iCal and Trakt) now work: times show in the chosen format, `6p` by default as in PHP Organizr, in every view, and the month view now shows the icon of the kind (series, film or music) and the time before each title, as the week view does. The names of days and months and the titles follow the chosen language (D-243).
- **Days of Completed Recordings** of the Emby Live TV item now works: the completed recordings are those of the last 7 days by default, at most **Maximum Completed Items** of them. PHP Organizr sent the setting but never read it, so it listed the newest recordings however old they were (D-244).
- **Show Recent Activity** of the JellyStat item now works: a table of the newest plays, with date, user, title and type, at most **Maximum Items** rows. It's on by default, as in PHP Organizr, whose page had the table but never got the list from its server (D-245).

### Removed

- 70 settings that came over from PHP Organizr but that nothing in this version read are gone, with the fields that showed them: **Google Analytics Tracking ID** and **Show Easter Eggs** (Customize › Appearance), the **Debug** section of System Settings › General, **Include Database Queries** (System Settings › Logs), **Enable Debug Output on Email Test** and **Custom template 1** to **4** of the e-mail plugin, and the pages **Plugins › Settings** and **Customize › Marketplace Settings** with their marketplace repositories, GitHub token and update checks. The others never showed on a page: the Pusher settings of PHP's chat, the User Watch Stats item, the auth proxy switches, the BreezoMeter key, and records PHP kept for itself. An old link to one of the two pages opens the marketplace. A stored value is deleted when the server starts, and an import from PHP leaves them out (D-236). The full list is in [the deviations](docs/deviations.md).

### Fixed

- The text of the **Debug Area** tables is the size of the rest of the window again; it was about 11 pixels.
- Single sign-on to **Tautulli 2.19** and later works again. Tautulli now refuses a sign-in without a CSRF token, and logged "CSRF token validation failed for /auth/signin" at each Organizr login. Organizr sends the API key of the Tautulli homepage item, which Tautulli accepts instead, and without a key it gets the token from Tautulli's login page. PHP Organizr has the same problem (D-234). See [single sign-on](docs/single-sign-on.md#-tautulli).
- Single sign-on to **Komga** works without a rule in the proxy. Komga looks for its session only in its own cookie `KOMGA-SESSION`, never in the `komga_token` cookie that Organizr set, so the user saw Komga's login page. Organizr now sets `KOMGA-SESSION` as well, and a logout drops it. PHP Organizr has the same problem (D-235). See [single sign-on](docs/single-sign-on.md#-komga).
- An old link to a picture works at either address. PHP Organizr kept its own pictures and the ones added by hand in one folder, `plugins/images/tabs/`, and the import moves the added ones to `data/userTabs/`. Links made by hand outside Organizr, such as Healthchecks.io tags, broke. Now `plugins/images/tabs/<name>` also sends an uploaded picture, and `data/userTabs/<name>` leads to the picture of the application with that name (D-238).

## 0.1.5 (2026-12-07)

Images: `ghcr.io/tronyx/organizr-rust:0.1.5` and `ghcr.io/tronyx/organizr-rust:latest`, also on Docker Hub as `tronyx/organizr-rust:0.1.5` and `tronyx/organizr-rust:latest`.

### Added

- **WebP** pictures can be uploaded in **Settings › Image Manager** and the picture chooser, under a name that ends in `.webp`. PHP Organizr takes only GIF, PNG and JPEG. A WebP file with another ending, such as `.png`, is refused with a message that asks for `.webp` (D-233).

### Security

- The image runs on a newer build of its distroless base, with OpenSSL 3.5.10 for CVE-2026-107494 and CVE-2026-124709. Both are denial of service through QUIC, which Organizr doesn't use: it uses rustls and never loads OpenSSL.
- `serde_json` 1.0.157 fixes RUSTSEC-2026-0650: a crafted JSON body could get past the nesting limit and crash the server with a stack overflow. It also fixes RUSTSEC-2026-0649, which needs code that Organizr doesn't have.

## 0.1.4 (2026-12-04)

Images: `ghcr.io/tronyx/organizr-rust:0.1.4` and `ghcr.io/tronyx/organizr-rust:latest`, also on Docker Hub as `tronyx/organizr-rust:0.1.4` and `tronyx/organizr-rust:latest`.

### Added

- A logout of Organizr also ends the **Silo** session that single sign-on opened, when the Silo homepage item has an API key. Before, the person stayed logged in to Silo until they logged out there (D-231). See [single sign-on](docs/single-sign-on.md#-silo).

### Changed

- Single sign-on to **Silo** makes each browser a device of its own at Silo, so one browser can be signed out in Silo without the others. Before, every browser was the same device, **Organizr SSO** (D-231).
- The **Silo** homepage asks Silo less often: the poster that stands in for a wide picture that Silo hasn't stored yet is kept in memory for an hour, and the main profile for five minutes. Before, each homepage asked Silo again for every such card (D-229).

## 0.1.3 (2026-12-04)

Images: `ghcr.io/tronyx/organizr-rust:0.1.3` and `ghcr.io/tronyx/organizr-rust:latest`, also on Docker Hub as `tronyx/organizr-rust:0.1.3` and `tronyx/organizr-rust:latest`.

### Added

- A homepage item for **Silo**, a media server: what plays now and what was added last, with the cards of Plex, Emby and Jellyfin. It uses Silo's own API with the API key of a Silo administrator, and Test Connection names the Silo version. `organizr check` asks Silo for its build when the key is set. Pictures show only for items that Silo's main profile lists (D-229). See [the homepage](docs/homepage.md#-silo).
- **Silo** as a login service: `authBackend` `silo` checks the name and password with Silo. Only a Silo administrator opens an Organizr Admin or Co-Admin account, and a login needs the Silo user name, not the e-mail address (D-230). See [login services](docs/login-services.md#-silo).
- Single sign-on to **Silo**: a login with a password hands Silo's login to the browser, and a script of the reverse proxy on Silo's own site copies it once. When Silo refuses a password that Organizr accepts, Silo isn't asked again until the password changes. The Debug Area lists Silo with the other apps of single sign-on (D-231). See [single sign-on](docs/single-sign-on.md#-silo).
- **Import Silo users** under **Settings › User Management › Import Users** makes an account for each enabled Silo account, with the e-mail address of Silo administrators (D-232).

### Fixed

- In the OG layout, the tabs of the settings and their content are at most 1400px wide and in the middle of the page, as in PHP Organizr. Before, they took the full width (issue #20).
- The settings of a form have the space above them that PHP Organizr gives them, so the help icon of the first field no longer touches the line under the heading, for example in **Bookmark Settings**.

## 0.1.2 (2026-12-04)

Images: `ghcr.io/tronyx/organizr-rust:0.1.2` and `ghcr.io/tronyx/organizr-rust:latest`, also on Docker Hub as `tronyx/organizr-rust:0.1.2` and `tronyx/organizr-rust:latest`.

### Added

- Each bookmark of the bookmark plugin has an **Opens** field: in a new browser tab (the default, as before), in the same browser tab, or inside Organizr, where the address shows in the main area like an iFrame tab. A new **Layout** setting in **Bookmark Settings** shows the categories of the Bookmarks page and the Bookmarks homepage item as rows (as before) or as columns side by side. The API gives each bookmark a `target` field; clients that don't send it get a new tab (D-226, PHP issue causefx/Organizr#1930). See [The bookmark plugin](docs/bookmark-plugin.md).
- A **Shelfmark** homepage item shows the book downloads of [Shelfmark](https://github.com/calibrain/shelfmark), with their status, size, source and progress, and its book requests, with their status and, if you like, whether each is an e-book or an audiobook. Its number counts the active downloads, or the pending requests when nothing downloads. It can join the combined downloader, has a **Test Connection** button and a line in `organizr check`. It needs Shelfmark's admin key; Organizr keeps it sealed and only reads with it (D-227, PHP issue causefx/Organizr#2088). See [Shelfmark](docs/homepage.md#-shelfmark).
- A **Quven** homepage item shows what plays now on a [Quven](https://quven.tv) media server, with the viewer, the device, a progress bar, direct play or transcode and the bit rate, and the numbers of its libraries: films, series, episodes, files and storage. Each part has its own switch. The header names the server and its version and opens it. Its number counts the streams. It reads Quven's read-only Integration API with an integration key (`qvn_…`), which Organizr keeps sealed, and it stays below Quven's limit of 120 requests a minute. It has a **Test Connection** button and a line in `organizr check`. Streams show an icon instead of a poster (D-228, PHP issue causefx/Organizr#2073). See [Quven](docs/homepage.md#-quven).

### Changed

- Overseerr is now called **Seerr**, its new name upstream, everywhere: the homepage item, the single sign-on section, the connection test, the help and the docs. The item shows the Seerr logo, which is also offered as a tab picture. Its settings keys are renamed too (`overseerrURL` is `seerrURL`, `homepageOverseerrEnabled` is `homepageSeerrEnabled` and so on), and the server moves the stored values to the new keys when it starts, so nothing needs to be set again. An import from PHP Organizr reads the old keys. The routes are `/api/v2/homepage/seerr/…` and `POST /api/v2/test/seerr`; the old `overseerr` routes still answer, and `PUT /api/v2/config` still takes the old keys. The homepage item keeps the class `org-item-overseerr` for custom CSS (D-225, issue #16).

## 0.1.1 (2026-12-03)

Images: `ghcr.io/tronyx/organizr-rust:0.1.1` and `ghcr.io/tronyx/organizr-rust:latest`, also on Docker Hub as `tronyx/organizr-rust:0.1.1` and `tronyx/organizr-rust:latest`.

### Added

- The images are also published on Docker Hub as `tronyx/organizr-rust`, with the same tags as on GHCR. The README is the image's overview there, and the `dockerhub-description` workflow keeps it in step with `main`.

### Changed

- The mail plugin is named **E-mail** in **Settings › Plugins**, with a card picture of its own, and its entry in `GET /plugins` credits Organizr Rust. It sends with its own code, not the PHPMailer library that PHP Organizr names. The settings keys (`PHPMAILER-…`) stay, so imports and scripts keep working (D-223).

### Fixed

- The rows of **Settings › Tab Editor › Tabs** can be dragged into their order again, as in PHP Organizr: each row has a grip with three dots, and the drop saves the order at once. The Categories editor works the same way. The up and down arrow buttons are gone: from the keyboard, the Up and Down keys on the grip move the row (D-224, issue #14).
- **Settings › Tab Editor › Tabs** looks and works more like PHP Organizr. It has a line between the rows and a darker column for the grips. Pointing at a tab's name shows its address. A tab that belongs to a homepage item, such as Sonarr or Plex, has a small house button beside its name that opens the item's settings. The Categories editor gets the lines and the grip column too, and its `#` heading now sits over the pictures. The tables of **Manage Groups** and **Active Tokens** get PHP's row lines as well.

## 0.1.0 (2026-12-03)

The first release. Images: `ghcr.io/tronyx/organizr-rust:0.1.0` and `ghcr.io/tronyx/organizr-rust:latest`.

Organizr Rust is a rewrite of PHP Organizr 2.1.5000 in Rust and Svelte. It keeps the API, the settings and the look of PHP Organizr, and an import moves a PHP install over. [Release notes](docs/release-notes.md) say what works as in PHP and what you'll notice is different, and [the deviations](docs/deviations.md) list every difference with its reason.

### Added

- Everything of PHP Organizr 2.1.5000: tabs and categories, users and groups, the homepage items, the settings pages, single sign-on, the login services (Plex, LDAP, FTP, Emby, Jellyfin), OpenID Connect, the second factor, and the plugins (invites, e-mail, speed test, health checks, bookmarks and chat).
- `organizr import` moves a PHP install: the settings, users, groups, tabs, categories, homepage, pictures and custom certificate. See [Moving from PHP Organizr](docs/moving-from-php.md).
- The **Inactivity Lock** works: after the set minutes without activity, the account of an Admin or Co-Admin (or the groups you pick) locks, as in PHP Organizr. A touch, scrolling, a click into a framed tab and activity in another Organizr tab of the browser count as activity too, so a phone or a second tab no longer locks you while you work (D-209).
- The import report lists the breaking changes that apply to the imported install, and [Moving from PHP Organizr](docs/moving-from-php.md) lists every one in a caution box.
- After an import, an Admin sees the breaking changes that the import found at the top of the page, until an Admin hides them (D-158).
- SQLite or PostgreSQL, chosen with `ORGANIZR_DATABASE_URL`, and `organizr move-to-postgres` to move an install from SQLite to PostgreSQL. See [Choosing a database](docs/choosing-a-database.md).
- The set-up wizard chooses the database: **SQLite (recommended)** or **PostgreSQL**. **Test connection** checks the PostgreSQL server and says in plain words what's wrong, and **Save and restart** keeps the choice in `database.url` in the data folder and starts Organizr again on it. `ORGANIZR_DATABASE_URL` still wins when it's set. See [Choosing a database](docs/choosing-a-database.md#-the-wizard-chooses-the-database) (D-211).
- The set-up wizard moves a PHP Organizr install from the backup that PHP Organizr makes: pick **Move from PHP Organizr**, choose the zip, read the report, and select **Import**. The last page offers **Download secret.key**, then you log in with your old name and password. `organizr import` stays for large installs and scripts. See [Moving from PHP Organizr](docs/moving-from-php.md) (D-211).
- The modern layout, with brand themes (Plex, Jellyfin, Emby, Silo) and scene themes. Each person picks a layout, theme and color set. See [Appearance](docs/appearance.md).
- The Plex Libraries plugin shares and unshares the libraries of your Plex server (D-121).
- The Netronome homepage item shows the last speed test of a Netronome install (D-128).
- The GeoMetrikks homepage item shows the stat cards of GeoMetrikks' Overview page: traffic, HTTP status codes, performance and bandwidth, and traffic origin, each with its own switch, for the last hour, 24 hours, 7 days or 30 days. Three more sections, off by default, show instances, ingestion and CrowdSec (they need GeoMetrikks 0.24 or later) (D-215). See [GeoMetrikks](docs/homepage.md#-geometrikks).
- An Admin or a Co-Admin removes the second factor of a user who lost the authenticator app, in **Manage Users** or with `organizr reset-second-factor --user <name>` (D-129). See [Lost your phone?](docs/second-factor.md#-lost-your-phone).
- `organizr check` asks your services what a login and the homepage ask them, all at once. See [Checking your services](docs/checking-your-services.md).
- `organizr restore` puts a backup back. See [Backups](docs/backups.md).
- Plugins by other authors are WebAssembly extensions, run in a sandbox. See [Extensions](docs/extensions.md).
- A settings page reminds you to save. **Save** wiggles at your first change and keeps a yellow ring until you save or undo it. The first try to leave the page, or to close a settings window, stays put: **Save** shakes hard and a note says that you have unsaved changes. The second try leaves without saving. Closing or reloading the browser tab asks first. With reduced motion turned on in your system, nothing moves.
- `window.activeInfo` is back, as in PHP Organizr: custom scripts and the browser console can read the tabs, the user, the settings and the browser facts again. It holds no token and no cookie value, and it's read-only (D-219, issue #11).
- The **Debug Area** in the menu of your account, for the groups of **Minimum Authentication for Debug Area**, as in PHP Organizr: the install, your request, your account and each app of single sign-on, with **Copy** for a support request. It has no box that runs JavaScript (D-220, issue #12). See [Troubleshooting](docs/troubleshooting.md#-the-debug-area).
- qBittorrent 5.2 and later can connect with their API key: a new **API Key** field in the qBittorrent settings. Organizr then needs no login, so a wrong password can't get its address banned (D-212).

### Changed

- The page **Account** shows no password fields to a user who logs in only through LDAP, FTP, Plex, Emby or Jellyfin (**Backend Only**), and says to change the password there. With **Organizr DB + Backend**, a note says that a login through the service replaces the password set here. Admins and Co-Admins see the fields as before (D-213, PHP Organizr issue #1662).
- **Use Random Media Wallpaper From Media Server** has more to pick from: each load of **Recently added** for Plex, Emby or Jellyfin also keeps the wide pictures of its items. Before, only what played while Organizr was open counted, so the wallpaper hardly ever changed (D-214, PHP Organizr issue #1937).
- One container, with no PHP, web server or cron. Updates mean pulling a new image.
- The set-up wizard asks for a set-up code from the log, so nobody else can take over a new install.
- The set-up code lasts until the install is set up. It no longer changes at each start, so the wizard's own restart doesn't ask for a new one (D-211).
- The pages are new, so custom CSS written for PHP needs the names in [Custom CSS](docs/custom-css.md). Custom JavaScript runs only when the server starts with `ORGANIZR_CUSTOM_JS=1`.
- The settings pages group the settings by topic. The Auth proxy section of PHP isn't shown, because this version logs nobody in from a header; [Forward auth](docs/forward-auth.md) and [OpenID Connect](docs/openid-connect.md) do that job (D-96).
- Dates show as PHP shows them, in the local time of the browser: "Nov 18, 2026 1:02 PM" in Manage Users, and "November 18, 2026 1:02 PM" for sessions, chat messages and donations.
- Each service of the health checks plugin has an **API key** switch. Only a service with the switch on gets Organizr's API key; services from before the switch keep getting it, and new or imported ones start with it off (D-130).
- The Netdata homepage item asks the v3 API of Netdata, so it needs Netdata 2.x. An install without the v3 API shows "Netdata answered without the v3 API: update Netdata to use this item." and no numbers. The check is remembered for 5 minutes for each address (D-201).
- A Netdata chart can show **Pick from Netdata**: any context of your install, chosen from a list. The settings page loads the list from the new route `GET /homepage/netdata/contexts`, for Admins (D-201).
- A Netdata chart has **Mount or interface**, to read one mount point (disk space, default `/`), one disk or one network interface (D-201).
- The color of a Netdata chart follows its value: green, orange from **Warning** and red from **Critical**, as percent of the ring. **Fixed** keeps one color, as in PHP Organizr, and imported colors stay fixed (D-201).
- A Netdata chart has **Max**, the top of the scale. Empty uses the highest value of the last 9 minutes, as before (D-201).
- **Display** of a Netdata chart (the old **Chart**) has **Ring**, **Gauge** and the new **Number**, which shows the value and the unit only (D-201).
- The Netdata item has a new look: rings and gauges with the value and the unit inside, a gauge with flat ends, 11 ticks and the limits under it, and the charts in one centered row. The new classes for custom CSS are in [Custom CSS](docs/custom-css.md).
- The Netdata item has a **Token** setting, `netdataToken`, for a Netdata that asks for one. It goes only to the address of the item (D-201).
- A custom Netdata chart that names another install in `netdata` gets only its own `token` key, never the token of the item (D-201).
- The Weather and air homepage item gets its data from Open-Meteo, which needs no API key. It shows the weather now, the next 8 hours and 5 days from today with weather icons, the US or European air quality index with PM2.5, PM10, ozone and NO₂, and the pollen in Europe. A new **Air Quality Index** setting picks the index (D-202).
- **Find a Place** in the Weather-Air settings searches for a city or postcode and fills **Latitude**, **Longitude** and the new **Place Name**, which the card shows (D-202).
- The Weather and air item uses the full width of the homepage. The weather now, the air quality and the pollen are tiles in one row, the next hours and the days are two tiles under them, and the text is larger. Its title looks like that of the other items.
- The Weather and air item has some color: each weather icon in the color of what it shows (a yellow sun, an off-white moon, gray clouds, blue rain, cyan sleet, icy snow, violet thunder), the chance of rain in blue, each day's high warm and its low cool, and the pollen level from green to red. The colors adapt to light and dark themes.
- The Pi-hole item shows four colored tiles, as the AdGuard Home item does: Total Queries, Queries Blocked, Percent Blocked and Domains on Blocklist. Under them it lists the 5 most blocked domains with their counts, instead of every blocked domain. The numbers are Pi-hole's live summary, so they no longer lag by up to a minute (D-203).
- The Pi-hole item also lists the top 5 clients by blocked queries, the top 5 permitted domains and the top 5 clients by all queries, next to the top blocked domains. The four lists are as wide as the tiles above them (D-205).
- The **API Version** of qBittorrent is **V2** by default. qBittorrent 4.2 and later have no version 1. A saved V1 stays as it is (D-206).
- Jellyfin's **Recently added** and the details of a poster use Jellyfin's newer routes (`/Items/Latest` and `/Items/{id}` with the user in the query), so they keep working when Jellyfin drops the old routes. They need Jellyfin 10.9 or later. Emby is unchanged (D-210).
- The downloader items (SABnzbd, NZBGet, Transmission, qBittorrent, Deluge, rTorrent, uTorrent, JDownloader and the Sonarr and Radarr queues) look as in PHP Organizr. A header shows the downloader's picture, which turns gray while SABnzbd is paused, its pause button, and at the right the **Queue** and **History** tabs or a **Refresh** button. The queue is PHP's table without a head row: the columns of PHP, such as the category, size, protocol, folder or speeds, and a large bar with the percent on it. On a phone only the name and the bar are left, so the table no longer scrolls sideways. In the combined item the header is the row of pictures, as in PHP.
- SABnzbd pauses and resumes one download with a pause or play icon, as in PHP, instead of a text button.
- The Sonarr queue shows the series, the episode (S02E03) and the episode's title in their own columns, as in PHP.
- The Jackett and Prowlarr items look as in PHP Organizr: a header with the picture and the name, a **Search** heading over a full-width search box, and a **Results** heading over a striped table. A click on a column heading sorts the releases by it, and the releases come 10 to a page, with a pager and **Show** to pick 10, 25, 50 or 100 a page.
- In the combined downloader item, the open downloader's tab is darker with a white line under it, the row of pictures is lower, and a long count no longer runs into the next picture.

### Fixed

- **Libraries to Exclude** of the Plex and Tautulli homepage items and **Libraries** of the Invites plugin list the libraries to pick from, as in PHP Organizr, instead of an empty text box. When a list of libraries can't be read (here and for Komga and the Plex Libraries plugin), the form says why, for example that plex.tv refused the token. The Plex Libraries plugin lists every library of the server, also without a share (D-221, issue #7).
- The import of a PHP backup no longer loses the pictures that were in `plugins/images`, such as those of categories, groups, the logo and the login wallpaper. PHP's backup holds only its folder `data`, so the set-up wizard now lists these pictures under **Pictures missing from the backup** and takes each one as an upload. A **Login Wallpaper** that lists several pictures, separated by commas, now moves each one (D-211, issue #9).
- The code of the second factor is a step of its own: after a login with Plex or with a password, the page says the first step worked and shows only the code field, with **Back** to start over. Before, the code field appeared under the empty name and password fields, which looked like a failed Plex login (D-218, issue #8).
- Closing a tab shows the tab you viewed last before it, instead of the homepage, and no longer closes the categories of the menu (D-217, issue #5).
- Tabs that are loaded glow in the menu, as in PHP Organizr, in the menu accent of each color set, so you can tell them from tabs not opened yet (issue #6).
- **Hide Registration** and **Disable Recover Password** work: the login page hides **Make an account** and **Forgot your password?**, and their pages show the login page instead (D-216, issue #9).
- **Use Invite Code** moved from the login page to the **Guest** menu at the top right, as in PHP Organizr. The menu shows when the Invites plugin is on (issue #9).
- Logout loads the start page fresh, as PHP Organizr does, so you land on the login page and nothing of the logged-in page, such as an open tab, stays behind. The logout of the lock screen does the same (issue #10).
- The Debug Area says whether this browser has the single sign-on cookies of Tautulli and Overseerr. Before, it always said "No", as PHP Organizr does. For a Tautulli under a path, whose cookie never reaches Organizr, it says that the cookie is not visible there (D-222).
- The **Minimal Login Screen** shows the **Login Wallpaper** behind the login box, as PHP Organizr does. Before, it showed the box on a plain background (issue #9).
- Logout answers at once when the user logged in to Komga as well. Organizr ended the Komga session before it answered, so a Komga that was slow or out of reach held the page on the logged-in view for up to 10 seconds. It now ends the Komga session in the background (issue #10).
- The modern sidebar no longer jumps down when it opens from the column of icons: the **Navigation** heading keeps its place in both, with its word hidden in the column (issue #4).
- A wrong password writes `Wrong Password` in the log again, and a wrong second-factor code `Incorrect 2FA`, with the typed name as the user, as in PHP Organizr. Existing fail2ban filters for Organizr match again. See [fail2ban](docs/log.md#-fail2ban) (issue #13).
- A failing part of the GeoMetrikks item no longer empties the whole card. Each section shows its own note, and the card shows one error line only when every request failed (D-215).
- The GeoMetrikks key messages name the real cause: the key has expired, is wrong or revoked, GeoMetrikks cannot check keys right now, or no key is set. A URL without a key shows the card and says "No API key is set" (D-215).
- Test Connection for GeoMetrikks names the GeoMetrikks version and the key, for example `Connected to GeoMetrikks 0.27.0 with the read key "Read-Only"` (D-215).
- The GeoMetrikks cards show sizes under 1 KB in bytes and times under 1 ms in microseconds, as GeoMetrikks shows them (D-215).
- Tabs that stay open in the background keep their full size, so a page in a frame (a dashboard, a chart) no longer draws itself at the wrong size and stays that way when you come back (PHP Organizr issue #2089).
- On a phone, the browser's bar takes the background color of your theme and color set, and changes with them (PHP Organizr issue #1773).
- The link in the details of a Plex, Emby or Jellyfin poster opens in the Organizr tab that **Tab Name** names, by name or number, when that tab opens in a frame. Before, it always opened a new browser tab (PHP Organizr issues #1884 and #1918).
- A stored password, token or key can be removed in the settings: the new trash button next to the field removes it at the next **Save**. Before, an empty field always kept the stored value.
- A Pi-hole address that ends in `/admin`, as Pi-hole 5 addresses did, works with Pi-hole 6. Before, the test said "Login failed" (D-203).
- When Pi-hole refuses the connection, the error says that Pi-hole 6 serves its API on the port of its web interface (D-203).
- With an app password, the Pi-hole item no longer stops with "Login failed" after a few minutes. Pi-hole doesn't let an app password remove old sessions, so each refresh left one open until all 16 were in use. Organizr now logs out after each refresh and each Test Connection (D-204).
- When all of Pi-hole's sessions are in use, the error says so and when they end, instead of "Login failed" (D-204).
- Radarr films in the calendar show their rating again. Radarr 4 and later rate a film by source, and the rating was always 0 (D-207).
- Radarr and Lidarr releases are on their own day in the calendar, also west of UTC. Before, they were on the day before, and a Lidarr album showed a time of day (D-207).
- Lidarr albums in the calendar show their cover. Lidarr 3 sends no pictures of the artist (D-207).
- A SABnzbd download that is complete no longer shows a **Pause** button, and its time left is no longer 0:00:00.
- The **Queue** and **History** tabs of SABnzbd and NZBGet show only their words on a wide screen. Their icons showed too; a phone still shows only the icons.
- **Hide Completed** and **Hide Seeding** of qBittorrent work with qBittorrent 5, which says "stopped" where 4 said "paused" (D-206).
- When qBittorrent refuses the torrent list, the item and Test Connection show an error instead of an empty queue (D-206).
- With API Version V1 on qBittorrent 4.2 or later, the error says to choose V2 instead of "Could not get session ID" (D-206).
- A Prowlarr download that fails shows Prowlarr's reason, for example that the release is no longer in its cache, instead of "Unknown error" (D-208).
- The Weather and air item works again. BreezoMeter, which it asked, shut its API down in 2024 (D-202).
- The menu shows the response time of a tab's ping only when Show Ping Time (Tab Editor › Tab Options › Ping and sounds) is on and the user has the level of Minimum Authentication for Time Display, as in PHP Organizr. Before, it showed the time to everyone the ping was shown to, whatever these settings said.
- The jobs of a schedule start once per minute. The server could wake a few milliseconds before the minute and start the jobs of the minute before a second time; a job that still ran then logged "the job still runs; this start is left out".
- The settings of a plugin open in a wide window, as in PHP Organizr: ten of the twelve columns of a wide screen. The table of the HealthChecks services fits in it without scrolling to the side.
- The long lists of the Tautulli item, such as Movie Libraries, show a thin scroll bar, as in PHP Organizr. Before, the scroll bar was hidden, so nothing showed that a list went on.
- The files in a backup zip carry the date of their last change, and only a file of 2 GiB or more is stored as ZIP64. Before, every file was dated 1980-01-01, and simple unzip tools, such as the one of BusyBox, showed wrong sizes.
- Album covers in the poster rows of the homepage show as in PHP Organizr: a square cover with a darkened copy of it above and below, instead of a cover stretched to the shape of a poster.
- The network charts of the Netdata item work with a Netdata in Docker. Such a Netdata either has no `system.net` or a `system.net` that answers only zeros, so Network In showed nothing. The item now moves on to `system.ip` (D-201).
- A Netdata chart without a number says why and never shows 0. Network Out showed 0 when Netdata had no number (D-201).
- The disk charts of the Netdata item show the right unit. KiB/s was divided by 1000 and shown as MiB/s. The unit now scales by 1024 (D-201).

### Security

- The library `curve25519-dalek`, which the OpenID Connect login uses, is at 5.1.0, for RUSTSEC-2026-0620. Organizr doesn't build the affected AVX-512 code, so no install was open to it.
- A request body may pause for at most a minute, and Organizr keeps at most 4,096 connections open at once (fewer when the limit of open files is lower), so slow or idle clients can't hold the server (D-200).
- Session cookies that another host of your cookie domain plants can no longer log a user out after every login: Organizr leaves the real cookie alone and also drops plants at `/api/v2/` (D-145).
- Names that differ only by spaces, letter case or wide letters share one count of failed logins, and a login name with hidden characters is refused, so look-alike names can't get around the lock-out at LDAP, FTP, Emby or Jellyfin (D-199).
- Host names in the lists of a forward auth path are looked up only when the check comes from a trusted proxy, so a visitor who reaches Organizr directly can't make it run DNS lookups (D-141).
- Requests to your services send no `Referer`, so a redirect can't hand an API key from the address to another host (D-165).
- A `#` in the address of a forward auth check no longer makes a visitor's allow list count as one the proxy wrote (D-157).
- The picture cache names an Emby or Jellyfin picture after the picture it fetched, so nobody can put one picture under the name of another, as for Plex (D-153).
- A new e-mail address, a change of the second factor, an unlinked OpenID Connect provider and a password stored from a login service now end the other sessions of the account, as a new password does (D-146).
- A Co-Admin can no longer rename or delete another Co-Admin; only an Admin does that (D-188).
- A password check keeps its place in the queue until it ends, also when the client hangs up, so the limit on password checks running at once holds (D-140).
- A login with the password from a recovery e-mail, or through a login service, changes the account only after its second factor passed (D-198).
- Only an Admin changes the mail server, the switch of the mail plugin and the password-reset e-mail, since that e-mail carries a new password of any account, the Admin's too (D-197).
- Secrets (passwords, tokens and API keys of your services) are stored encrypted with a key of the install, and the API shows them masked. See [Secrets](docs/secrets.md).
- A login through Plex or Emby Connect never opens an Admin or Co-Admin account, except the Plex owner's, and no outside service replaces an Admin or Co-Admin password (D-127).
- Proxy headers are believed only from the proxies in `ORGANIZR_TRUSTED_PROXIES`, and wrong passwords lock the client out for a while.
- Custom HTML items run in a closed frame unless you trust them, and the About page loads nothing from other sites.
- Only an Admin trusts a custom HTML item or changes the HTML of a trusted one (D-131).
- Only an Admin changes the sign-in settings, the Plex owner and the logins that skip the second factor. While a login uses the Emby or Jellyfin server, only an Admin changes its address (D-132).
- Only an Admin changes the OpenID Connect settings, which pick the providers and the group a login gives (D-133).
- Only an Admin changes the services of the health checks plugin, which can get the API key (D-134).
- Only an Admin switches single sign-on on, and only an Admin changes the address of an application while its single sign-on is on (D-135).
- With a group in the path, the query of a forward auth check can't lower the group or add an allow list. Caddy sends the visitor's query along, so before this anyone could pass with `?group=999` (D-136).
- Organizr sends no request to a service address that is only a path, such as `/sonarr`, since its host came from the caller. Enter the full address of each service (D-137).
- `ORGANIZR_ALLOWED_HOSTS` brings back service addresses that are only a path, such as `/sonarr`, for the host names you list (D-154).
- **Allowed Hosts** and **Trusted Proxies** are also settings on Login & Security; the variables win. The first Admin login after an import stores its host (D-155).
- E-mails name the site from **Domain Link Override** only, never from the request. The set-up and an Admin login fill it in (D-138).
- A login, registration password, invite code or lock-screen password counts toward the lock-out before it's checked, so many attempts at once get no more tries than the limit (D-139).
- Only a few password checks run at once, as many as the server has processors; the others wait their turn, and after 10 seconds get `503` (D-140).
- The lists of forward auth take host names only in the path, count their first 100 entries, and remember a lookup for a minute (D-141, D-157).
- An allow list in the query of a forward auth check counts again when a trusted proxy wrote that query itself (D-157).
- iCal calendars are read with limits on their repeats and events, away from the request threads, and kept for 5 minutes (D-142).
- One call of an extension has 64 MiB of memory for all its memories and tables together (D-143).
- The GET routes that set up the Bookmarks and Plex Libraries tabs, and the one that sends the test e-mail, refuse requests from other sites (D-144).
- A session cookie that another host of the cookie domain plants hides no session and is dropped (D-145).
- A new password ends the other sessions of the account; a login with a recovery password ends all from before (D-146).
- A backup leaves out the key file that the server uses, also when `ORGANIZR_SECRET_KEY_FILE` puts it elsewhere in the data folder (D-147).
- An imported Admin or Co-Admin account linked to an OpenID Connect provider is taken at the first login only by its own checked e-mail address, never by its name (D-148, D-156).
- **Make an Emby user** works only while the invites are set to Emby; a Plex invite can't make an Emby user (D-149).
- The Komga master password goes with the e-mail address of the Plex account, not the address users can edit (D-150).
- With **Limit to User** for Overseerr, the details of a title name nobody who asked for it, for users (D-151).
- A user's donation history shows the payments Organizr marked with the account at Stripe, not every payment with the account's e-mail (D-152).
- The cache names a Plex picture after the picture itself, and only pictures of the Plex library are fetched (D-153).
- A code of the second factor works for one login; the same code or an older one is refused (D-159).
- The recovery e-mail goes to the stored address of the account, and a login with the old password or a new password ends the recovery password (D-160).
- The name and the e-mail address of an account share one count of failed logins (D-161).
- `PUT /config` refuses an API key with characters outside ASCII, which never worked (D-162).
- A login ends the session that the browser had before (D-163).
- Nobody can make the Co-Admin group the default group, so new accounts never get Co-Admin access (D-164).
- A request that carries a key in a header, such as `X-Api-Key`, follows a redirect only on the same host, so the key goes to no other host (D-165).
- The address of an Uptime Kuma monitor shows no user name or password (D-166).
- The lists of sponsors are kept for 10 minutes, and the answers of Open Collective, GitHub, SickRage and CouchPotato have a largest size (D-167).
- A picture can't get the name of a Windows device, such as `con.png` (D-168).
- A backup leaves out the backup folder and the live database file however their paths are written, so it never holds earlier backups or the live database (D-169).
- Behind a proxy that is not trusted, a forward auth allow list lets nobody through by the proxy's address, which every visitor shares (D-170).
- The address to come back to after a forward auth login is encoded as one value of the query (D-171).
- A cron schedule whose step counts past the largest number, such as `5/4294967295`, is refused (D-172).
- Only Organizr itself may put an answer of the server in a frame: every answer sends `X-Frame-Options` and `frame-ancestors` (D-173).
- A tab address that runs a script, such as `javascript:`, is refused, and the interface never opens one in a frame or a link (D-174).
- The JellyStat details ask Jellyfin or Emby only for a caller who has the level of that server on the homepage (D-175).
- The Overseerr list asks Overseerr for at most 50 requests at a time, or for the **Item Limit** when that is larger (D-176).
- The Tautulli statistic of the top libraries needs the level of the libraries (D-177).
- Single sign-on cookies that are hidden from scripts stay hidden over plain HTTP (D-178).
- The title, the site address and the logo address are written as text in the HTML of an e-mail (D-179).
- An invite counts as "already has access" only when plex.tv says so; another refusal leaves the code for another try (D-180).
- An invite never makes a Komga account with the `ADMIN` role (D-181).
- Guests never make, list or delete invites, whatever level the invites plugin names (D-182).
- Only an Admin changes the backup folder, whose zip files the backup routes list, send and delete (D-183).
- An OpenID Connect login links an existing account by its user name only through `preferred_username`, never by the display name (D-184).
- A new password or a new e-mail address of the own account needs the current password (D-185).
- Turning the own second factor on needs the password; replacing it or turning it off needs the password or a code of the second factor (D-186).
- A link of the own account to an OpenID Connect provider needs the password of the account (D-187).
- Only an Admin changes the password, the e-mail address, the lock or the group of a Co-Admin, or removes its second factor; a Co-Admin keeps those for the own account (D-188).
- Only an Admin changes the custom style sheets, which go into every page (D-189).
- Only an Admin purges a log file (D-190).
- A Co-Admin who changes the address of a service enters its stored secrets again in the same save (D-191).
- `ORGANIZR_SESSION_COOKIE_HOST_ONLY=1` makes the session cookie one for the host of Organizr alone, for installs without forward auth on other hosts.
- An OpenID Connect login comes back to Organizr once: a copy of its login cookie is refused until the cookie expires.
- The approval of an extension also names the level of callers that the dialog showed, and a call of an extension ends after 30 seconds, also while it waits.
- The image runs on a newer build of its distroless base, with the fixed `libzstd` for CVE-2026-124851.
- The weekly scan of the published images files the vulnerabilities that have a fix in the Security tab, once the repository is public. See [Releases and images](docs/releases.md#-the-weekly-scan).
- OpenID Connect links an existing account by e-mail address only when the provider says it checked the address; a missing `email_verified` no longer counts (D-192).
- A member who is not an Admin can have only 10 invite e-mails sent in 24 hours (D-193).
- A health check that sends the API key no longer follows a redirect to another host; the service then counts as down (D-194).
- The shared fallback account of Ombi, Overseerr or Petio goes only to users who see the homepage item or a tab of that application (D-195).
- The Netdata and OctoPrint items no longer send the address of the service to viewers, except the OctoPrint address when the webcam stream needs it (D-196).
- An extension download from the marketplace checks every redirect as it checks the first address, so a redirect cannot lead to this computer or a private network.
- An extension download from the marketplace connects to the address it checked, so a name that changes its address between the check and the request cannot lead it to this computer or a private network.
- A wrong password for the unlink from an OpenID Connect provider counts toward the login limit.
- An extension gets the header `x-organizr-same-site` (`true` or `false`) with each call, so it can tell whether a page of Organizr sent a GET or HEAD request.

### Documentation

- The docs, the compose examples and the security policy use the image tag `latest`, the newest release. `develop` stays for the newest, less tested build.
- The pages with host commands that use `sudo` (installation, configuration, importing, moving from PHP Organizr, secrets and troubleshooting) say to leave out `sudo` when you're logged in as root, for example on Unraid or Proxmox.
- The docs are rewritten to be easier to follow, with screenshots, a [security policy](SECURITY.md) and a [contributing guide](CONTRIBUTING.md).
- The reverse proxy and forward auth steps for Caddy, SWAG and Nginx Proxy Manager are tested. In NPM, the lines that pass the user to an application belong in a custom location for `/`, or a forged `X-Organizr-User` reaches the application. See [Forward auth](docs/forward-auth.md#-passing-the-user-to-the-application).
- [Settings that could be removed](docs/unused-settings.md) lists the 82 settings from PHP that this version stores but never reads.
