// The Debug Area of the user menu (issue #12, D-220): what the page knows about the
// install, the request, the account and single sign-on, from the launch data. PHP's
// Debug Area also had a box that ran any JavaScript that was typed in; that one is left
// out, as the policy of the page runs no such code. Nothing here is a secret: the launch
// data says for each token and cookie only whether it is there.

import type { Launch } from './types';

export type DebugValue = string | number | boolean | null;

export interface DebugSection {
  title: string;
  rows: [string, DebugValue][];
}

type Loose = Record<string, unknown>;

function object(value: unknown): Loose {
  return value && typeof value === 'object' ? (value as Loose) : {};
}

/** A value as a row shows it: a set address is "set", never the address itself. */
function plain(value: unknown): DebugValue {
  if (value === undefined || value === null || value === '') {
    return null;
  }
  if (typeof value === 'string' || typeof value === 'number' || typeof value === 'boolean') {
    return value;
  }
  return JSON.stringify(value);
}

/** Whether a setting has a value: an address of a service may hold a password. */
function isSet(value: unknown): boolean {
  return value !== undefined && value !== null && value !== false && value !== '';
}

/** The services of single sign-on, as `settings.sso` names them, with their labels. */
const SERVICES: [string, string][] = [
  ['plex', 'Plex'],
  ['tautulli', 'Tautulli'],
  ['seerr', 'Seerr'],
  ['petio', 'Petio'],
  ['ombi', 'Ombi'],
  ['jellyfin', 'Jellyfin'],
  ['komga', 'Komga'],
  ['silo', 'Silo'],
];

/** What the Debug Area says about the cookie of a service of single sign-on. */
function cookieValue(key: string, label: string, cookie: unknown): DebugValue {
  if (cookie === null) {
    return `Not visible here: ${label} is under a path`;
  }
  if (key === 'silo' && cookie !== true) {
    // The script on Silo's site deletes the cookie once it copied it (D-231).
    return 'No (normal after a visit to Silo, which takes it)';
  }
  return cookie === true;
}

function singleSignOn(sso: Loose): DebugSection[] {
  return SERVICES.map(([key, label]) => {
    const service = object(sso[key]);
    const rows: [string, DebugValue][] = [['Enabled', service.enabled === true]];
    if ('cookie' in service) {
      // `null`: the cookie is for the path of Tautulli, which the browser never sends to
      // Organizr, so the server cannot tell (D-222).
      rows.push(['Cookie in this browser', cookieValue(key, label, service.cookie)]);
    }
    if ('url' in service) {
      rows.push(['Address set', isSet(service.url)]);
    }
    if ('ssoUrl' in service) {
      rows.push(['Address for single sign-on set', isSet(service.ssoUrl)]);
    }
    if ('api' in service) {
      rows.push(['API token set', service.api === true]);
    }
    if (key === 'plex') {
      rows.push(
        ['Machine ID set', service.machineID === true],
        ['Token set', service.token === true],
        ['Admin set', service.plexAdmin !== false && isSet(service.plexAdmin)],
        ['Strict friends', service.strict === true],
        ['Login with Plex', service.oAuthEnabled === true],
        ['Plex is the login back end', service.backend === true],
      );
    }
    return { title: `Single sign-on: ${label}`, rows };
  });
}

/** The sections of the Debug Area. `secure` says whether the page is on HTTPS. */
export function debugSections(launch: Launch, secure: boolean): DebugSection[] {
  const more = launch as unknown as Loose;
  const settings = object(launch.settings);
  const misc = object(settings.misc);
  const request = object(settings.user);
  const status = object(launch.status);
  const user = object(launch.user);
  const sessions = Array.isArray(user.tokenList) ? user.tokenList.length : null;
  const expires = object(user.tokenExpire).date;
  return [
    {
      title: 'Organizr',
      rows: [
        ['Version', plain(launch.version)],
        ['Branch', plain(more.branch)],
        ['Server OS', plain(status.os)],
        ['Theme', plain(launch.theme)],
        ['Layout', plain(launch.look?.layout)],
        ['Auth Type', plain(misc.authType)],
        ['Auth Backend', plain(misc.authBackend)],
        ['Auth Debug', misc.authDebug === true],
        ['Installed Plugins', isSet(misc.installedPlugins) ? plain(misc.installedPlugins) : null],
        ['Installed Themes', isSet(misc.installedThemes) ? plain(misc.installedThemes) : null],
      ],
    },
    {
      title: 'Your request',
      rows: [
        ['Address as the server sees it', plain(request.ip)],
        ['Local', request.local === true],
        ['Login bypassed for local addresses', request.bypass === true],
        ['Logged in with Plex (oAuth)', request.oAuthLogin === true],
        ['Page on HTTPS', secure],
        ['Agent', plain(request.agent)],
      ],
    },
    {
      title: 'Your account',
      rows: [
        ['User name', plain(user.username)],
        ['Group', isSet(user.group) ? `${String(user.group)} (${String(user.groupID)})` : null],
        ['Login service', plain(user.authService)],
        ['Session ends', plain(expires)],
        ['Sessions', sessions],
        ['Locked', user.locked === 1 || user.locked === true],
      ],
    },
    ...singleSignOn(object(settings.sso)),
  ];
}

/** A value as text, for the page and the copy. */
export function debugText(value: DebugValue): string {
  if (value === null) {
    return '—';
  }
  if (typeof value === 'boolean') {
    return value ? 'Yes' : 'No';
  }
  return String(value);
}

/** The whole Debug Area as plain text, for a support request. */
export function debugReport(sections: DebugSection[]): string {
  return sections
    .map(
      (section) =>
        `${section.title}\n${section.rows
          .map(([label, value]) => `  ${label}: ${debugText(value)}`)
          .join('\n')}`,
    )
    .join('\n\n');
}
