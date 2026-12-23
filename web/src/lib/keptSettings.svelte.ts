// The settings stay loaded while another page shows, as PHP Organizr keeps its settings
// open: the page, its vertical tab, the place it was scrolled to and the edits that were not
// saved yet are all still there when the Admin comes back (issue #49). A reload of the page
// starts the settings again.

import type { Route } from './route.svelte';

class KeptSettings {
  /** Whether the settings are loaded, but hidden behind another page. */
  hidden = $state(false);
  /** The element that the loaded settings stand in. */
  element: Element | undefined = undefined;
  /** Whether the settings, as they show now, stay as they are when `next` opens. */
  keeps: (next: Route) => boolean = () => false;

  /** The element of the settings when nothing in them is lost by going to `next`. */
  keptFor(next: Route): Element | undefined {
    return this.element && this.keeps(next) ? this.element : undefined;
  }
}

export const keptSettings = new KeptSettings();
