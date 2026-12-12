<script lang="ts">
  // The media search of the top bar of PHP Organizr: a pop-up with "Search My Media"
  // that asks the media server as the person types, and shows the matches as posters.
  // A poster opens the details of its item.
  import Dialog from '../../components/Dialog.svelte';
  import { takePopup, waitingPopup } from '../../lib/popups.svelte';
  import { api, failureText } from '../../lib/api';
  import {
    type MediaService,
    posterAddress,
    showNoPoster,
    type PlexAnswer,
    type PlexItem,
    SERVICE_NAMES,
  } from '../../lib/plex';
  import MediaDetails from './MediaDetails.svelte';

  let { service }: { service: MediaService } = $props();

  /** How long the search waits after the last key, as PHP Organizr does. */
  const PAUSE = 500;

  let open = $state(false);
  let query = $state('');
  let results = $state<{ service: MediaService; query: string; items: PlexItem[] } | null>(null);
  let error = $state<string | null>(null);
  let busy = $state(false);
  let chosen = $state.raw<PlexItem | null>(null);

  $effect(() => {
    const asked = query.trim();
    const server = service;
    error = null;
    busy = false;
    if (!open || !asked) {
      results = null;
      return;
    }

    // Each query owns its timer and response, even when the same text is typed again.
    let current = true;
    const timer = setTimeout(() => {
      busy = true;
      void api<PlexAnswer>('GET', `homepage/${server}/search/${encodeURIComponent(asked)}`).then(
        (answer) => {
          if (!current) return;
          results = {
            service: server,
            query: asked,
            items: Array.isArray(answer.data.content) ? answer.data.content : [],
          };
          busy = false;
        },
        (failure: unknown) => {
          if (!current) return;
          results = null;
          error = failureText(failure);
          busy = false;
        },
      );
    }, PAUSE);
    return () => {
      current = false;
      clearTimeout(timer);
    };
  });

  // A link of a custom HTML item asks for this pop-up, as it opens PHP's `#mediaSearch-area`.
  $effect(() => {
    if (waitingPopup() === 'mediaSearch-area' && takePopup('mediaSearch-area')) {
      open = true;
    }
  });
</script>

<button
  type="button"
  class="org-header-link"
  aria-label="Search My Media"
  onclick={() => (open = true)}
>
  <i class="oi oi-themify ti-search" aria-hidden="true"></i>
</button>

{#if open}
  <Dialog title="Search My Media" onclose={() => (open = false)}>
    <input
      class="org-form-control"
      type="search"
      placeholder="Search My Media"
      aria-label="Search My Media"
      bind:value={query}
    />
    {#if busy}
      <span class="loading loading-spinner loading-sm mt-3" aria-label="Searching"></span>
    {/if}
    {#if error}
      <div role="alert" class="alert alert-error mt-3"><span>{error}</span></div>
    {/if}
    {#if results && results.service === service}
      {#if results.items.length === 0}
        <p class="mt-3 text-sm">No results for {results.query}</p>
      {:else}
        <ul class="org-search-results" aria-label="Results in {SERVICE_NAMES[service]}">
          {#each results.items as result, index (index)}
            {@const picture = posterAddress(result.imageURL)}
            <li>
              <button type="button" onclick={() => (chosen = result)}>
                <img src={picture} alt="" loading="lazy" onerror={showNoPoster} />
                <span class="truncate text-xs">{result.title}</span>
              </button>
            </li>
          {/each}
        </ul>
      {/if}
    {/if}
  </Dialog>
{/if}

{#if chosen}
  <MediaDetails
    item={chosen}
    detailsPath="homepage/{service}/metadata"
    serverName={SERVICE_NAMES[service]}
    onclose={() => (chosen = null)}
  />
{/if}
