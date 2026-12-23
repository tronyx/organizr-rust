// Which page the address names. The interface finds its pages by the part of the
// address after the `#`. A tab has the form of PHP Organizr, `#Plex-Server`, so links and
// bookmarks from there keep working. The pages of the interface itself start with `#/`.

import { keptSettings } from './keptSettings.svelte';
import type { MenuTab } from './types';
import { unsaved } from './unsaved.svelte';

/** The parts of the settings. */
export type SettingsSection =
  | 'general'
  | 'sign-in'
  | 'login-security'
  | 'appearance'
  | 'themes'
  | 'tabs'
  | 'tab-options'
  /** The editor of the bookmark plugin, while the plugin is on (issue #27). */
  | 'bookmarks'
  | 'categories'
  | 'groups'
  | 'users'
  | 'import'
  | 'login'
  | 'homepage'
  | 'homepage-order'
  | 'plugins'
  | 'plugins-inactive'
  | 'plugin-marketplace'
  | 'backups'
  | 'logs'
  | 'updates'
  | 'about'
  | 'donate'
  | 'images';

export type Route =
  | { page: 'home' }
  | { page: 'login' }
  | { page: 'register' }
  /** The page for a person who forgot the password. */
  | { page: 'recover' }
  /** The page of the own account. */
  | { page: 'account' }
  /** The speed test of the plugin. */
  | { page: 'speedTest' }
  /** The invites of the plugin, for the members who make them. */
  | { page: 'invites' }
  /** The chat of the plugin. */
  | { page: 'chat' }
  /** The page for a person with an invite code. */
  | { page: 'useInvite'; code: string }
  /** A bookmark of the bookmark plugin that opens inside Organizr, by its id (D-226). */
  | { page: 'bookmark'; id: number }
  | { page: 'settings'; section: SettingsSection }
  /** A tab, by its name as the address writes it. */
  | { page: 'tab'; name: string };

/** The part of an address after the `#` for each page of the interface itself. */
export const PAGES = {
  home: '#/',
  login: '#/login',
  register: '#/register',
  recover: '#/recover',
  account: '#/account',
  generalSettings: '#/settings/general',
  signInSettings: '#/settings/sign-in',
  loginSecuritySettings: '#/settings/login-security',
  appearanceSettings: '#/settings/appearance',
  themeSettings: '#/settings/themes',
  tabSettings: '#/settings/tabs',
  tabOptionsSettings: '#/settings/tabs/options',
  bookmarkSettings: '#/settings/bookmarks',
  categorySettings: '#/settings/categories',
  groupSettings: '#/settings/groups',
  userSettings: '#/settings/users',
  importUserSettings: '#/settings/import',
  loginSettings: '#/settings/login',
  homepageSettings: '#/settings/homepage',
  homepageOrderSettings: '#/settings/homepage/order',
  pluginSettings: '#/settings/plugins',
  inactivePluginSettings: '#/settings/plugins/inactive',
  pluginMarketplace: '#/settings/plugins/marketplace',
  backupSettings: '#/settings/backups',
  logSettings: '#/settings/logs',
  updateSettings: '#/settings/updates',
  aboutSettings: '#/settings/about',
  donateSettings: '#/settings/donate',
  imageSettings: '#/settings/images',
  speedTest: '#/speedtest',
  invites: '#/invites',
  chat: '#/chat',
  useInvite: '#/invite',
} as const;

/** Reads the part of an address from the `#` on. */
export function parseRoute(hash: string): Route {
  const fragment = hash.replace(/^#/, '');
  if (fragment === '' || fragment === '/') {
    return { page: 'home' };
  }
  if (!fragment.startsWith('/')) {
    let name = fragment;
    try {
      name = decodeURIComponent(fragment);
    } catch {
      // Not a valid encoding. The text is taken as it is.
    }
    return { page: 'tab', name };
  }
  const invite = /^\/invite(?:\/([A-Za-z0-9_-]*))?\/*$/.exec(fragment);
  if (invite) {
    return { page: 'useInvite', code: invite[1] ?? '' };
  }
  const bookmark = /^\/bookmark\/(\d{1,15})\/*$/.exec(fragment);
  if (bookmark) {
    return { page: 'bookmark', id: Number(bookmark[1]) };
  }
  switch (fragment.replace(/\/+$/, '')) {
    case '/login':
      return { page: 'login' };
    case '/register':
      return { page: 'register' };
    case '/recover':
      return { page: 'recover' };
    case '/account':
      return { page: 'account' };
    case '/speedtest':
      return { page: 'speedTest' };
    case '/invites':
      return { page: 'invites' };
    case '/chat':
      return { page: 'chat' };
    case '/settings':
    case '/settings/tabs':
      return { page: 'settings', section: 'tabs' };
    case '/settings/tabs/options':
      return { page: 'settings', section: 'tab-options' };
    case '/settings/bookmarks':
      return { page: 'settings', section: 'bookmarks' };
    case '/settings/general':
      return { page: 'settings', section: 'general' };
    case '/settings/sign-in':
      return { page: 'settings', section: 'sign-in' };
    case '/settings/login-security':
      return { page: 'settings', section: 'login-security' };
    case '/settings/appearance':
      return { page: 'settings', section: 'appearance' };
    // The settings page of the theme marketplace was removed (D-236).
    case '/settings/themes':
    case '/settings/themes/settings':
      return { page: 'settings', section: 'themes' };
    case '/settings/categories':
      return { page: 'settings', section: 'categories' };
    case '/settings/groups':
      return { page: 'settings', section: 'groups' };
    case '/settings/users':
      return { page: 'settings', section: 'users' };
    case '/settings/import':
      return { page: 'settings', section: 'import' };
    case '/settings/login':
    case '/settings/sso':
      return { page: 'settings', section: 'login' };
    case '/settings/updates':
      return { page: 'settings', section: 'updates' };
    case '/settings/about':
      return { page: 'settings', section: 'about' };
    case '/settings/donate':
      return { page: 'settings', section: 'donate' };
    case '/settings/images':
      return { page: 'settings', section: 'images' };
    case '/settings/homepage':
      return { page: 'settings', section: 'homepage' };
    case '/settings/homepage/order':
      return { page: 'settings', section: 'homepage-order' };
    case '/settings/plugins':
    case '/settings/mail':
      return { page: 'settings', section: 'plugins' };
    case '/settings/plugins/inactive':
      return { page: 'settings', section: 'plugins-inactive' };
    // The settings page of the plugin marketplace was removed (D-236); its old address
    // opens the marketplace.
    case '/settings/plugins/settings':
    case '/settings/plugins/marketplace':
      return { page: 'settings', section: 'plugin-marketplace' };
    case '/settings/backups':
      return { page: 'settings', section: 'backups' };
    case '/settings/logs':
      return { page: 'settings', section: 'logs' };
    default:
      return { page: 'home' };
  }
}

/** The name of a tab as an address writes it: a dash stands for each space. */
export function tabAddressName(name: string): string {
  return name.replaceAll(' ', '-');
}

/** The part of an address from the `#` on that opens a tab. */
export function tabHash(name: string): string {
  return `#${encodeURI(tabAddressName(name))}`;
}

/** The tab that the name in an address stands for. */
export function findTab<T extends Pick<MenuTab, 'name'>>(tabs: T[], name: string): T | undefined {
  const wanted = tabAddressName(name);
  return (
    tabs.find((tab) => tabAddressName(tab.name) === wanted) ??
    tabs.find((tab) => tabAddressName(tab.name).toLowerCase() === wanted.toLowerCase())
  );
}

/**
 * The page for the address that the browser opened. The e-mail of an invite leads to
 * the site with `?invite=` and the code, and that opens the page for an invite code.
 */
export function firstRoute(hash: string, search: string): Route {
  const code = /[?&]invite=([^&#]*)/.exec(search)?.[1];
  if (code !== undefined && hash.replace(/^#\/?/, '') === '') {
    return parseRoute(`#/invite/${code}`);
  }
  return parseRoute(hash);
}

class Router {
  route = $state<Route>(firstRoute(window.location.hash, window.location.search));
  /** The hash of the page that shows. */
  #hash = window.location.hash;

  constructor() {
    window.addEventListener('hashchange', () => {
      if (window.location.hash === this.#hash) {
        return;
      }
      const next = parseRoute(window.location.hash);
      if (!mayGo(next)) {
        // A form has unsaved changes: the address goes back, and the page stays.
        const { pathname, search } = window.location;
        history.replaceState(history.state, '', `${pathname}${search}${this.#hash}`);
        return;
      }
      this.#hash = window.location.hash;
      this.route = next;
    });
  }

  /**
   * Goes to a page: `hash` is the part of the address from the `#` on. A form with
   * unsaved changes holds the first try back.
   */
  go(hash: string): void {
    const next = parseRoute(hash);
    if (!mayGo(next)) {
      return;
    }
    window.location.hash = hash;
    this.#hash = window.location.hash;
    // The browser reports the change a moment later. The pages follow at once.
    this.route = next;
  }
}

/**
 * Whether the page `next` may open. A form with unsaved changes holds the first try back,
 * unless it stays loaded with the settings behind `next` (issue #49).
 */
function mayGo(next: Route): boolean {
  return unsaved.mayLeave(undefined, keptSettings.keptFor(next));
}

export const router = new Router();
