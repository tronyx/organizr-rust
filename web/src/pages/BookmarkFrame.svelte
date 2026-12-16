<script lang="ts">
  // A bookmark that opens inside Organizr (D-226): its address in a frame of the main area,
  // as a tab of the type iFrame shows its application. The page of the bookmarks says which
  // bookmarks the person sees, so a bookmark of another level, a bookmark that is switched
  // off and an address that is no link never get a frame.
  import Notice from '../components/Notice.svelte';
  import type { BookmarkCategory, BookmarkTile } from '../components/BookmarkTiles.svelte';
  import { api, failureText } from '../lib/api';
  import { bookmarkLink } from '../lib/bookmarks';
  import { session } from '../lib/session.svelte';

  let { id }: { id: number } = $props();

  /** The bookmark and its address; `null` when the person has no such bookmark. */
  let shown = $state<{ tile: BookmarkTile; address: string } | null | undefined>(undefined);
  let error = $state<string | null>(null);

  $effect(() => {
    const wanted = id;
    shown = undefined;
    error = null;
    let current = true;
    void api<{ categories: BookmarkCategory[] }>('GET', 'plugins/bookmark/page').then(
      (answer) => {
        if (!current) return;
        const tile = answer.data.categories
          .flatMap((category) => category.tabs)
          .find((one) => one.id === wanted && one.target === 'organizr');
        const address = tile ? bookmarkLink(tile.url) : undefined;
        shown = tile && address ? { tile, address } : null;
      },
      (failure: unknown) => {
        if (current) error = failureText(failure);
      },
    );
    return () => {
      current = false;
    };
  });
</script>

{#if error}
  <Notice title="Bookmark">
    <div role="alert" class="alert alert-error"><span>{error}</span></div>
  </Notice>
{:else if shown === null}
  <Notice title="No such bookmark">
    <p>You have no bookmark that opens here.</p>
  </Notice>
{:else if shown}
  <iframe
    class="absolute inset-0 size-full border-0"
    src={shown.address}
    title={shown.tile.name}
    allow={session.frameAllow}
    sandbox={session.frameSandbox}
  ></iframe>
{:else}
  <main class="grid min-h-[60vh] place-items-center" aria-busy="true">
    <span class="loading loading-spinner loading-lg" aria-label="The bookmark is loading"></span>
  </main>
{/if}
