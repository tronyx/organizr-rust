// The frames of the tabs that are loaded, so the bar at the top can load one again or
// close it.

import { opensNewWindow, tabAddress } from './menu';
import type { MenuTab } from './types';

/** The names of a list setting such as `a,b, c`, without the empty ones. */
function names(value: string): string[] {
  return value
    .split(',')
    .map((name) => name.trim())
    .filter((name) => name !== '');
}

/**
 * The `allow` list of a frame from the setting "iFrame Allow", as PHP Organizr builds it:
 * `a; b`. An empty setting gives no list. Without the setting, the frame may still go
 * full screen.
 */
export function frameAllow(setting: unknown): string | undefined {
  if (typeof setting !== 'string') {
    return 'fullscreen';
  }
  return names(setting).join('; ') || undefined;
}

/**
 * The `sandbox` of a frame from the setting "iFrame Sandbox", as PHP Organizr builds it:
 * `a b`. An empty setting, or no setting, puts no sandbox on the frame.
 */
export function frameSandbox(setting: unknown): string | undefined {
  if (typeof setting !== 'string') {
    return undefined;
  }
  return names(setting).join(' ') || undefined;
}

class Frames {
  /** The ids of the tabs that the person has opened. */
  opened = $state<number[]>([]);
  /** The same ids, in the order they were last shown: the most recent one last. */
  recent = $state<number[]>([]);
  /** How often each frame was loaded again. A new number makes a new frame. */
  loads = $state<Record<number, number>>({});
  /** An address that a frame shows in the place of the address of its tab. */
  addresses = $state<Record<number, string>>({});

  /** Marks a tab as opened, so it gets a frame and keeps it, and as the one shown last. */
  open(id: number) {
    if (!this.opened.includes(id)) {
      this.opened.push(id);
    }
    if (this.recent.at(-1) !== id) {
      this.recent = [...this.recent.filter((one) => one !== id), id];
    }
  }

  /** Loads the frame of a tab again, at the address of the tab. */
  reload(id: number) {
    this.forgetAddress(id);
    this.loads[id] = (this.loads[id] ?? 0) + 1;
  }

  /**
   * Opens a tab with another address in its frame: the page of an item of a media
   * server, as the "Tab Name" of PHP Organizr does (PHP issue #1884).
   */
  openAt(id: number, address: string) {
    this.addresses[id] = address;
    this.loads[id] = (this.loads[id] ?? 0) + 1;
    this.open(id);
  }

  /** Takes the frame of a tab away. The tab loads again when it is opened again. */
  close(id: number) {
    this.opened = this.opened.filter((one) => one !== id);
    this.recent = this.recent.filter((one) => one !== id);
    this.forgetAddress(id);
  }

  /** Drops the address that a frame shows in the place of the address of its tab. */
  private forgetAddress(id: number) {
    if (id in this.addresses) {
      this.addresses = Object.fromEntries(
        Object.entries(this.addresses).filter(([key]) => Number(key) !== id),
      );
    }
  }

  /** Forgets every frame. */
  reset() {
    this.opened = [];
    this.recent = [];
    this.loads = {};
    this.addresses = {};
  }
}

export const frames = new Frames();

/**
 * Whether a tab has a frame now: a framed tab with an address, opened once or marked
 * "preload". The frames, the marks of the menu and closing a tab all ask this.
 */
export function isLoaded(tab: MenuTab): boolean {
  return (
    tab.type === 1 &&
    !opensNewWindow(tab) &&
    Boolean(tabAddress(tab)) &&
    (frames.opened.includes(tab.id) || tab.preload === 1)
  );
}
