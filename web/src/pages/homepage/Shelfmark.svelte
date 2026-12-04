<script lang="ts">
  // The Shelfmark item, which PHP Organizr does not have (D-227): the downloads of
  // Shelfmark, the newest first, and its book requests. The server sends only what shows.
  import { itemData } from '../../lib/itemData.svelte';
  import DownloaderFrame from './DownloaderFrame.svelte';
  import QueueBar from './QueueBar.svelte';

  interface Download {
    title: string;
    status: string;
    state: string;
    size: string;
    source: string;
    progress: number;
  }

  interface Request {
    title: string;
    author: string;
    status: string;
    type?: string;
  }

  interface Answer {
    downloads: Download[];
    requests: Request[];
    badge: number;
    showType: boolean;
  }

  let {
    oncount,
  }: {
    /** Called with the number on the item, for the tab of the downloader item. */
    oncount?: (count: number) => void;
  } = $props();

  const item = itemData<Answer>('homepage/shelfmark/activity', 'homepageShelfmarkRefresh');

  const downloads = $derived(item.data?.downloads ?? []);
  const requests = $derived(item.data?.requests ?? []);
  const badge = $derived(item.data?.badge ?? 0);
  const showType = $derived(item.data?.showType !== false);

  /** The color of the bar of a download: red for an error, green when it is complete. */
  function barTone(download: Download): 'error' | 'success' | 'info' {
    if (download.state === 'error') return 'error';
    if (download.state === 'complete') return 'success';
    return 'info';
  }

  /** The color of the label of a request: red when rejected, yellow while it waits. */
  function requestTone(request: Request): 'error' | 'warning' | 'success' {
    if (request.status === 'rejected') return 'error';
    if (request.status === 'pending') return 'warning';
    return 'success';
  }

  /** A status of Shelfmark in words: `pending` becomes "Pending". */
  function words(text: string): string {
    return text.charAt(0).toUpperCase() + text.slice(1);
  }

  $effect(() => {
    oncount?.(badge);
  });
</script>

<DownloaderFrame kind="shelfmark" count={badge} queueLabel="Downloads" historyLabel="Requests">
  {#snippet queuePart()}
    {#if item.error}
      <div role="alert" class="alert alert-error"><span>Shelfmark: {item.error}</span></div>
    {:else if item.data}
      {#if downloads.length === 0}
        <p class="org-queue-empty">Nothing in queue</p>
      {:else}
        <div class="overflow-x-auto">
          <table class="org-queue-table" aria-label="Downloads of Shelfmark">
            <thead>
              <tr>
                <th scope="col">Title</th>
                <th scope="col" class="org-wide">Status</th>
                <th scope="col" class="org-wide">Size</th>
                <th scope="col" class="org-wide">Source</th>
                <th scope="col">Done</th>
              </tr>
            </thead>
            <tbody translate="no">
              {#each downloads as download, index (index)}
                <tr>
                  <td class="org-queue-name">{download.title}</td>
                  <td class="org-wide">{download.status}</td>
                  <td class="org-wide">{download.size}</td>
                  <td class="org-wide">
                    {#if download.source}
                      <span class="org-queue-label">{download.source}</span>
                    {/if}
                  </td>
                  <td class="org-queue-done">
                    <QueueBar
                      percent={download.progress}
                      name={download.title || 'the download'}
                      tone={barTone(download)}
                    />
                  </td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
      {/if}
    {/if}
  {/snippet}
  {#snippet historyPart()}
    {#if item.error}
      <div role="alert" class="alert alert-error"><span>Shelfmark: {item.error}</span></div>
    {:else if requests.length === 0}
      <p class="org-queue-empty">No requests</p>
    {:else}
      <div class="overflow-x-auto">
        <table class="org-queue-table" aria-label="Requests of Shelfmark">
          <thead>
            <tr>
              <th scope="col">Title</th>
              <th scope="col" class="org-wide">Author</th>
              <th scope="col">Status</th>
              {#if showType}
                <th scope="col" class="org-wide">Type</th>
              {/if}
            </tr>
          </thead>
          <tbody translate="no">
            {#each requests as request, index (index)}
              <tr>
                <td class="org-queue-name">{request.title}</td>
                <td class="org-wide">{request.author}</td>
                <td>
                  <span class="org-queue-label org-queue-toned org-tone-{requestTone(request)}">
                    {words(request.status)}
                  </span>
                </td>
                {#if showType}
                  <td class="org-wide">{words(request.type ?? '')}</td>
                {/if}
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    {/if}
  {/snippet}
</DownloaderFrame>
