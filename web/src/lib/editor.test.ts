import { describe, expect, it } from 'vitest';

import {
  asSwitch,
  changedFields,
  homepageItemOfTab,
  inMenuOrder,
  isFixedGroup,
  placesAfterDrop,
  placesAfterMove,
} from './editor';

describe('inMenuOrder', () => {
  it('sorts by place, and by id for the same place', () => {
    const items = [
      { id: 3, order: 2 },
      { id: 2, order: 7 },
      { id: 1, order: 2 },
    ];

    expect(inMenuOrder(items).map((item) => item.id)).toEqual([1, 3, 2]);
    // The list itself stays as it is.
    expect(items.map((item) => item.id)).toEqual([3, 2, 1]);
  });
});

describe('placesAfterMove', () => {
  // Places with gaps and a place that two records share, as an old install can have them.
  const items = [
    { id: 10, order: 2 },
    { id: 11, order: 2 },
    { id: 12, order: 9 },
  ];

  it('moves a record one step and numbers all places from 1', () => {
    expect(placesAfterMove(items, 2, -1)).toEqual([
      { id: 10, order: 1 },
      { id: 12, order: 2 },
      { id: 11, order: 3 },
    ]);
    expect(placesAfterMove(items, 0, 1)).toEqual([
      { id: 11, order: 1 },
      { id: 10, order: 2 },
      { id: 12, order: 3 },
    ]);
  });

  it('gives nothing when the record cannot move further', () => {
    expect(placesAfterMove(items, 0, -1)).toBeNull();
    expect(placesAfterMove(items, 2, 1)).toBeNull();
    expect(placesAfterMove([], 0, 1)).toBeNull();
  });
});

describe('placesAfterDrop', () => {
  const items = [
    { id: 10, order: 2 },
    { id: 11, order: 2 },
    { id: 12, order: 9 },
    { id: 13, order: 9 },
  ];

  it('puts a dragged record at the place of the record it was dropped on', () => {
    // Up: the last one before the first, the others move down one place.
    expect(placesAfterDrop(items, 3, 0)).toEqual([
      { id: 13, order: 1 },
      { id: 10, order: 2 },
      { id: 11, order: 3 },
      { id: 12, order: 4 },
    ]);
    // Down: the first one after the third.
    expect(placesAfterDrop(items, 0, 2)).toEqual([
      { id: 11, order: 1 },
      { id: 12, order: 2 },
      { id: 10, order: 3 },
      { id: 13, order: 4 },
    ]);
  });

  it('gives nothing for a drop on its own place or outside the list', () => {
    expect(placesAfterDrop(items, 1, 1)).toBeNull();
    expect(placesAfterDrop(items, -1, 0)).toBeNull();
    expect(placesAfterDrop(items, 0, 4)).toBeNull();
  });
});

describe('asSwitch', () => {
  it('is 1 for on and 0 for off', () => {
    expect(asSwitch(true)).toBe(1);
    expect(asSwitch(false)).toBe(0);
  });
});

describe('isFixedGroup', () => {
  it('is true for the groups of the Admin and of guests only', () => {
    expect(isFixedGroup({ group_id: 0 })).toBe(true);
    expect(isFixedGroup({ group_id: 999 })).toBe(true);
    expect(isFixedGroup({ group_id: 1 })).toBe(false);
    expect(isFixedGroup({ group_id: 998 })).toBe(false);
  });
});

describe('changedFields', () => {
  it('holds the fields with another value, and nothing else', () => {
    const stored = { username: 'zoe', email: 'zoe@example.com', group_id: 4, image: '' };

    expect(changedFields(stored, { ...stored })).toEqual({});
    expect(changedFields(stored, { ...stored, username: 'Zoe', group_id: 0 })).toEqual({
      username: 'Zoe',
      group_id: 0,
    });
    // A value that was emptied is a change.
    expect(changedFields({ ...stored, image: 'z.png' }, stored)).toEqual({ image: '' });
  });
});

describe('homepageItemOfTab', () => {
  const tab = (name: string, url: string | null = null, url_local: string | null = null) => ({
    name,
    url,
    url_local,
  });

  it('finds the item by the name of the tab, as checkTabHomepageItem() of PHP', () => {
    expect(homepageItemOfTab(tab('Sonarr 4K'))).toBe('sonarr');
    expect(homepageItemOfTab(tab('My qBit'))).toBe('qbittorrent');
    expect(homepageItemOfTab(tab('UniFi'))).toBe('unifi');
  });

  it('finds the item by the path of the address, or by the local address', () => {
    expect(homepageItemOfTab(tab('New This Week', 'https://example.com/tautulli/weekly'))).toBe(
      'tautulli',
    );
    expect(homepageItemOfTab(tab('Shows', null, 'http://192.168.0.2:8989/sonarr'))).toBe('sonarr');
  });

  it('looks at the host only when the address has no path', () => {
    expect(homepageItemOfTab(tab('Movies', 'https://radarr.example.com/'))).toBe('radarr');
    // With a path, the host no longer counts.
    expect(homepageItemOfTab(tab('Movies', 'https://radarr.example.com/movies'))).toBeNull();
  });

  it('keeps the order of the checks of PHP', () => {
    // "sab" comes after "plex", and Plex is not taken for PlexPy.
    expect(homepageItemOfTab(tab('Plex SAB'))).toBe('plex');
    expect(homepageItemOfTab(tab('PlexPy'))).toBeNull();
    expect(homepageItemOfTab(tab('Sickchill'))).toBe('sickrage');
    expect(homepageItemOfTab(tab('RSScrawler'))).toBe('jdownloader');
  });

  it('finds nothing for a tab with no item', () => {
    expect(homepageItemOfTab(tab('Seerr', 'https://example.com/seerr'))).toBeNull();
    expect(homepageItemOfTab(tab('Homepage', 'api/v2/page/homepage'))).toBeNull();
  });
});
