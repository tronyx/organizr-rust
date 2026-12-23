import { describe, expect, it } from 'vitest';

import { keptSettings } from './keptSettings.svelte';
import { findTab, PAGES, parseRoute, router, tabHash } from './route.svelte';
import { unsaved } from './unsaved.svelte';

describe('parseRoute', () => {
  it('takes an address without a page for the start', () => {
    for (const hash of ['', '#', '#/']) {
      expect(parseRoute(hash)).toEqual({ page: 'home' });
    }
  });

  it('knows the pages of the interface itself', () => {
    expect(parseRoute(PAGES.login)).toEqual({ page: 'login' });
    expect(parseRoute('#/login/')).toEqual({ page: 'login' });
    expect(parseRoute(PAGES.register)).toEqual({ page: 'register' });
    expect(parseRoute(PAGES.tabSettings)).toEqual({ page: 'settings', section: 'tabs' });
    expect(parseRoute('#/settings')).toEqual({ page: 'settings', section: 'tabs' });
    expect(parseRoute(PAGES.categorySettings)).toEqual({
      page: 'settings',
      section: 'categories',
    });
    expect(parseRoute(PAGES.groupSettings)).toEqual({ page: 'settings', section: 'groups' });
    expect(parseRoute(PAGES.userSettings)).toEqual({ page: 'settings', section: 'users' });
    expect(parseRoute(PAGES.generalSettings)).toEqual({ page: 'settings', section: 'general' });
    expect(parseRoute('#/settings/mail')).toEqual({ page: 'settings', section: 'plugins' });
    // The settings pages of the two marketplaces were removed (D-236).
    expect(parseRoute('#/settings/plugins/settings')).toEqual({
      page: 'settings',
      section: 'plugin-marketplace',
    });
    expect(parseRoute('#/settings/themes/settings')).toEqual({
      page: 'settings',
      section: 'themes',
    });
    expect(parseRoute(PAGES.loginSettings)).toEqual({ page: 'settings', section: 'login' });
    expect(parseRoute(PAGES.signInSettings)).toEqual({ page: 'settings', section: 'sign-in' });
    expect(parseRoute(PAGES.loginSecuritySettings)).toEqual({
      page: 'settings',
      section: 'login-security',
    });
    expect(parseRoute(PAGES.tabOptionsSettings)).toEqual({
      page: 'settings',
      section: 'tab-options',
    });
    expect(PAGES.tabOptionsSettings).toBe('#/settings/tabs/options');
    expect(parseRoute(PAGES.bookmarkSettings)).toEqual({ page: 'settings', section: 'bookmarks' });
    expect(parseRoute(PAGES.recover)).toEqual({ page: 'recover' });
    expect(parseRoute(PAGES.account)).toEqual({ page: 'account' });
  });

  it('knows the page of a bookmark that opens inside Organizr, by its id (D-226)', () => {
    expect(parseRoute('#/bookmark/12')).toEqual({ page: 'bookmark', id: 12 });
    expect(parseRoute('#/bookmark/12/')).toEqual({ page: 'bookmark', id: 12 });
    expect(parseRoute('#/bookmark/')).toEqual({ page: 'home' });
    expect(parseRoute('#/bookmark/https://example.com')).toEqual({ page: 'home' });
  });

  it('takes a page that it does not know for the start', () => {
    expect(parseRoute('#/nothing/here')).toEqual({ page: 'home' });
  });

  it('takes every other text for the name of a tab, as PHP Organizr writes it', () => {
    expect(parseRoute('#Plex')).toEqual({ page: 'tab', name: 'Plex' });
    expect(parseRoute('#Plex-Server')).toEqual({ page: 'tab', name: 'Plex-Server' });
    expect(parseRoute('#Caf%C3%A9')).toEqual({ page: 'tab', name: 'Café' });
    // Text that is not a valid encoding is taken as it is.
    expect(parseRoute('#100%')).toEqual({ page: 'tab', name: '100%' });
  });
});

describe('tabHash', () => {
  it('writes a dash for each space, and encodes the rest', () => {
    expect(tabHash('Plex')).toBe('#Plex');
    expect(tabHash('Plex Media Server')).toBe('#Plex-Media-Server');
    expect(tabHash('Café')).toBe('#Caf%C3%A9');
  });

  it('gives an address that leads back to the tab', () => {
    const tabs = [{ name: 'Plex Media Server' }, { name: 'Café' }, { name: 'Sonarr' }];
    for (const tab of tabs) {
      const route = parseRoute(tabHash(tab.name));

      expect(route.page === 'tab' ? findTab(tabs, route.name) : undefined).toBe(tab);
    }
  });
});

describe('findTab', () => {
  const tabs = [{ name: 'Plex Server' }, { name: 'plex' }, { name: 'Sonarr-4K' }];

  it('takes a dash for a space or for a dash', () => {
    expect(findTab(tabs, 'Plex-Server')).toBe(tabs[0]);
    expect(findTab(tabs, 'Plex Server')).toBe(tabs[0]);
    expect(findTab(tabs, 'Sonarr-4K')).toBe(tabs[2]);
  });

  it('prefers the same letter case, and else takes another one', () => {
    expect(findTab(tabs, 'plex')).toBe(tabs[1]);
    expect(findTab(tabs, 'PLEX')).toBe(tabs[1]);
    expect(findTab(tabs, 'sonarr-4k')).toBe(tabs[2]);
  });

  it('finds nothing for a name that no tab has', () => {
    expect(findTab(tabs, 'Radarr')).toBeUndefined();
  });
});

describe('router', () => {
  it('follows the address of the page', () => {
    router.go(PAGES.login);
    expect(router.route).toEqual({ page: 'login' });
    expect(window.location.hash).toBe('#/login');

    window.location.hash = '#Plex';
    window.dispatchEvent(new HashChangeEvent('hashchange'));
    expect(router.route).toEqual({ page: 'tab', name: 'Plex' });
  });

  it('stays once on a form with unsaved changes, and goes on the next try', () => {
    router.go(PAGES.login);
    const form = Symbol('form');
    unsaved.mark(form, undefined, true);
    try {
      router.go('#Plex');
      expect(router.route).toEqual({ page: 'login' });
      expect(window.location.hash).toBe('#/login');

      router.go('#Plex');
      expect(router.route).toEqual({ page: 'tab', name: 'Plex' });
    } finally {
      unsaved.mark(form, undefined, false);
    }
  });

  it('puts the address back when a link leaves a form with unsaved changes', () => {
    router.go(PAGES.login);
    const form = Symbol('form');
    unsaved.mark(form, undefined, true);
    try {
      window.location.hash = '#Plex';
      window.dispatchEvent(new HashChangeEvent('hashchange'));
      expect(router.route).toEqual({ page: 'login' });
      expect(window.location.hash).toBe('#/login');

      window.location.hash = '#Plex';
      window.dispatchEvent(new HashChangeEvent('hashchange'));
      expect(router.route).toEqual({ page: 'tab', name: 'Plex' });
    } finally {
      unsaved.mark(form, undefined, false);
    }
  });

  it('goes at once when the settings with the changes stay loaded behind the next page (issue #49)', () => {
    router.go(PAGES.generalSettings);
    const form = Symbol('form');
    const kept = document.createElement('div');
    const inside = document.createElement('section');
    kept.append(inside);
    unsaved.mark(form, inside, true);
    const asked: unknown[] = [];
    keptSettings.element = kept;
    keptSettings.keeps = (next) => {
      asked.push(next);
      return next.page !== 'settings';
    };
    try {
      router.go('#Plex');
      expect(router.route).toEqual({ page: 'tab', name: 'Plex' });
      expect(asked).toEqual([{ page: 'tab', name: 'Plex' }]);

      // Another page of the settings takes the place of the form: the first try stays.
      router.go(PAGES.userSettings);
      expect(router.route).toEqual({ page: 'tab', name: 'Plex' });
      router.go(PAGES.userSettings);
      expect(router.route).toEqual({ page: 'settings', section: 'users' });
    } finally {
      unsaved.mark(form, undefined, false);
      keptSettings.element = undefined;
      keptSettings.keeps = () => false;
    }
  });
});
