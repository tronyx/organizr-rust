import { afterEach, describe, expect, it, vi } from 'vitest';

import { stubApi } from '../test-helpers';
import { browser } from './oidc';
import { session } from './session.svelte';
import { logOut } from './shellActions';

function launch(oidc?: { enabled: boolean; autoRedirect: string; logoutURL: string }) {
  return {
    data: {
      user: { username: 'robin', group: 'User', groupID: 4, userID: 5, loggedin: true },
      tabs: [],
      categories: [],
      plugins: { includes: {} },
      appearance: { title: 'Organizr' },
      settings: {
        sso: { plex: { oAuthEnabled: false } },
        homepage: { refresh: {}, options: {} },
        misc: {},
        ping: {},
        ...(oidc ? { login: { oidc } } : {}),
      },
      status: { status: 'ok' },
    },
  };
}

describe('logOut', () => {
  afterEach(() => {
    vi.restoreAllMocks();
    window.location.hash = '';
  });

  it('loads the start page again after the logout, as PHP Organizr does (issue #10)', async () => {
    const go = vi.spyOn(browser, 'go').mockImplementation(() => undefined);
    stubApi({ 'GET launch': launch() });
    await session.load();
    window.location.hash = '#Sonarr';
    const sent = stubApi({ 'GET logout': {} });

    await logOut();

    expect(sent.map((request) => request.path)).toEqual(['logout']);
    // A fresh page, without the tab: nothing of the logged-in page stays.
    expect(go).toHaveBeenCalledWith(`${window.location.pathname}${window.location.search}`);
  });

  it('goes to the logout address of the OpenID Connect login instead', async () => {
    const go = vi.spyOn(browser, 'go').mockImplementation(() => undefined);
    const oidc = { enabled: true, autoRedirect: '', logoutURL: 'https://id.example.com/logout' };
    stubApi({ 'GET launch': launch(oidc) });
    await session.load();
    stubApi({ 'GET logout': {} });

    await logOut();

    expect(go).toHaveBeenCalledTimes(1);
    expect(go).toHaveBeenCalledWith('https://id.example.com/logout');
  });
});
