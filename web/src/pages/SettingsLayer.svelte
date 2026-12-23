<script lang="ts">
  // The settings, which stay loaded behind every other page once they were open, as PHP
  // Organizr keeps them: the page, its vertical tab, the place it was scrolled to and the
  // edits that were not saved yet are still there when the Admin comes back (issue #49).
  // Hidden, they keep their full size and are only made invisible and out of reach, so the
  // place they were scrolled to stays. A dialog of the settings closes when they hide.
  import { untrack } from 'svelte';
  import type { ClassValue } from 'svelte/elements';

  import { keptSettings } from '../lib/keptSettings.svelte';
  import type { SettingsSection } from '../lib/route.svelte';
  import Content from './Content.svelte';

  let {
    section,
    shown,
    class: className,
  }: {
    section: SettingsSection;
    /** Whether the settings are the page on screen. */
    shown: boolean;
    /** The classes of the page box of the shell. */
    class?: ClassValue;
  } = $props();

  let element = $state<HTMLElement>();

  $effect(() => {
    keptSettings.element = element;
    return () => {
      keptSettings.element = undefined;
      keptSettings.hidden = false;
    };
  });

  $effect(() => {
    const hidden = !shown;
    keptSettings.hidden = hidden;
    if (hidden) {
      untrack(() => {
        for (const dialog of element?.querySelectorAll('dialog[open]') ?? []) {
          (dialog as HTMLDialogElement).close();
        }
      });
    }
  });
</script>

<div bind:this={element} class={[className, !shown && 'org-frame-away']} inert={!shown}>
  <Content content={{ kind: 'settings', section }} />
</div>
