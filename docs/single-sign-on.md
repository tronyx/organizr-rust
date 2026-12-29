# 🔗 Single sign-on

[← All documentation](README.md)

Log in to Organizr once, and you're logged in to your other applications too: **Plex Web, Ombi, Seerr, Tautulli, Petio, Komga, Jellyfin and Silo**. No second login screen when you open a tab. You need this page if your users keep asking "why do I have to log in again?"

## 🧠 How it works

When someone logs in to Organizr, Organizr asks each application for a session for that user. It hands each session to the browser as the same cookie the application would set after its own login. When the person opens the application, the browser sends the cookie, and the application sees a logged-in user.

What Organizr uses to ask:

- **After a Plex login**, the user's Plex token. See [Logging in with a Plex account](plex-login.md).
- **After a login with an Organizr password**, the user name (or e-mail address) and that password. This works when the user has the same name and password in the application.

A logout of Organizr makes the browser drop the cookies.

### 🌍 Everything on one domain

The cookies are set for the whole domain, for example `.example.com`. So the applications and Organizr must share it: `organizr.example.com`, `ombi.example.com`, and so on. An application reached by another domain, or by an IP address, doesn't get the cookies.

> [!WARNING]
> **Every site under that domain receives the cookies**, including the Organizr login cookie, whether it's one of your apps or not. A compromised or untrusted app on a sibling subdomain can read every visitor's Organizr session. Put only applications you trust under the same domain as Organizr. Such an app could also set a cookie with the name of the Organizr login cookie; Organizr looks at each one it gets, and drops the ones that name no session (D-145).

## 🚀 Set it up

1. Log in as an Admin. Single sign-on sends the password of every login to the applications, so only an Admin can switch it on, and only an Admin can change the address of an application while its single sign-on is on. A Co-Admin sees these settings but can't change them (D-135).
2. Open **Settings › System Settings › SSO**. Each application has its own section.
3. For each application you want, fill in its section and switch on **Enable**:

   | Section | What to fill in |
   |---|---|
   | **Plex** | **API Key/Token**, **Plex Machine ID** and **Plex Admin Username or Email** (the same settings as the [Plex login](plex-login.md#-set-it-up)) |
   | **Tautulli** | **Multiple URL's** (one address or several) and **Minimum Authentication** |
   | **Seerr** | **URL**, **API Key/Token**, and optionally a [fallback user](#-fallback-users) |
   | **Petio** | **URL**, **API Key/Token**, and optionally a [fallback user](#-fallback-users) |
   | **Ombi** | **URL**, **API Key/Token**, and optionally a [fallback user](#-fallback-users) |
   | **Jellyfin** | **Jellyfin API URL** and **Jellyfin SSO URL** (see [Jellyfin](#-jellyfin)) |
   | **Komga** | **URL**, **Minimum Authentication**, and the [Komga](#-komga) passwords |
   | **Silo** | **Silo API URL**, and a script on Silo's site (see [Silo](#-silo)) |

4. Select **Save**.
5. Log out and log in again. Sessions are only made at a login.

### 📋 The switches and cookies

| Application | Switch | Address setting | Cookie it gets |
|---|---|---|---|
| Plex Web | `ssoPlex` | | `mpt`, the user's Plex token |
| Ombi | `ssoOmbi` | `ombiURL` | `Auth` |
| Seerr | `ssoSeerr` | `seerrURL` | `connect.sid` |
| Tautulli | `ssoTautulli` | `tautulliURL` | `tautulli_token_<id of the install>` |
| Petio | `ssoPetio` | `petioURL` | `petio_jwt` |
| Komga | `ssoKomga` | `komgaURL` | `komga_token` and `KOMGA-SESSION`. See [Komga](#-komga) |
| Jellyfin | `ssoJellyfin` | `jellyfinURL` and `jellyfinSSOURL` | `jellyfin_credentials` and `user-<user>-<server>`. See [Jellyfin](#-jellyfin) |
| Silo | `ssoSilo` | `siloURL` | `silo_refresh_token`. See [Silo](#-silo) |

Seerr is the new name of Overseerr. The settings that were `ssoOverseerr`, `overseerrURL` and so on are now `ssoSeerr`, `seerrURL` and so on; Organizr moves saved values over when it starts (D-225). The cookie keeps its name `connect.sid`, because Seerr itself reads it.

> [!CAUTION]
> **The Plex cookie holds the user's Plex token, and scripts on any page of your domain can read it.** Plex Web needs it that way. Switch on SSO for Plex only when you trust every application on the domain.

## 🛟 Fallback users

Ombi, Seerr and Petio can have a fallback user: `ombiFallbackUser` with `ombiFallbackPassword`, `seerrFallbackUser` with `seerrFallbackPassword`, and `petioFallbackUser` with `petioFallbackPassword`. (The form labels them **… Fallback Email** and **… Fallback Password**.) A user the application doesn't know is then logged in as the fallback user. Without a fallback user, such a user simply gets no session for that application.

For Seerr, the fallback user is an e-mail address.

A user gets the fallback account only when the user sees the application in Organizr: the user has the level of its homepage item (**Ombi** and **Seerr**, Co-Admins by default), or sees an enabled tab of it. A tab counts when its name or address holds the name of the application, such as a tab **Ombi** or `https://example.com/petio/`, or when its address is on the host and port of the application's **URL**. Petio has no homepage item, so for Petio only a tab counts. PHP Organizr gives the fallback account to every user (D-195).

> [!WARNING]
> **Everyone the application doesn't know, and who sees the application, gets the rights of the fallback account**: guests who signed up with the registration password included. Make it an account with the fewest rights, never an admin of the application.

## 📥 Ombi imports its users

When someone's first login through Plex or Emby creates their Organizr account, Organizr asks Ombi to import the users of that media server, as PHP Organizr does. So Ombi knows the new person, and SSO to Ombi works for them right away.

This happens when **Authentication Backend** (`authBackend`) is `plex` or one of the Emby backends, and Ombi's **URL** (`ombiURL`) and **API Key/Token** (`ombiToken`) are set. Organizr doesn't wait for Ombi: the login goes on, and the log says whether Ombi ran the import (D-124).

## 📊 Tautulli

> [!IMPORTANT]
> **Enter Tautulli's API key in the Tautulli homepage item, even if you don't show that item.** Single sign-on takes the key from there: open **Settings › Tab Editor › Homepage Items › Tautulli**, and copy the key from Tautulli's **Settings › Web Interface › API** into **Multiple API Key/Token's**. With more than one Tautulli in **Multiple URL's**, enter their keys in the same order, with commas between them. Without a key, Organizr signs in the way a browser does, through Tautulli's login page. That works too, but it takes an extra request and can break when Tautulli changes its login page.

- **Multiple URL's** (`tautulliURL`) can hold more than one address, with commas between them. Each Tautulli install gets its own cookie, at the path of the install.
- **Minimum Authentication** (`ssoTautulliAuth`) is a level. Only users of that level, or with more access, get a Tautulli session.
- **Multiple API Key/Token's** (`tautulliApikey`), in the settings of the Tautulli homepage item, also serves single sign-on. Tautulli 2.19 and later refuse a sign-in without a CSRF token, except one that carries the API key. Each address of **Multiple URL's** gets the key at the same place in the list, so a single key goes to the first address. An address without a key gets a token from Tautulli's login page first, as a browser does. That also works, but enter the key if you can: it takes one request, and it doesn't depend on the look of Tautulli's login page (D-234).

> [!TIP]
> If Tautulli logs `CSRF token validation failed for /auth/signin` at each Organizr login, check the API key in the Tautulli homepage item. It must be the key from Tautulli's **Settings › Web Interface › API**.

## 📚 Komga

Komga knows its users by their e-mail address. Organizr asks Komga for a session with the user's e-mail address and the password of the login.

| Setting | What it does |
|---|---|
| **Minimum Authentication** (`ssoKomgaAuth`) | A level. Only users of that level, or with more access, get a Komga session |
| **Komga Master Password** (`komgaSSOMasterPassword`) | The password Organizr uses for a Plex login, which brings none. It goes with the e-mail address of the Plex account, which plex.tv vouches for, not with the address of the Organizr account, which the user can change (D-150) |
| **Komga Fallback Email**, **Komga Fallback Password** (`komgaFallbackUser`, `komgaFallbackPassword`) | The fallback account: an e-mail address and its password |

> [!WARNING]
> With **Komga Master Password** set, every Plex login gets a session of the Komga account with the e-mail address of the Plex account. Like the fallback user, give it as few rights as you can. A Plex account without an e-mail address gets no Komga session.

Komga reads the session from its cookie `KOMGA-SESSION`, so Organizr sets that cookie too, next to `komga_token`. You need no rule in the proxy that copies `komga_token` into the header `X-Auth-Token`; an old rule of that kind does no harm. PHP Organizr sets only `komga_token`, so there single sign-on to Komga works only with such a rule (D-235).

> [!NOTE]
> If you gave your Komga cookie another name with `server.servlet.session.cookie.name`, Komga doesn't find `KOMGA-SESSION`. Keep the rule in the proxy for that Komga.

A logout of Organizr also ends the session at Komga. It does so in the background, so a Komga that is slow or out of reach does not hold up the logout. PHP Organizr calls an address that current Komga versions no longer have, so there the session lives on (D-117).

## 🪼 Jellyfin

Jellyfin keeps its login in the browser's storage, not in a cookie. So Organizr does two things:

1. At a login with a password, it asks Jellyfin for a session with the user name and password. It hands the session to the browser as two cookies, as PHP Organizr does: `jellyfin_credentials` (the Jellyfin address, the user and the access token) and `user-<user>-<server>` (the user).
2. The Organizr page copies the two cookies into the browser's storage. Jellyfin reads them there and shows the user as logged in.

Browser storage belongs to one site. So step 2 only works when Jellyfin is a **path** of the Organizr site, for example `https://organizr.example.com/jellyfin`.

| Setting | What it does |
|---|---|
| **Jellyfin API URL** (`jellyfinURL`) | The address Organizr calls, for example `http://jellyfin:8096` |
| **Jellyfin SSO URL** (`jellyfinSSOURL`) | The address of Jellyfin in the browser, for example `https://organizr.example.com/jellyfin` |

In Jellyfin, enter the path as the **Base URL** in **Dashboard › Networking**. [A tab with a path](reverse-proxy.md#-a-tab-with-a-path) shows how to send a path to an application.

### 🏡 Jellyfin on a site of its own

When Jellyfin has its own site, for example `https://jellyfin.example.com`, the Organizr page can't write into its storage. A small script on the Jellyfin pages does the copy instead. With nginx, add this to the Jellyfin location:

```nginx
location / {
    proxy_pass http://jellyfin:8096;
    proxy_set_header Host $host;
    # The page must come uncompressed, so that nginx can add the script.
    proxy_set_header Accept-Encoding "";
    sub_filter '</head>' '<script>(function(){var c=document.cookie.split("; ");for(var i=0;i<c.length;i++){var at=c[i].indexOf("="),n=c[i].slice(0,at);if(n==="jellyfin_credentials"||n.indexOf("user-")===0){try{localStorage.setItem(n,decodeURIComponent(c[i].slice(at+1)));}catch(e){}}}})();</script></head>';
    sub_filter_once on;
}
```

The script contains no `$` on purpose: nginx reads `$` in `sub_filter` as the start of a variable. Set **Jellyfin SSO URL** to the address of that site. Organizr and Jellyfin must still share the domain.

### 💡 Good to know about Jellyfin

- A login through Plex or OpenID Connect brings no password, so it gets no Jellyfin session. The user logs in to Jellyfin as usual.
- A logout of Organizr drops the cookies, and the Organizr page removes the Jellyfin login from the browser's storage.
- With Jellyfin on its own site, the Organizr page can't reach that site's storage. After a logout of Organizr, Jellyfin stays logged in until the person logs out in Jellyfin. And while the cookies are there, the script copies the login back, even after a logout in Jellyfin.
- The Jellyfin access token is in a cookie that scripts on your domain's pages can read, as in PHP Organizr, and Jellyfin keeps it in the browser's storage itself.

## 🌾 Silo

[Silo](https://siloserver.org) isn't part of PHP Organizr (D-231 in [the deviations](deviations.md)). Like Jellyfin, Silo's web app keeps its login in the browser's storage, not in a cookie. At a login with a password, Organizr asks Silo for a session with the user name and password (`POST /api/v2/auth/login`, device **Organizr SSO**). Each browser is a device of its own at Silo, so in Silo's list of signed-in devices one browser can be signed out without the others. It hands Silo's **refresh token** to the browser in the cookie `silo_refresh_token`. A small script on Silo's pages copies it into Silo's storage, where Silo's web app starts from it.

| Setting | What it does |
|---|---|
| **Silo API URL** (`siloURL`) | The address Organizr calls, for example `http://silo:8090`. It's the same setting as for [the homepage](homepage.md#-silo) |
| **Enable** (`ssoSilo`) | Switches single sign-on to Silo on |

### 🏡 Silo needs a site of its own

Silo's web app works only at the root of a site, so it can't be a path of the Organizr site. Give it a site on the same domain, for example `https://silo.example.com` next to `https://organizr.example.com`, so it receives the cookie.

Silo's pages also allow only scripts from Silo's own site (its `Content-Security-Policy` is `script-src 'self'`), which protects Silo's e-book reader. So the copy script can't be written into the page. Your reverse proxy serves it as a small file of Silo's site, `/organizr-silo-sso.js`, and adds a tag that loads it. With nginx, in Silo's `server` block:

```nginx
# The copy script, as a file of Silo's site.
location = /organizr-silo-sso.js {
    default_type application/javascript;
    add_header Cache-Control "no-store";
    return 200 '(function(){var k="silo_refresh_token",f=false,c=document.cookie.split("; ");for(var i=0;i<c.length;i++){if(c[i].indexOf(k+"=")===0){f=true;try{var v=decodeURIComponent(c[i].slice(k.length+1));if(v&&!localStorage.getItem("refresh_token")){localStorage.setItem("refresh_token",v);}}catch(e){}}}if(!f){return;}var h=location.hostname.split(".");for(var j=0;j<h.length-1;j++){document.cookie=k+"=; Max-Age=0; path=/; domain=."+h.slice(j).join(".");}document.cookie=k+"=; Max-Age=0; path=/";})();';
}

location / {
    proxy_pass http://silo:8090;
    proxy_set_header Host $host;
    # The page must come uncompressed, so that nginx can add the tag.
    proxy_set_header Accept-Encoding "";
    sub_filter '</head>' '<script src="/organizr-silo-sso.js"></script></head>';
    sub_filter_once on;
}
```

The script contains no `$` on purpose: nginx reads `$` as the start of a variable. It runs before Silo's app starts, and:

1. copies the cookie into Silo's storage **only when Silo has no login yet**, so it never replaces a login that is in use;
2. deletes the cookie right away, also when it can't be read.

Copying only once matters for Silo. Silo still takes a refresh token that its app has used before, until the token expires or its session ends. A cookie that stays behind could log the browser in again later, after the person has logged out of another Silo login.

### 💡 Good to know about Silo

- **Pair it with the Silo login.** Each single sign-on spends one of the ten sign-in attempts that Silo allows a user name. With **Authentication Type** set to **Backend Only** and **Authentication Backend** set to **Silo** (see [Logging in with Silo](login-services.md#-silo)), Organizr has just checked the password with Silo, so single sign-on can't fail on a wrong password. With **Organizr DB + Backend**, a login that Silo refused can still pass with the Organizr password. Organizr remembers the refusal when the same user name and password pass its own login. Single sign-on uses the Organizr user name even when you log in with an e-mail address. A renewed password hash allows another attempt.
- Organizr tells Silo the address of the browser with each sign-in, for the limit that Silo has for each address. Silo must trust Organizr's address for that: see [Logging in with Silo](login-services.md#-silo).
- **A refused password isn't tried again.** When Silo refuses a user's password, Organizr skips Silo for that user until their Organizr password changes, the Silo address changes, the Silo backend accepts an Organizr login, or Organizr restarts. Only a real refusal counts; a Silo that's down or a proxy error doesn't stop later tries. So a user whose Silo password differs from their Organizr password doesn't get locked out of Silo by their Organizr logins.
- A login with a Plex token or through OpenID Connect brings no password, so it gets no Silo session. The user logs in to Silo as usual.
- Accounts that sign in to Silo only through OpenID Connect or LDAP have no Silo password, so they get no Silo session either.
- The cookie is set only for your domain as a whole (for example `.example.com`), not for Organizr's own host, so the script on Silo's site can delete it. Organizr at an address without such a domain, like an IP address, can't hand a login to Silo.
- The cookie lasts as long as the Organizr login, but at most 30 days, the time Silo keeps a refresh token by default. The script deletes it the first time the person opens Silo.
- **A logout of Organizr also ends the session at Silo**, when the [Silo homepage item](homepage.md#-silo) has an API key: Organizr asks Silo, with that administrator key, to end the session that the login opened, in the background as for Komga. Silo's app then finds its login ended and asks the person to sign in. Organizr remembers which session it was in a cookie of its own, `organizr_silo_session`, which no script reads and which works only together with the Organizr session of that login. Without an API key, the session stays until it expires or the person logs out in Silo; Organizr can't reach Silo's storage. The logout also drops the `silo_refresh_token` cookie if it's still there.
- Organizr always checks Silo's certificate for this request, because it carries a password. A Silo with a self-signed certificate works on the homepage, but its certificate must be trusted before single sign-on works.
- The refresh token is in a cookie that scripts on your domain's pages can read until Silo's page copies it, as with the Jellyfin and Plex cookies.
- Every site on your domain can also set a cookie of that name. A site you don't trust could plant the token of its own Silo account, and a person without a Silo login would then open Silo logged in to that account. Keep only sites you trust on the domain that Organizr and Silo share.
- Organizr hands on only the session of the Silo account with the user's own name. Silo also takes an e-mail address as a name, so an Organizr user named like the address of another Silo account gets no session.

## 🔧 Good to know

- **A slow app doesn't block the login.** Organizr waits for each application at most one minute, divided by the number of applications switched on.
- **Use full addresses** for the applications, such as `http://ombi:5000`. An address that is only a path, such as `/ombi`, works only when Organizr is reached at a host in **Allowed Hosts** (or `ORGANIZR_ALLOWED_HOSTS`); otherwise Organizr sends nothing to it, and the log asks for the full address (D-137, D-154). See [Configuration](configuration.md).
- **Cookies hidden from scripts stay hidden.** A cookie that the application marks `HttpOnly` gets `HttpOnly` also when Organizr is reached over plain HTTP. `Secure` is sent only over HTTPS (D-178).
- **Certificates:** Organizr checks the certificate of an application it reaches by a **name** over HTTPS. It does **not** check the certificate of an application it reaches by an **IP address** over HTTPS, because no authority signs certificates for addresses. Use names if the connection crosses a network you don't trust.
