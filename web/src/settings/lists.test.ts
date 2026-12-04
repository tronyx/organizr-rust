import { describe, expect, it } from 'vitest';

import { stubApi } from '../test-helpers';
import { loadList, loadLists } from './lists';

describe('loadList', () => {
  it('asks the routes of the plugin lists for their choices', async () => {
    const plex = [{ label: 'Films', value: '7001' }];
    const groups = [{ label: 'family', value: 'family' }];
    const komga = [{ label: 'Comics', value: '0A1B' }];
    const sent = stubApi({
      'GET plugins/plexlibraries/libraries': { data: plex },
      'GET plugins/invites/nextcloud/groups': { data: groups },
      'GET plugins/invites/komga/libraries': { data: komga },
    });

    expect(await loadList('plex-libraries')).toEqual(plex);
    expect(await loadList('nextcloud-groups')).toEqual(groups);
    expect(await loadList('komga-libraries')).toEqual(komga);
    expect(sent.map((request) => request.path)).toEqual([
      'plugins/plexlibraries/libraries',
      'plugins/invites/nextcloud/groups',
      'plugins/invites/komga/libraries',
    ]);
  });

  it('asks the routes of the library lists of Plex and Tautulli (issue #7)', async () => {
    const sent = stubApi({
      'GET homepage/plex/libraries': { data: [{ label: 'Films', value: '1' }] },
      'GET homepage/tautulli/libraries': { data: [{ label: 'Films', value: '1' }] },
      'GET plugins/invites/plex/libraries': { data: [{ label: 'Films', value: '7001' }] },
    });

    expect(await loadList('plex-sections')).toEqual([{ label: 'Films', value: '1' }]);
    expect(await loadList('tautulli-libraries')).toEqual([{ label: 'Films', value: '1' }]);
    expect(await loadList('plex-invite-libraries')).toEqual([{ label: 'Films', value: '7001' }]);
    expect(sent.map((request) => request.path)).toEqual([
      'homepage/plex/libraries',
      'homepage/tautulli/libraries',
      'plugins/invites/plex/libraries',
    ]);
  });

  it('keeps the reason that the server gives for an empty list', async () => {
    stubApi({
      'GET homepage/tautulli/libraries': {
        data: [],
        message: 'Tautulli refused the request. Check the API key',
      },
    });

    const loaded = await loadLists(
      [{ key: 'x', kind: 'multi-select', label: 'X', source: 'tautulli-libraries' }],
      0,
    );

    expect(loaded.lists['tautulli-libraries']).toEqual([]);
    expect(loaded.reasons?.['tautulli-libraries']).toBe(
      'Tautulli refused the request. Check the API key',
    );
  });

  it('asks the route of Netdata for its contexts', async () => {
    const contexts = [{ label: 'system.load — System Load Average (load)', value: 'system.load' }];
    const sent = stubApi({ 'GET homepage/netdata/contexts': { data: contexts } });

    expect(await loadList('netdata-contexts')).toEqual(contexts);
    expect(sent.map((request) => request.path)).toEqual(['homepage/netdata/contexts']);
  });

  it('gives no choices when a plugin list is empty', async () => {
    stubApi({ 'GET plugins/invites/komga/libraries': { data: [] } });

    expect(await loadList('komga-libraries')).toEqual([]);
  });

  it('fails when the route of a plugin list fails', async () => {
    stubApi({ 'GET plugins/invites/nextcloud/groups': { status: 500, message: 'Broken' } });

    await expect(loadList('nextcloud-groups')).rejects.toThrow();
  });

  it('needs no route for the values of a setting', async () => {
    const sent = stubApi({});

    expect(await loadList('setting-values')).toEqual([]);
    expect(sent).toEqual([]);
  });
});
