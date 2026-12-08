import { describe, expect, it } from 'vitest';

import { PAGES } from './route.svelte';
import { firstSettingsPage } from './settingsMenu';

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
