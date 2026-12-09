import { describe, expect, it } from 'vitest';

import { PAGES } from './route.svelte';
import { firstSettingsPage, SETTINGS_MENU, settingsMenu, settingsTitle } from './settingsMenu';

describe('firstSettingsPage', () => {
  it('opens the first page of the group that defaultSettingsTab names (D-241)', () => {
    expect(firstSettingsPage(0)).toBe(PAGES.tabSettings);
    expect(firstSettingsPage(1)).toBe(PAGES.appearanceSettings);
    expect(firstSettingsPage(2)).toBe(PAGES.userSettings);
    expect(firstSettingsPage(3)).toBe(PAGES.imageSettings);
    expect(firstSettingsPage(4)).toBe(PAGES.pluginSettings);
    expect(firstSettingsPage(5)).toBe(PAGES.aboutSettings);
    // PHP stores the value as text.
    expect(firstSettingsPage('5')).toBe(PAGES.aboutSettings);
  });

  it('opens the first group for any other value', () => {
    for (const value of [undefined, '', 6, -1, 1.5, 'five', null]) {
      expect(firstSettingsPage(value)).toBe(PAGES.tabSettings);
    }
  });
});

describe('settingsMenu', () => {
  const labels = (plugins?: Record<string, unknown>) =>
    settingsMenu(plugins)[0]?.pages.map((page) => page.label);

  it('lists Bookmarks under Tab Editor only while the bookmark plugin is on (issue #27)', () => {
    expect(labels({ 'BOOKMARK-enabled': true })).toEqual([
      'Tabs',
      'Categories',
      'Homepage Items',
      'Homepage Order',
      'Tab Options',
      'Bookmarks',
    ]);
    for (const plugins of [undefined, {}, { 'BOOKMARK-enabled': false }]) {
      expect(labels(plugins)).not.toContain('Bookmarks');
    }
  });

  it('keeps every other page and every group', () => {
    const menu = settingsMenu({});
    expect(menu.map((group) => group.name)).toEqual(SETTINGS_MENU.map((group) => group.name));
    expect(menu.flatMap((group) => group.pages)).toHaveLength(23);
  });

  it('names the page in the top bar', () => {
    expect(settingsTitle('bookmarks')).toBe('Settings · Bookmarks');
    expect(PAGES.bookmarkSettings).toBe('#/settings/bookmarks');
  });
});
