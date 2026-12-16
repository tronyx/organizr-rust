// What the interface knows about the install and the caller: the answer of `GET /launch`.

import { publishActiveInfo } from './activeInfo';
import { api, failureText } from './api';
import { frameAllow, frameSandbox } from './frames.svelte';
import { browserStorage, copyJellyfinLogin } from './jellyfinSso';
import { applyLook, type Look } from './look';
import { syncThemeColorSoon } from './themeColor';
import { applyCustomScript, applyIcons, DEFAULT_THEME } from './theme';
import {
  CO_ADMIN,
  type Launch,
  type MenuCategory,
  type MenuTab,
  type UnsortedPlace,
} from './types';

class Session {
  /** The last answer of `GET /launch`. `null` until the first one arrives. */
  launch = $state<Launch | null>(null);
  /** Why the last load failed. */
  error = $state<string | null>(null);
  loading = $state(false);

  /** The layout and theme of the caller. An older server sends none: that is OG. */
  look = $derived<Look>(
    this.launch?.look ?? {
      layout: 'og',
      theme: this.launch?.theme ?? DEFAULT_THEME,
      colorSet: 'dark',
      source: 'default',
    },
  );

  /** Whether the install waits for the set-up wizard. */
  needsSetUp = $derived(this.launch?.status.status === 'wizard');
  loggedIn = $derived(this.launch?.user?.loggedin === true);
  /** Whether the account is locked: the interface then shows only the lock screen. */
  locked = $derived(this.loggedIn && this.launch?.user?.locked === 1);
  /** Whether the caller may manage tabs and categories. */
  canManage = $derived(this.loggedIn && (this.launch?.user?.groupID ?? 999) <= CO_ADMIN);
  tabs = $derived<MenuTab[]>(this.launch?.tabs || []);
  categories = $derived<MenuCategory[]>(this.launch?.categories || []);
  unsortedPlace = $derived<UnsortedPlace>(this.launch?.settings.misc.unsortedTabs ?? 'top');
  /** The `allow` list of the frames of tabs and bookmarks (issue #41). */
  frameAllow = $derived(frameAllow(this.launch?.settings.misc.iframeAllow));
  /** The `sandbox` of the frames of tabs and bookmarks (issue #41). */
  frameSandbox = $derived(frameSandbox(this.launch?.settings.misc.sandbox));

  /** Asks the server again. Call it at the start and after a login, a logout or a change. */
  async load(): Promise<void> {
    this.loading = true;
    try {
      const { data } = await api<Launch>('GET', 'launch');
      this.launch = data;
      this.error = null;
      document.title = data.appearance.title || 'Organizr';
      applyLook(this.look, data.theme, data.appearance);
      syncThemeColorSoon();
      applyIcons(data.appearance.favIcons);
      // Before the custom script, which may read it (issue #11).
      publishActiveInfo(data);
      applyCustomScript(data.appearance, data.status.status === 'ok');
      if (data.user?.loggedin) {
        copyJellyfinLogin(
          data.settings.sso.jellyfin,
          document.cookie,
          location.origin,
          browserStorage,
        );
      }
    } catch (failure) {
      this.error = failureText(failure);
    } finally {
      this.loading = false;
    }
  }
}

export const session = new Session();
