// The data of a homepage item: loaded when the item shows, and again after each interval.

import { onMount } from 'svelte';

import { api, failureText } from './api';
import { session } from './session.svelte';

/** The shortest time between two loads, in milliseconds. */
export const SHORTEST_REFRESH = 5000;

/** The time between two loads when the settings name none, in milliseconds. */
export const DEFAULT_REFRESH = 60000;

/** The time between two loads of an item, from the setting with the given key. */
export function refreshTime(refresh: Record<string, unknown> | undefined, key: string): number {
  const stored = Number(refresh?.[key]);
  if (!Number.isFinite(stored) || stored <= 0) {
    return DEFAULT_REFRESH;
  }
  return Math.max(stored, SHORTEST_REFRESH);
}

/** What an item knows about its data. */
export interface ItemData<T> {
  /** The data of the last load that passed, or nothing before the first one. */
  readonly data: T | null;
  /** Why the last load failed, or nothing when it passed. */
  readonly error: string | null;
  /** Loads the data now. */
  reload(): Promise<void>;
}

/** The time between two loads from a number of minutes, in milliseconds. */
export function minutesOfRefresh(minutes: number): number {
  if (!Number.isFinite(minutes) || minutes <= 0) {
    return DEFAULT_REFRESH;
  }
  return Math.max(minutes * 60000, SHORTEST_REFRESH);
}

/**
 * Loads the data of an item from `path` while the component that calls this is shown.
 * `refreshKey` is the key of the setting that holds the time between two loads. An
 * item whose setting holds minutes names them in `minutes`, and the key is not read.
 */
export function itemData<T>(path: string, refreshKey: string, minutes?: number): ItemData<T> {
  let data = $state<T | null>(null);
  let error = $state<string | null>(null);

  let timer: ReturnType<typeof setTimeout> | undefined;
  let pending: Promise<void> | undefined;
  let requested = false;
  let stopped = false;
  let every = DEFAULT_REFRESH;

  async function load() {
    try {
      data = (await api<T>('GET', path)).data;
      error = null;
    } catch (failure) {
      error = failureText(failure);
    }
  }

  // A manual refresh after a change needs a new read even if a poll is in flight.
  // Combine simultaneous requests into one follow-up, then restart the interval.
  async function refresh() {
    do {
      requested = false;
      await load();
    } while (requested && !stopped);
    pending = undefined;
    if (!stopped) timer = setTimeout(() => void reload(), every);
  }

  function reload(): Promise<void> {
    if (stopped) return Promise.resolve();
    clearTimeout(timer);
    if (pending) {
      requested = true;
      return pending;
    }
    pending = refresh();
    return pending;
  }

  onMount(() => {
    every =
      minutes === undefined
        ? refreshTime(session.launch?.settings.homepage.refresh, refreshKey)
        : minutesOfRefresh(minutes);
    void reload();
    return () => {
      stopped = true;
      clearTimeout(timer);
    };
  });

  return {
    get data() {
      return data;
    },
    get error() {
      return error;
    },
    reload,
  };
}
