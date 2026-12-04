<script lang="ts">
  // The downloader item of PHP Organizr: the downloaders whose "combine" switch is on
  // share one box. Each has a tab with its picture and the number of its entries.
  import { setContext } from 'svelte';

  import { COMBINED, DOWNLOADERS, type DownloaderKind, isDownloader } from '../../lib/queue';
  import ArrQueue from './ArrQueue.svelte';
  import Deluge from './Deluge.svelte';
  import Jdownloader from './Jdownloader.svelte';
  import Nzbget from './Nzbget.svelte';
  import Qbittorrent from './Qbittorrent.svelte';
  import Rtorrent from './Rtorrent.svelte';
  import Sabnzbd from './Sabnzbd.svelte';
  import Shelfmark from './Shelfmark.svelte';
  import Transmission from './Transmission.svelte';
  import Utorrent from './Utorrent.svelte';

  let { members }: { members: string[] } = $props();

  const shown = $derived(members.filter(isDownloader));
  setContext(COMBINED, true);
  let picked = $state<DownloaderKind | null>(null);
  const open = $derived(picked !== null && shown.includes(picked) ? picked : shown[0]);
  let counts = $state<Record<string, number>>({});
</script>

<div class="org-combined">
  <div class="org-tabs" role="tablist" aria-label="Downloaders">
    {#each shown as member (member)}
      {@const about = DOWNLOADERS[member]}
      <button
        type="button"
        role="tab"
        id="downloader-tab-{member}"
        aria-selected={member === open}
        aria-controls="downloader-{member}"
        aria-label="{about.name}: {counts[member] ?? 0}"
        onclick={() => (picked = member)}
      >
        <img src={about.picture} alt="" />
        <span class="org-tab-count">{counts[member] ?? 0}</span>
      </button>
    {/each}
  </div>
  <!-- Every downloader stays loaded, so each tab shows its number. -->
  {#each shown as member (member)}
    <div
      class="org-tab-panel"
      role="tabpanel"
      id="downloader-{member}"
      aria-labelledby="downloader-tab-{member}"
      hidden={member !== open}
    >
      {#if member === 'sabnzbd'}
        <Sabnzbd oncount={(count) => (counts[member] = count)} />
      {:else if member === 'nzbget'}
        <Nzbget oncount={(count) => (counts[member] = count)} />
      {:else if member === 'transmission'}
        <Transmission oncount={(count) => (counts[member] = count)} />
      {:else if member === 'qbittorrent'}
        <Qbittorrent oncount={(count) => (counts[member] = count)} />
      {:else if member === 'deluge'}
        <Deluge oncount={(count) => (counts[member] = count)} />
      {:else if member === 'rtorrent'}
        <Rtorrent oncount={(count) => (counts[member] = count)} />
      {:else if member === 'utorrent'}
        <Utorrent oncount={(count) => (counts[member] = count)} />
      {:else if member === 'jdownloader'}
        <Jdownloader oncount={(count) => (counts[member] = count)} />
      {:else if member === 'shelfmark'}
        <Shelfmark oncount={(count) => (counts[member] = count)} />
      {:else if member === 'sonarrqueue'}
        <ArrQueue application="sonarr" oncount={(count) => (counts[member] = count)} />
      {:else if member === 'radarrqueue'}
        <ArrQueue application="radarr" oncount={(count) => (counts[member] = count)} />
      {/if}
    </div>
  {/each}
</div>
