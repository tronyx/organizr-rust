// `window.activeInfo`: the copy of the launch data that PHP Organizr keeps for scripts,
// for custom JavaScript and for the browser console (issue #11, D-219). It has the fields
// of PHP, but no token and no value of a cookie: PHP put the session token and the
// cookies of single sign-on there, where every script of the page could read them. The
// copy is frozen, and a new load of the launch data replaces it.

import type { Launch } from './types';

/** What the page tells of the browser, as PHP read it with the library bowser. */
export interface BrowserFacts {
  browserName: string;
  browserVersion: string;
  osName: string;
  osVersion: string;
  mobile: boolean;
  tablet: boolean;
}

const BROWSERS: [string, RegExp][] = [
  ['Microsoft Edge', /Edg(?:e|A|iOS)?\/([\d.]+)/],
  ['Opera', /(?:OPR|Opera)\/([\d.]+)/],
  ['Samsung Internet for Android', /SamsungBrowser\/([\d.]+)/],
  ['Firefox', /(?:Firefox|FxiOS)\/([\d.]+)/],
  ['Chrome', /(?:Chrome|CriOS)\/([\d.]+)/],
  ['Safari', /Version\/([\d.]+).*Safari/],
];

const SYSTEMS: [string, RegExp][] = [
  ['Windows', /Windows NT ([\d.]+)/],
  ['iOS', /(?:iPhone|iPad|iPod).*? OS ([\d_]+)/],
  ['Android', /Android ([\d.]+)/],
  ['macOS', /Mac OS X ([\d_.]+)/],
  ['Chrome OS', /CrOS \S+ ([\d.]+)/],
  ['Linux', /Linux()/],
];

function first(list: [string, RegExp][], agent: string): [string, string] {
  for (const [name, pattern] of list) {
    const found = pattern.exec(agent);
    if (found) {
      return [name, (found[1] ?? '').replaceAll('_', '.')];
    }
  }
  return ['', ''];
}

/** The browser and system of a user agent text. */
export function browserFacts(agent: string): BrowserFacts {
  const [browserName, browserVersion] = first(BROWSERS, agent);
  const [osName, osVersion] = first(SYSTEMS, agent);
  const tablet = /iPad|Tablet/.test(agent) || (/Android/.test(agent) && !/Mobile/.test(agent));
  const mobile = !tablet && /Mobi|iPhone|iPod/.test(agent);
  return { browserName, browserVersion, osName, osVersion, mobile, tablet };
}

function deepFreeze<T>(value: T): T {
  if (value && typeof value === 'object' && !Object.isFrozen(value)) {
    Object.freeze(value);
    for (const inner of Object.values(value)) {
      deepFreeze(inner);
    }
  }
  return value;
}

/** The user of the launch data, without a token, as is every session of its list. */
function userWithoutTokens(user: Launch['user']): unknown {
  if (!user) {
    return user;
  }
  const copy: Record<string, unknown> = { ...user, token: null };
  const sessions = (user as unknown as { tokenList?: unknown }).tokenList;
  if (Array.isArray(sessions)) {
    copy.tokenList = sessions.map((session: unknown) =>
      session && typeof session === 'object' ? { ...session, token: null } : session,
    );
  }
  return copy;
}

/** For each cookie of single sign-on: whether this browser has it, never its value. */
function cookiesPresent(sso: unknown): Record<string, boolean> {
  const present: Record<string, boolean> = {};
  if (sso && typeof sso === 'object') {
    for (const [name, value] of Object.entries(sso)) {
      present[name] = value !== null && value !== undefined && value !== false && value !== '';
    }
  }
  return present;
}

/** The frozen `activeInfo` of a launch answer. */
export function buildActiveInfo(
  launch: Launch,
  agent: string = navigator.userAgent,
  language: string = navigator.language,
): Readonly<Record<string, unknown>> {
  const more = launch as unknown as Record<string, unknown>;
  const status = launch.status as unknown as Record<string, unknown>;
  const info = {
    tabs: structuredClone(launch.tabs),
    categories: structuredClone(launch.categories),
    timezone: Intl.DateTimeFormat().resolvedOptions().timeZone,
    offest: new Date().getTimezoneOffset(),
    language,
    ...browserFacts(agent),
    serverOS: status.os ?? null,
    phpVersion: status.php ?? null,
    token: null,
    user: structuredClone(userWithoutTokens(launch.user)),
    plugins: structuredClone(launch.plugins),
    branch: more.branch ?? null,
    sso: cookiesPresent(more.sso),
    settings: structuredClone(launch.settings),
    appearance: structuredClone(launch.appearance),
    theme: launch.theme ?? null,
    style: more.style ?? null,
    version: launch.version,
  };
  return deepFreeze(info);
}

/**
 * Sets `window.activeInfo` from a launch answer, and adds the empty element
 * `#activeInfo` that PHP adds when the page is ready, so a script can wait for it.
 */
export function publishActiveInfo(launch: Launch): void {
  Object.defineProperty(window, 'activeInfo', {
    value: buildActiveInfo(launch),
    configurable: true,
    enumerable: true,
    writable: false,
  });
  if (!document.getElementById('activeInfo')) {
    const marker = document.createElement('div');
    marker.id = 'activeInfo';
    marker.hidden = true;
    document.body.append(marker);
  }
}
