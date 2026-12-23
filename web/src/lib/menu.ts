// The menu of tabs and categories, and what the main area shows for an address.

import { safeAddress } from './addresses';
import { findTab, type Route, type SettingsSection } from './route.svelte';
import { firstSettingsSection } from './settingsMenu';
import type { MenuCategory, MenuTab, UnsortedPlace } from './types';

/** The number of the category whose tabs stand in the menu without a heading. */
export const UNSORTED = 0;

export interface MenuGroup {
  category: MenuCategory;
  tabs: MenuTab[];
}

export interface Menu {
  /** The tabs without a heading: those of the category "Unsorted". */
  unsorted: MenuTab[];
  /** Whether the tabs without a heading stand above the categories or below them. */
  unsortedPlace: UnsortedPlace;
  /** The categories that have a tab for this caller, in their order. */
  groups: MenuGroup[];
}

function byPlace<T extends { order: number; id: number }>(first: T, second: T): number {
  return first.order - second.order || first.id - second.id;
}

/**
 * Puts the tabs of a launch answer under their categories. `unsortedPlace` is the
 * `unsortedTabs` setting.
 */
export function buildMenu(
  tabs: MenuTab[],
  categories: MenuCategory[],
  unsortedPlace: UnsortedPlace,
): Menu {
  const sorted = [...tabs].sort(byPlace);
  const numbers = new Set(categories.map((category) => category.category_id));
  const groups = [...categories]
    .sort(byPlace)
    .filter((category) => category.category_id !== UNSORTED)
    .map((category) => ({
      category,
      tabs: sorted.filter((tab) => tab.category_id === category.category_id),
    }))
    .filter((group) => group.tabs.length > 0);
  // A tab whose category does not exist stands with the tabs without a heading.
  const unsorted = sorted.filter(
    (tab) =>
      tab.category_id === UNSORTED || tab.category_id === null || !numbers.has(tab.category_id),
  );
  return { unsorted, unsortedPlace, groups };
}

/** Whether a tab opens in a new browser window and not inside the interface. */
export function opensNewWindow(tab: MenuTab): boolean {
  return tab.type === 2;
}

/**
 * The tab that a "Tab Name" setting of a media server names: a tab of the menu with that
 * name, in any letter case, or with that id. Only a tab that opens in a frame counts,
 * since the address of the item opens inside it. PHP looks for the name only, and its
 * setting broke when its tabs moved to ids (PHP issue #1884), so both count here.
 */
export function framedTabNamed(tabs: MenuTab[], name: string): MenuTab | undefined {
  const wanted = name.trim();
  if (wanted === '') {
    return undefined;
  }
  const framed = tabs.filter((tab) => tab.type === 1 && !opensNewWindow(tab) && tabAddress(tab));
  const lower = wanted.toLowerCase().replaceAll('-', ' ');
  return (
    framed.find((tab) => tab.name.toLowerCase().replaceAll('-', ' ') === lower) ??
    (/^\d+$/.test(wanted) ? framed.find((tab) => tab.id === Number(wanted)) : undefined)
  );
}

/**
 * The address that a tab opens, in a frame or a new window. An address that runs a
 * script is no address.
 */
export function tabAddress(tab: MenuTab): string | undefined {
  return safeAddress(tab.access_url);
}

/**
 * The tab that the start shows: the default tab, or else the first tab of the menu that
 * opens inside the interface.
 */
export function startTab(tabs: MenuTab[]): MenuTab | undefined {
  const inside = tabs.filter((tab) => !opensNewWindow(tab));
  return inside.find((tab) => tab.default === 1) ?? [...inside].sort(byPlace)[0];
}

/** What the main area shows. */
export type Content =
  | { kind: 'login' }
  | { kind: 'register' }
  | { kind: 'recover' }
  | { kind: 'account' }
  | { kind: 'speedTest' }
  | { kind: 'invites' }
  | { kind: 'chat' }
  | { kind: 'useInvite'; code: string }
  | { kind: 'settings'; section: SettingsSection }
  /** The settings, for a caller who may not manage the install. */
  | { kind: 'notAllowed' }
  /** A tab that shows another application in a frame. */
  | { kind: 'frame'; tab: MenuTab }
  | { kind: 'homepage'; tab: MenuTab }
  /** The page of the bookmark plugin. */
  | { kind: 'bookmarks'; tab: MenuTab }
  /** A bookmark that opens inside Organizr, in a frame of the main area (D-226). */
  | { kind: 'bookmarkFrame'; id: number }
  | { kind: 'plexLibraries'; tab: MenuTab }
  /** A tab that opens in a new window. The main area offers the link again. */
  | { kind: 'newWindow'; tab: MenuTab }
  /** A tab that has no address to open. */
  | { kind: 'noAddress'; tab: MenuTab }
  /** The address names a tab that this caller does not have. */
  | { kind: 'unknownTab'; name: string }
  /** The caller sees no tab at all. */
  | { kind: 'noTabs' };

export interface Caller {
  loggedIn: boolean;
  /** Whether the caller may manage tabs and categories. */
  canManage: boolean;
  /** Whether the page to make an account is open; `hideRegistration` closes it (D-216). */
  canRegister?: boolean;
  /** Whether the page for a new password is open; `disableRecoverPass` closes it (D-216). */
  canRecover?: boolean;
  /** The group of the settings that the tab "Settings" opens first (D-241). */
  defaultSettingsTab?: unknown;
}

// The page of the settings that was open last, so the tab "Settings" opens there again
// after another tab, as PHP Organizr keeps its settings open (issue #49). Before that, the
// tab opens the group that "Default Settings Tab" names, as PHP does when its settings
// load (D-241); a reload of the page starts there again.
let lastSettingsSection: SettingsSection | null = null;

/**
 * Notes the page of the settings that is open, for the next visit by the tab "Settings".
 * `null` forgets it, so the tab opens the group of "Default Settings Tab" again.
 */
export function rememberSettingsSection(section: SettingsSection | null): void {
  lastSettingsSection = section;
}

function contentOfTab(tab: MenuTab, caller: Caller): Content {
  if (tab.type === 0) {
    // A page of Organizr itself. The address names the page.
    if (tab.url?.includes('page/settings')) {
      return caller.canManage
        ? {
            kind: 'settings',
            section: lastSettingsSection ?? firstSettingsSection(caller.defaultSettingsTab),
          }
        : { kind: 'notAllowed' };
    }
    if (tab.url?.includes('plugins/bookmark/page')) {
      return { kind: 'bookmarks', tab };
    }
    if (tab.url?.includes('plugins/plexlibraries/page')) {
      return { kind: 'plexLibraries', tab };
    }
    return { kind: 'homepage', tab };
  }
  if (!tabAddress(tab)) {
    return { kind: 'noAddress', tab };
  }
  return opensNewWindow(tab) ? { kind: 'newWindow', tab } : { kind: 'frame', tab };
}

/** Works out what the main area shows for an address. */
export function contentFor(route: Route, tabs: MenuTab[], caller: Caller): Content {
  switch (route.page) {
    case 'login':
      return caller.loggedIn ? contentFor({ page: 'home' }, tabs, caller) : { kind: 'login' };
    case 'register':
      if (caller.loggedIn) {
        return contentFor({ page: 'home' }, tabs, caller);
      }
      return caller.canRegister === false ? { kind: 'login' } : { kind: 'register' };
    case 'recover':
      if (caller.loggedIn) {
        return contentFor({ page: 'home' }, tabs, caller);
      }
      return caller.canRecover === false ? { kind: 'login' } : { kind: 'recover' };
    case 'account':
      return caller.loggedIn ? { kind: 'account' } : { kind: 'login' };
    case 'speedTest':
      // The server decides who may run the test, and says so on the page.
      return { kind: 'speedTest' };
    case 'invites':
      return caller.loggedIn ? { kind: 'invites' } : { kind: 'login' };
    case 'chat':
      // A guest never chats; the server decides about the level.
      return caller.loggedIn ? { kind: 'chat' } : { kind: 'login' };
    case 'useInvite':
      // A code is for everybody: the person who uses it has no account yet.
      return { kind: 'useInvite', code: route.code };
    case 'bookmark':
      // The server decides who sees the bookmark, as for the page of the bookmarks.
      return { kind: 'bookmarkFrame', id: route.id };
    case 'settings':
      if (caller.canManage) {
        return { kind: 'settings', section: route.section };
      }
      return caller.loggedIn ? { kind: 'notAllowed' } : { kind: 'login' };
    case 'tab': {
      const tab = findTab(tabs, route.name);
      if (tab) {
        return contentOfTab(tab, caller);
      }
      // The tab may be one that the caller sees after a login.
      return caller.loggedIn ? { kind: 'unknownTab', name: route.name } : { kind: 'login' };
    }
    case 'home': {
      const tab = startTab(tabs);
      if (tab) {
        return contentOfTab(tab, caller);
      }
      return caller.loggedIn ? { kind: 'noTabs' } : { kind: 'login' };
    }
  }
}

/** The tab that the main area shows, for the mark in the menu. */
export function shownTab(content: Content, route: Route, tabs: MenuTab[]): MenuTab | undefined {
  if ('tab' in content) {
    return content.tab;
  }
  // The tab "Settings" has no content of its own: it leads to the settings.
  if (content.kind === 'settings' || content.kind === 'notAllowed') {
    return route.page === 'tab' ? findTab(tabs, route.name) : undefined;
  }
  return undefined;
}
