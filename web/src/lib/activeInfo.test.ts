import { afterEach, describe, expect, it } from 'vitest';

import { stubApi } from '../test-helpers';
import { browserFacts, buildActiveInfo } from './activeInfo';
import { session } from './session.svelte';
import type { Launch } from './types';

function launch(more: Record<string, unknown> = {}) {
  return {
    categories: [{ id: 1, category: 'Media' }],
    tabs: [{ id: 3, name: 'Sonarr' }],
    user: {
      token: 'the-session-token',
      username: 'robin',
      group: 'Admin',
      groupID: 0,
      userID: 1,
      loggedin: true,
      tokenList: [{ id: 7, token: 'another-token', ip: '10.0.0.2', current: true }],
    },
    branch: 'v2-master',
    theme: 'Organizr',
    style: 'dark',
    version: '2.1.5000',
    settings: {
      sso: { plex: { oAuthEnabled: false } },
      homepage: { refresh: {}, options: {} },
      misc: { unsortedTabs: 'top', uuid: 'x' },
      ping: {},
    },
    plugins: { includes: {} },
    appearance: { title: 'Organizr' },
    status: { status: 'ok', os: 'Linux', php: 'n/a' },
    sso: { myPlexAccessToken: 'secret-plex-token', 'user-Auth': null, ombiAuth: '' },
    ...more,
  } as unknown as Launch;
}

const CHROME_ON_WINDOWS =
  'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36';

describe('activeInfo', () => {
  afterEach(() => {
    document.getElementById('activeInfo')?.remove();
  });

  it('has the fields of PHP, without a token or the value of a cookie', () => {
    const info = buildActiveInfo(launch(), CHROME_ON_WINDOWS, 'en-US');

    expect(Object.keys(info)).toEqual(
      expect.arrayContaining([
        'tabs',
        'categories',
        'timezone',
        'offest',
        'language',
        'browserName',
        'browserVersion',
        'mobile',
        'tablet',
        'osName',
        'osVersion',
        'serverOS',
        'phpVersion',
        'token',
        'user',
        'plugins',
        'branch',
        'sso',
        'settings',
        'appearance',
        'theme',
        'style',
        'version',
      ]),
    );
    expect(info.token).toBeNull();
    expect(info).toMatchObject({
      language: 'en-US',
      browserName: 'Chrome',
      browserVersion: '131.0.0.0',
      osName: 'Windows',
      osVersion: '10.0',
      mobile: false,
      tablet: false,
      serverOS: 'Linux',
      branch: 'v2-master',
      version: '2.1.5000',
      user: { username: 'robin', token: null, tokenList: [{ id: 7, token: null }] },
      sso: { myPlexAccessToken: true, 'user-Auth': false, ombiAuth: false },
    });
    expect(JSON.stringify(info)).not.toMatch(/the-session-token|another-token|secret-plex-token/);
  });

  it('is frozen, so a script cannot change what the page uses', () => {
    const info = buildActiveInfo(launch(), CHROME_ON_WINDOWS, 'en-US');

    expect(Object.isFrozen(info)).toBe(true);
    expect(Object.isFrozen(info.settings)).toBe(true);
    expect(Object.isFrozen((info.tabs as unknown[])[0])).toBe(true);
  });

  it('tells phones and tablets apart', () => {
    expect(
      browserFacts(
        'Mozilla/5.0 (iPhone; CPU iPhone OS 17_5 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.5 Mobile/15E148 Safari/604.1',
      ),
    ).toMatchObject({
      browserName: 'Safari',
      osName: 'iOS',
      osVersion: '17.5',
      mobile: true,
      tablet: false,
    });
    expect(
      browserFacts(
        'Mozilla/5.0 (Linux; Android 14; SM-X710) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36',
      ),
    ).toMatchObject({ osName: 'Android', mobile: false, tablet: true });
  });

  it('is set on window at each load, with the marker element of PHP', async () => {
    stubApi({ 'GET launch': { data: launch() } });
    await session.load();
    const before = (window as unknown as { activeInfo: { user: { username: string } } }).activeInfo;
    expect(before.user.username).toBe('robin');
    expect(document.getElementById('activeInfo')).not.toBeNull();

    const changed = launch({ version: '2.1.5001' });
    stubApi({ 'GET launch': { data: changed } });
    await session.load();

    expect((window as unknown as { activeInfo: { version: string } }).activeInfo.version).toBe(
      '2.1.5001',
    );
    expect(document.querySelectorAll('#activeInfo')).toHaveLength(1);
  });
});
