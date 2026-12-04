// Helpers for the editors of tabs, categories, groups and users.

/** A record with a place in the menu. */
export interface Placed {
  id: number;
  order: number;
}

/** The records in the order of the menu: by place, and by id for the same place. */
export function inMenuOrder<T extends Placed>(items: T[]): T[] {
  return [...items].sort((first, second) => first.order - second.order || first.id - second.id);
}

/**
 * The places of all records after the one at `index` moved one step up (`-1`) or down
 * (`1`). The places are numbered from 1, because the server takes 0 for "no place".
 * Returns `null` when the record cannot move further.
 */
export function placesAfterMove(items: Placed[], index: number, step: -1 | 1): Placed[] | null {
  const target = index + step;
  const moved = items[index];
  const other = items[target];
  if (!moved || !other) {
    return null;
  }
  const order = [...items];
  order[index] = other;
  order[target] = moved;
  return order.map((item, place) => ({ id: item.id, order: place + 1 }));
}

/**
 * The places of all records after the one at `from` was dragged onto the one at `to`: it
 * takes that place, and the records between move one place toward where it was. The
 * places are numbered from 1. Returns `null` for a drop on its own place or outside the
 * list (issue #14).
 */
export function placesAfterDrop(items: Placed[], from: number, to: number): Placed[] | null {
  const moved = items[from];
  if (!moved || from === to || to < 0 || to >= items.length) {
    return null;
  }
  const order = items.filter((_, index) => index !== from);
  order.splice(to, 0, moved);
  return order.map((item, place) => ({ id: item.id, order: place + 1 }));
}

/** A switch as the API takes it. */
export function asSwitch(on: boolean): 0 | 1 {
  return on ? 1 : 0;
}

/** The levels of the two groups that every install has and keeps. */
const ADMIN_LEVEL = 0;
export const GUEST_LEVEL = 999;

/**
 * Whether a group is one of the two that every install keeps: the group of the Admin and
 * the group of guests. Such a group cannot be deleted, and new users never join it.
 */
export function isFixedGroup(group: { group_id: number }): boolean {
  return group.group_id === ADMIN_LEVEL || group.group_id === GUEST_LEVEL;
}

/**
 * The fields of a form whose value differs from the stored one. A change request then
 * holds what the person changed, and nothing else.
 */
export function changedFields<T extends Record<string, unknown>>(
  stored: T,
  form: T,
): Record<string, unknown> {
  const changed: Record<string, unknown> = {};
  for (const [name, value] of Object.entries(form)) {
    if (stored[name] !== value) {
      changed[name] = value;
    }
  }
  return changed;
}

/**
 * The words that tie a tab to a homepage item, in the order of `checkTabHomepageItem()`
 * of PHP Organizr: the first word that the name or an address of the tab contains names
 * the item. The value is the id of the item's form.
 */
const HOMEPAGE_ITEM_WORDS: [words: string[], item: string][] = [
  [['sonarr'], 'sonarr'],
  [['radarr'], 'radarr'],
  [['lidarr'], 'lidarr'],
  [['couchpotato'], 'couchpotato'],
  [['sick'], 'sickrage'],
  [['plex'], 'plex'],
  [['emby'], 'emby'],
  [['jdownloader', 'rsscrawler'], 'jdownloader'],
  [['sab'], 'sabnzbd'],
  [['nzbget'], 'nzbget'],
  [['transmission'], 'transmission'],
  [['qbit'], 'qbittorrent'],
  [['rtorrent'], 'rtorrent'],
  [['utorrent'], 'utorrent'],
  [['deluge'], 'deluge'],
  [['ombi'], 'ombi'],
  [['healthcheck'], 'healthchecks'],
  [['jackett'], 'jackett'],
  [['prowlarr'], 'prowlarr'],
  [['unifi'], 'unifi'],
  [['tautulli'], 'tautulli'],
];

/**
 * The homepage item that a tab of the Tab Editor belongs to, as PHP finds it, or `null`.
 * Of an address with a path, only the path counts; PHP takes a tab named PlexPy for no
 * Plex.
 */
export function homepageItemOfTab(tab: {
  name: string;
  url: string | null;
  url_local: string | null;
}): string | null {
  const name = tab.name.toLowerCase();
  let url = (tab.url ?? '').toLowerCase();
  const local = (tab.url_local ?? '').toLowerCase();
  try {
    const path = new URL(url).pathname;
    if (path !== '/') {
      url = path;
    }
  } catch {
    // Not a whole address: PHP looks at it as it is.
  }
  for (const [words, item] of HOMEPAGE_ITEM_WORDS) {
    const found = words.some(
      (word) => name.includes(word) || url.includes(word) || local.includes(word),
    );
    if (found && !(item === 'plex' && name.includes('plexpy'))) {
      return item;
    }
  }
  return null;
}
