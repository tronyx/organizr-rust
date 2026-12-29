# 🗝️ Logging in with LDAP, FTP, Emby, Jellyfin or Silo

[← All documentation](README.md)

Let people log in to Organizr with the name and password they already have on another server of yours: an LDAP directory (Active Directory, OpenLDAP, FreeIPA), an FTP server, an Emby server, Emby Connect, a Jellyfin server, or a Silo server. For Plex, see [Logging in with a Plex account](plex-login.md).

## 🚀 Set it up

> [!WARNING]
> **Don't pick "Backend Only" until an account of the service can log in as an Admin.** With **Backend Only**, Organizr checks none of the passwords it stores. If the service is down, nobody can log in, not even the Admin from the set-up wizard. **Organizr DB + Backend** keeps the Admin's own password working.

1. Log in as an Admin.
2. Open **Settings › System Settings › Sign-in**. The section **Sign-in method** opens.
3. Set **Authentication Type**:

   | Choice | Which passwords work |
   |---|---|
   | **Organizr DB** | Only the passwords that Organizr stores. The settings of the services stay hidden |
   | **Organizr DB + Backend** | The service first. When the service says no, or can't be reached, the password that Organizr stores. **Recommended** |
   | **Backend Only** | Only the service. See the warning above |

4. Set **Authentication Backend** to your service. Its settings appear below.
5. Fill in the settings of the service (see [LDAP](#-ldap), [FTP](#-ftp), [Emby and Jellyfin](#-emby-and-jellyfin) or [Silo](#-silo)), and select **Save**.
6. For LDAP, use the two test buttons to check it (see [The two tests](#-the-two-tests)).
7. Log out, and log in with an account of the service.

| **Authentication Backend** | `authBackend` | Who checks the password |
|---|---|---|
| Ldap | `ldap` | Your LDAP server, by a bind with the user's name |
| Ftp | `ftp` | Your FTP server, by a login |
| Emby Local | `emby_local` | Your Emby server, by a login |
| Jellyfin | `jellyfin` | Your Jellyfin server, by a login |
| Silo | `silo` | Your Silo server, by a login (not in PHP Organizr) |
| Emby Connect | `emby_connect` | Emby Connect (`connect.emby.media`), for an account that is linked to a user of your Emby server |
| Emby All | `emby_all` | Your Emby server first, then Emby Connect when the server says no |

## 👤 Who gets which account

When the service says yes, Organizr picks the Organizr account like this:

1. **The name.** For every service except the three Emby ones, the name is first changed to lower case, as in PHP Organizr.
2. **Find the account.** Organizr looks for an account with that user name, or that e-mail address, in any letter case.
3. **Or make one.** If there isn't one, Organizr makes an account in the group for new users:
   - The name is what the person typed. For Emby Connect, it's the name of the Emby Connect account.
   - The e-mail address is the `mail` of the LDAP entry, the address of the Emby Connect account, or the address of the Silo account. Other services get a stand-in address, as in PHP Organizr.
4. **The password.** The password of the login becomes the password of the Organizr account, after the second factor of the account passed, and a new one ends the account's other sessions (D-146, D-198). So the person can still log in when the service is down, if **Authentication Type** allows Organizr passwords.
5. **The second factor.** An account with a [second factor](second-factor.md) asks for its code, as in every login.

> [!IMPORTANT]
> **Admin and Co-Admin accounts are protected differently per service.**
> - **Emby Connect never opens an Admin or Co-Admin account.** Anyone can create an Emby Connect account with any free name, so such a login fails.
> - **LDAP, FTP and your own Emby or Jellyfin server can open any account, the Admin's too**, when the name or e-mail address matches. You run those servers, so you decide who has which name there. Make sure nobody on the service can have the name or e-mail address of your Organizr Admin, or give the Admin a name the service doesn't have.
> - **Silo opens an Admin or Co-Admin account only for a Silo administrator.** See [Silo](#-silo).
> - **No service ever replaces the password of an Admin or Co-Admin account.** It stays the one set in Organizr.
> - **Only an Admin changes the sign-in settings.** A Co-Admin sees them but can't change them, so a Co-Admin can't point the login at a server of their own. While a login uses your Emby or Jellyfin server, only an Admin can change **Emby URL** or **Jellyfin URL** either (D-132).

After someone changes their password on the service, **the old one keeps working in Organizr** (with **Organizr DB + Backend**) until they log in once with the new one.

**The page Account** (**User Information**) follows **Authentication Type** for people who aren't Admins or Co-Admins (D-213):

- With **Backend Only**, it shows no password fields, and says "You log in with your LDAP password. Change it there." (or FTP, Plex, Emby, Jellyfin, Silo). A password set in Organizr would do nothing.
- With **Organizr DB + Backend**, the fields stay, and a note says that a login through the service replaces the password set here.

### 🧱 Failed logins

- A login that the service refuses counts as a failed login. After **Max Login Attempts** (**Settings › System Settings › Login & Security**, section **Lockout and sessions**), the client address and the name are locked out for a while, whatever the service says.
- Names that differ only by spaces, letter case or wide letters count as one name, since a service may take `robin `, `ro bin` and `robin` for the same person (D-199).
- A name with an invisible character, such as a soft hyphen or a zero-width space, is refused without asking the service, and counts as a failed login (D-199).
- A login with an empty password is refused without asking the LDAP or FTP server. Many servers treat an empty password as an anonymous login.
- Organizr checks only a few passwords at once (as many as the server has processors, from 2 to 16). A login that waits more than 10 seconds for its turn gets `503 "The server is busy, try again"`, so a flood of logins can't use up the server's memory (D-140).

> [!NOTE]
> PHP Organizr had an **Auth proxy** section that logged people in from a header of a proxy. This version doesn't do that, so the section isn't shown. To put a login in front of your apps, use [Forward auth](forward-auth.md); to log in through Authentik and similar, use [OpenID Connect](openid-connect.md).

## 📇 LDAP

| Setting | Key | Example |
|---|---|---|
| **Host Address** | `authBackendHost` | `ldap://ldap.example.com:389` |
| **Host Base DN** | `authBaseDN` | `dc=example,dc=com` |
| **Account Prefix** | `authBackendHostPrefix` | `uid=` for OpenLDAP, `EXAMPLE\` for Active Directory |
| **Account Suffix** | `authBackendHostSuffix` | `,ou=people,dc=example,dc=com` for OpenLDAP, `@example.com` for Active Directory |
| **Bind Username** | `ldapBindUsername` | `cn=organizr,dc=example,dc=com` |
| **Bind Password** | `ldapBindPassword` | Stored encrypted, like every secret |
| **LDAP Backend Type** | `ldapType` | `1` Active Directory, `2` OpenLDAP, `3` Free IPA |
| **Enable LDAP SSL** | `ldapSSL` | On for `ldaps` |
| **Enable LDAP TLS** | `ldapTLS` | On for StartTLS |

**Several servers.** **Host Address** can name more than one server, with commas between them. Organizr tries them in order and uses the first one that answers. Every server is asked on the port of the first address.

**The port.** Without a port, it's 389 for `ldap://` (and for an address without a scheme), and 636 for any other scheme.

**TLS.** Whether TLS is used depends on the switches, not the scheme, as in PHP Organizr. With TLS, Organizr checks the server certificate against the certificate authorities of the system. A server with a certificate from your own authority needs that authority installed in the system that runs Organizr (the container). PHP Organizr accepts any certificate.

> [!CAUTION]
> With both TLS switches off, the password of every login travels over the network in plain text. Use **Enable LDAP SSL** or **Enable LDAP TLS** unless Organizr and the LDAP server share a network that nobody else uses.

**LDAP Backend Type** decides how Organizr finds the e-mail address of an account whose sign-in name isn't a full DN (see step 3 below). The logins themselves are the same for all three types.

### 🔍 What a login does

Each step has 5 seconds:

1. Organizr binds with **Bind Username** and **Bind Password**. Without a bind user name, it binds anonymously.
2. Organizr binds with prefix + user name + suffix, and the password of the login. If this bind works, the password is right.
3. Organizr binds with the bind account again, and reads the `mail` of the entry:
   - When prefix + user name + suffix is a full DN, such as `uid=robin,ou=people,dc=example,dc=com`, it reads that entry.
   - Otherwise, it searches under **Base DN** for the entry of the user, by the attribute of **LDAP Backend Type**. For Active Directory, that's `userPrincipalName` when the name has an `@` (`robin@example.com`), and otherwise `sAMAccountName` with the typed user name (for `EXAMPLE\robin`, `robin`). For OpenLDAP and Free IPA, it's `uid` with the typed user name.
   - If no entry, or more than one, is found, or the entry has no `mail`, the new account gets no address from LDAP.

A user name that contains a character with a special meaning in an LDAP name or filter is refused: `, + " \ < > ; = * ( )`, a control character, a space at the start or end, or `#` at the start. So a user name can't change which entry Organizr asks for.

### 🧪 The two tests

**Save the settings first:** both tests use the stored settings. Only an Admin or a Co-Admin can run them.

| Button | Route | Body | Answer |
|---|---|---|---|
| **Test Connection** | `POST /test/ldap` | None | `200 "LDAP connection successful"`, `409` with the error of the LDAP server, or `422 "authBaseDN and/or BackendHost not supplied"` |
| **Test Login** | `POST /test/ldap/login` | `{"username": "robin", "password": "..."}` | `200 "LDAP connection successful"`, `401 "Username/Password Failed to authenticate"`, `422 "Username and/or Password not supplied"`, or `500` with the error of the LDAP server |

**Test Login** does steps 1 and 2 of a login. The user name and password you type for the test aren't stored.

## 📂 FTP

| Setting | Key | Example |
|---|---|---|
| **Host Address** | `authBackendHost` | `ftps://ftp.example.com:21` |

- The address names one server. Without a port, the port is 21.
- Without a scheme, Organizr uses FTPS (`AUTH TLS` before the login), as PHP Organizr does when PHP has TLS. Any scheme other than `ftp` or `ftps` refuses every login.
- Organizr sends `USER` and `PASS`, and `QUIT` at the end. The password is right when the server answers `230`. The whole login has 20 seconds.
- With FTPS, the server certificate is checked, as for LDAP. A server with a self-signed certificate needs a certificate that the system trusts, or the plain `ftp://` address, which sends the password without encryption.

> [!WARNING]
> Many FTP servers let anybody in as `anonymous` or `ftp`, with any password. Organizr refuses those two names (in any letter case) before it asks the server, as if the password were wrong. Still, use a server whose accounts belong to the people who log in to Organizr.

## 📺 Emby and Jellyfin

| Setting | Key |
|---|---|
| **Emby URL** | `embyURL` |
| **Emby Token** | `embyToken` |
| **Jellyfin URL** | `jellyfinURL` |
| **Jellyfin Token** | `jellyfinToken` |

These are the same settings as for [the homepage](homepage.md). Use the local address and port of the server.

- **Emby Local** and **Jellyfin**: Organizr logs the person in at your server with `POST /Users/AuthenticateByName`, and logs that session out again right away. The login counts when the server opens a session for a user who has a password, and the logout works. A user without a password on the server can't log in to Organizr.
- **Emby Connect**: Organizr logs the person in at `connect.emby.media`, with the name or e-mail address of the Emby Connect account. Then it reads the users of your Emby server with the Emby API key (in the header `X-Emby-Token`), and looks for a user linked to that Emby Connect account. PHP Organizr notes that Emby turned this API off; if so, this way fails, and **Emby All** works like **Emby Local** alone.

## 🌾 Silo

[Silo](https://siloserver.org) isn't part of PHP Organizr (D-230 in [the deviations](deviations.md)).

| Setting | Key |
|---|---|
| **Silo URL** | `siloURL` |

It's the same address as for [the homepage](homepage.md#-silo). Use the local address and port of the server. The login needs no API key.

- Organizr logs the person in at Silo with `POST /api/v2/auth/login` (device **Organizr Auth**), and logs that session out again right away with `POST /api/v2/auth/logout`. The login counts only when the log-out succeeds. If Silo refuses the log-out, the login fails, and that Silo session may stay open until it expires.
- A new Organizr account of a Silo administrator gets the e-mail address of the Silo account. Silo doesn't check the address of an account that signed up, so other accounts get a stand-in address: a login by e-mail address, such as Plex's, can't land in an account by an address that someone else chose. An account that Silo created through a sign-in provider has a made-up address in Silo, so it gets a stand-in address too.
- A wrong password, a Silo that's busy and a Silo that can't be reached all count as a refusal.
- **Log in with the Silo user name, not the e-mail address.** Silo takes either, but Organizr finds the account by the name you type, and an address could belong to another Organizr account. A Silo user name that is an e-mail address doesn't log in to an Organizr account that has it as its address but another name.
- **Only a Silo administrator can log in to an Organizr Admin or Co-Admin account.** Silo can let anyone sign up with any free name (Silo's public signup, the setting `signup.enabled`, which is off by default), so an ordinary Silo account with the same name as your Admin could otherwise take it over. Ordinary Silo accounts still log in to ordinary Organizr accounts with the same name, so keep public signup off in Silo, or make sure every Organizr user name is taken in Silo by the same person.
- A temporary password that Silo makes the person change first doesn't log in. They change it in Silo, then log in with the new one.
- Each login spends one of the ten sign-in attempts that Silo allows a user name, as a login in Silo itself would.
- Silo also limits the sign-ins of each address: 20 a minute and 10 at once, unless you changed it. With [single sign-on to Silo](single-sign-on.md#-silo) on too, a login takes two of them. Organizr tells Silo the address of the browser (`X-Forwarded-For`), so your users don't share that limit. All logins through Organizr together still share one that is ten times as large.
- **Silo must trust Organizr's address for that.** By default it trusts the private IPv4 networks and its own machine. If Organizr reaches Silo from any other address, such as a public one or a Tailscale one, add it in Silo to `clientip.trusted_proxies`, with a mask, such as `203.0.113.7/32`. Otherwise your users share the limit, and Silo no longer lets a person in from a known address while someone else keeps their name locked with wrong passwords.
- Behind a reverse proxy, Organizr itself must know the address of the browser: see `ORGANIZR_TRUSTED_PROXIES` in [Configuration](configuration.md). When it doesn't, or when the browser runs on the same machine, Organizr names no address and Silo counts the login for Organizr's own.
- An account that signs in to Silo only through OpenID Connect or LDAP has no Silo password, so it can't log in to Organizr this way.
- Organizr always checks Silo's certificate here, because the request carries a password. A Silo with a self-signed certificate works on the homepage, but its certificate must be trusted by the system for the login.
- With [single sign-on to Silo](single-sign-on.md#-silo) on, the same login also opens a Silo session for the browser.

## 📜 Logs

The log says why a service refused a login or couldn't be reached. It never holds a password, the bind password, an API key, or an address that contains a key. The FTP library writes each command, the password included, into its `TRACE` lines; those lines never reach the output, whatever `ORGANIZR_LOG` says.
