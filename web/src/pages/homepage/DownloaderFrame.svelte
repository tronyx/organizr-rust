<script lang="ts">
  // The frame of a downloader item, as PHP Organizr builds it: a header with the picture
  // of the downloader and the button that pauses or resumes all of it, and at the right
  // the tabs QUEUE and HISTORY, or a REFRESH button when there is no history. In the
  // combined item the tab of the downloader shows its picture, so the header has only
  // the tabs, and only when there is a history.
  import { getContext, type Snippet } from 'svelte';

  import { COMBINED, DOWNLOADERS, type DownloaderKind } from '../../lib/queue';

  let {
    kind,
    count,
    paused = null,
    busy = false,
    onpause,
    onrefresh,
    queuePart,
    historyPart,
    queueLabel = 'Queue',
    historyLabel = 'History',
  }: {
    kind: DownloaderKind;
    /** The number of entries in the queue, for assistive tools. */
    count: number;
    /** Whether all of the downloader is paused, or `null` when there is no button for it. */
    paused?: boolean | null;
    busy?: boolean;
    /** Pauses all of the downloader, or resumes it. */
    onpause?: () => void;
    /** Loads the queue again. */
    onrefresh?: () => void;
    queuePart: Snippet;
    historyPart?: Snippet;
    /** The names of the two tabs, when they are not Queue and History. */
    queueLabel?: string;
    historyLabel?: string;
  } = $props();

  // svelte-ignore state_referenced_locally
  const about = DOWNLOADERS[kind];
  const combined = getContext<boolean | undefined>(COMBINED) === true;
  // svelte-ignore state_referenced_locally
  const id = `queue-tabs-${kind}`;

  let shown = $state<'queue' | 'history'>('queue');
  const pausable = $derived(paused !== null && onpause !== undefined);
</script>

{#if !combined || historyPart}
  <div class="org-downloader-head" class:org-combined-head={combined}>
    {#if !combined}
      <h2 class="org-downloader-title">
        <img src={about.picture} alt="" class:org-downloader-paused={paused === true} />
        <span class="sr-only">Downloads of {about.name}: {count}</span>
      </h2>
    {/if}
    {#if pausable}
      <button
        type="button"
        class="org-queue-pause"
        disabled={busy}
        aria-label={paused ? `Resume all of ${about.name}` : `Pause all of ${about.name}`}
        onclick={onpause}
      >
        <i class="oi oi-fontawesome {paused ? 'fa-play' : 'fa-pause'}" aria-hidden="true"></i>
      </button>
    {/if}
    <div class="org-queue-tabs">
      {#if historyPart}
        <div
          role="tablist"
          aria-label="{queueLabel} and {historyLabel.toLowerCase()} of {about.name}"
        >
          <button
            type="button"
            role="tab"
            id="{id}-queue"
            aria-selected={shown === 'queue'}
            aria-controls="{id}-queue-panel"
            onclick={() => (shown = 'queue')}
          >
            <span class="md:hidden">
              <i class="oi oi-themify ti-download" aria-hidden="true"></i>
            </span>
            <span class="max-md:sr-only">{queueLabel}</span>
          </button>
          <button
            type="button"
            role="tab"
            id="{id}-history"
            aria-selected={shown === 'history'}
            aria-controls="{id}-history-panel"
            onclick={() => (shown = 'history')}
          >
            <span class="md:hidden"><i class="oi oi-themify ti-time" aria-hidden="true"></i></span>
            <span class="max-md:sr-only">{historyLabel}</span>
          </button>
        </div>
      {:else if onrefresh}
        <button
          type="button"
          class="org-queue-refresh"
          aria-label="Refresh {about.name}"
          onclick={onrefresh}
        >
          <span class="md:hidden"><i class="oi oi-themify ti-reload" aria-hidden="true"></i></span>
          <span class="max-md:sr-only">Refresh</span>
        </button>
      {/if}
    </div>
  </div>
{/if}
{#if historyPart}
  <div
    role="tabpanel"
    id="{id}-queue-panel"
    aria-labelledby="{id}-queue"
    hidden={shown !== 'queue'}
  >
    {@render queuePart()}
  </div>
  <div
    role="tabpanel"
    id="{id}-history-panel"
    aria-labelledby="{id}-history"
    hidden={shown !== 'history'}
  >
    {@render historyPart()}
  </div>
{:else}
  {@render queuePart()}
{/if}
