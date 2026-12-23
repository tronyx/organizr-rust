// The menu of the settings: the groups of PHP Organizr's main tabs, each with its pages.
// Most pages are PHP's sub tabs. Sign-in, Login & Security and Tab Options are pages that
// PHP does not have: they hold settings that PHP shows on its other pages. Both layouts
// read the menu: OG draws it as tabs, the modern layout as a side menu.

import { PAGES, type SettingsSection } from './route.svelte';

export type PageName = keyof typeof PAGES;

/**
 * A page of the settings: its section, the name of its address and its label. A page of
 * a plugin names the setting that turns the plugin on, and shows only while it is on.
 */
export interface MenuPage {
  section: SettingsSection;
  page: PageName;
  label: string;
  plugin?: string;
}

/**
 * A main tab of PHP Organizr, with its name and its picture, and the pages under it. A
 * page that PHP does not have is under the tab of PHP that holds its settings.
 */
export interface MenuGroup {
  name: string;
  icon: string;
  pages: [MenuPage, ...MenuPage[]];
}

export const SETTINGS_MENU: [MenuGroup, ...MenuGroup[]] = [
  {
    name: 'Tab Editor',
    icon: 'ti-layout-tab-v',
    pages: [
      { section: 'tabs', page: 'tabSettings', label: 'Tabs' },
      { section: 'categories', page: 'categorySettings', label: 'Categories' },
      { section: 'homepage', page: 'homepageSettings', label: 'Homepage Items' },
      { section: 'homepage-order', page: 'homepageOrderSettings', label: 'Homepage Order' },
      { section: 'tab-options', page: 'tabOptionsSettings', label: 'Tab Options' },
      // PHP's bookmark plugin adds its editor to the Tab Editor as two pages (issue #27).
      {
        section: 'bookmarks',
        page: 'bookmarkSettings',
        label: 'Bookmarks',
        plugin: 'BOOKMARK-enabled',
      },
    ],
  },
  {
    name: 'Customize',
    icon: 'ti-paint-bucket',
    pages: [
      { section: 'appearance', page: 'appearanceSettings', label: 'Appearance' },
      { section: 'themes', page: 'themeSettings', label: 'Marketplace' },
    ],
  },
  {
    name: 'User Management',
    icon: 'ti-user',
    pages: [
      { section: 'users', page: 'userSettings', label: 'Manage Users' },
      { section: 'groups', page: 'groupSettings', label: 'Manage Groups' },
      { section: 'import', page: 'importUserSettings', label: 'Import Users' },
    ],
  },
  {
    name: 'Image Manager',
    icon: 'ti-image',
    pages: [{ section: 'images', page: 'imageSettings', label: 'Image Manager' }],
  },
  {
    name: 'Plugins',
    icon: 'ti-plug',
    pages: [
      { section: 'plugins', page: 'pluginSettings', label: 'Active' },
      { section: 'plugins-inactive', page: 'inactivePluginSettings', label: 'Inactive' },
      { section: 'plugin-marketplace', page: 'pluginMarketplace', label: 'Marketplace' },
    ],
  },
  {
    name: 'System Settings',
    icon: 'ti-settings',
    pages: [
      { section: 'about', page: 'aboutSettings', label: 'About' },
      { section: 'general', page: 'generalSettings', label: 'General' },
      { section: 'sign-in', page: 'signInSettings', label: 'Sign-in' },
      { section: 'login-security', page: 'loginSecuritySettings', label: 'Login & Security' },
      { section: 'login', page: 'loginSettings', label: 'SSO' },
      { section: 'logs', page: 'logSettings', label: 'Logs' },
      { section: 'updates', page: 'updateSettings', label: 'Updates' },
      { section: 'backups', page: 'backupSettings', label: 'Backup' },
      { section: 'donate', page: 'donateSettings', label: 'Donate' },
    ],
  },
];

/**
 * The menu as it shows: without the pages of the plugins that are off. `plugins` holds
 * the settings `<prefix>-enabled`, as the part `plugins` of `GET /launch` gives them.
 */
export function settingsMenu(plugins: Record<string, unknown> | undefined): MenuGroup[] {
  return SETTINGS_MENU.map((group) => ({
    ...group,
    pages: group.pages.filter(
      (page) => page.plugin === undefined || plugins?.[page.plugin] === true,
    ) as MenuGroup['pages'],
  }));
}

/**
 * The address of the first page of the group that the setting `defaultSettingsTab` names:
 * the place of the group in the menu, from 0 for Tab Editor to 5 for System Settings, as
 * in PHP. Any other value gives the first group (D-241).
 */
export function firstSettingsPage(value: unknown): string {
  return PAGES[firstPageOf(value).page];
}

/** The section of the first page of the group that `defaultSettingsTab` names (D-241). */
export function firstSettingsSection(value: unknown): SettingsSection {
  return firstPageOf(value).section;
}

function firstPageOf(value: unknown): MenuPage {
  const place = typeof value === 'number' ? value : Number(value);
  const group = (Number.isInteger(place) && SETTINGS_MENU[place]) || SETTINGS_MENU[0];
  return group.pages[0];
}

/** The group and page of a section; an unknown section gives the first page. */
export function settingsPlace(section: string): { group: MenuGroup; page: MenuPage } {
  const group =
    SETTINGS_MENU.find((entry) => entry.pages.some((item) => item.section === section)) ??
    SETTINGS_MENU[0];
  const page = group.pages.find((item) => item.section === section) ?? group.pages[0];
  return { group, page };
}

/**
 * The name of a settings page for the top bar, such as "Settings · Tabs". A label that
 * two pages share, or that says little alone, comes with its group.
 */
export function settingsTitle(section: string): string {
  const { group, page } = settingsPlace(section);
  const shared =
    page.label === 'Settings' ||
    SETTINGS_MENU.flatMap((entry) => entry.pages).filter((item) => item.label === page.label)
      .length > 1;
  return shared ? `Settings · ${group.name} · ${page.label}` : `Settings · ${page.label}`;
}
