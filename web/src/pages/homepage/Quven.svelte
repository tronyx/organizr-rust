<script lang="ts">
  // The Quven item: what plays now on a Quven server and the numbers of its libraries, each
  // when its switch is on. PHP Organizr has no such item (D-228). Quven's API names no way
  // to load its posters, so a stream shows an icon of its kind.
  import { onMount } from 'svelte';

  import { api, failureText } from '../../lib/api';
  import { refreshTime } from '../../lib/itemData.svelte';
  import {
    bitrateText,
    deviceText,
    isPartError,
    isTranscoded,
    kindIcon,
    methodText,
    nextLoadIn,
    type QuvenAnswer,
    statisticTiles,
    streamTitle,
    timeText,
  } from '../../lib/quven';
  import { session } from '../../lib/session.svelte';

  let data = $state<QuvenAnswer | null>(null);
  let error = $state<string | null>(null);

  // Each load waits for the one before, and never comes sooner than Quven asks: a key may
  // make only 120 requests a minute.
  onMount(() => {
    const every = refreshTime(session.launch?.settings.homepage.refresh, 'homepageQuvenRefresh');
    let timer: ReturnType<typeof setTimeout> | undefined;
    let stopped = false;
    async function load() {
      try {
        data = (await api<QuvenAnswer>('GET', 'homepage/quven/data')).data;
        error = null;
      } catch (failure) {
        error = failureText(failure);
      }
      if (!stopped) {
        timer = setTimeout(() => void load(), nextLoadIn(every, data));
      }
    }
    void load();
    return () => {
      stopped = true;
      clearTimeout(timer);
    };
  });

  const name = $derived(data?.server.name || 'Quven');
  const streams = $derived(data?.streams ?? null);
  const statistics = $derived(data?.statistics ?? null);
  const total = $derived(
    streams && !isPartError(streams) ? bitrateText(streams.totalBitrateKbps) : '',
  );
</script>

{#if error}
  <div role="alert" class="alert alert-error"><span>Quven: {error}</span></div>
{:else if data}
  <div class="mb-2 flex flex-wrap items-center gap-2">
    <h2 class="org-item-title min-w-0 flex-1">
      {name}<span aria-hidden="true">:</span>
      {#if streams && !isPartError(streams)}
        <span class="org-count" title="Streams">{data.badge}</span>
        <span class="sr-only">{data.badge === 1 ? 'stream' : 'streams'}</span>
        {#if total}
          <span class="org-count" title="Total bit rate">{total}</span>
        {/if}
      {/if}
    </h2>
    {#if data.server.version}
      <span class="text-sm opacity-70">Quven {data.server.version}</span>
    {/if}
    {#if data.link}
      <a
        class="btn btn-ghost btn-xs"
        href={data.link}
        target="_blank"
        rel="noopener noreferrer"
        aria-label="Open {name} in Quven"
        title="Open {name}"
      >
        <i class="oi oi-materialize mdi-open-in-new" aria-hidden="true"></i>
      </a>
    {/if}
  </div>

  {#if streams}
    <section class="mb-3" aria-label="Now Playing">
      <h3 class="mb-1 text-sm opacity-70">Now Playing</h3>
      {#if isPartError(streams)}
        <p role="alert" class="text-error text-sm">{streams.error}</p>
      {:else if streams.items.length === 0}
        <p class="text-sm opacity-70">Nothing is playing</p>
      {:else}
        <ul class="org-cards" aria-label="Now Playing on {name}">
          {#each streams.items as stream, index (index)}
            {@const method = methodText(stream)}
            {@const device = deviceText(stream)}
            {@const rate = bitrateText(stream.bitrateKbps)}
            <li class="org-stream">
              <div class="flex items-center gap-2.5 p-2.5">
                <span class="org-stream-kind" aria-hidden="true">
                  <i class="oi oi-materialize {kindIcon(stream)}"></i>
                </span>
                <div class="min-w-0 flex-1">
                  <p class="truncate font-medium" title={streamTitle(stream)}>
                    {streamTitle(stream)}
                  </p>
                  {#if stream.viewer || device}
                    <p class="truncate text-xs opacity-80">
                      {#if stream.viewer}
                        <i class="oi oi-materialize mdi-account" aria-hidden="true"></i>
                        {stream.viewer}
                      {/if}
                      {#if stream.viewer && device}<span aria-hidden="true"> · </span>{/if}
                      {#if device}{device}{/if}
                    </p>
                  {/if}
                  <p class="flex flex-wrap items-center gap-1.5 text-xs">
                    {#if method}
                      <span
                        class="badge badge-sm {isTranscoded(stream)
                          ? 'badge-warning'
                          : 'badge-success'}"
                      >
                        {method}
                      </span>
                    {/if}
                    {#if rate}<span>{rate}</span>{/if}
                    {#if stream.durationSeconds}
                      <span class="opacity-70">
                        {timeText(stream.positionSeconds)} / {timeText(stream.durationSeconds)}
                      </span>
                    {/if}
                  </p>
                </div>
              </div>
              {#if stream.progress !== null}
                <progress
                  class="org-stream-progress"
                  value={stream.progress}
                  max="100"
                  aria-label="{stream.progress} percent watched"
                ></progress>
              {/if}
            </li>
          {/each}
        </ul>
      {/if}
    </section>
  {/if}

  {#if statistics}
    <section class="mb-3" aria-label="Library Statistics">
      <h3 class="mb-1 text-sm opacity-70">Library Statistics</h3>
      {#if isPartError(statistics)}
        <p role="alert" class="text-error text-sm">{statistics.error}</p>
      {:else}
        <div class="grid grid-cols-2 gap-2.5 sm:grid-cols-3 lg:grid-cols-5">
          {#each statisticTiles(statistics) as tile (tile.label)}
            <div class="org-tile bg-[#2d2c2c] p-4 text-white shadow-sm">
              <p class="truncate text-sm opacity-70">
                <i class="oi oi-materialize {tile.icon}" aria-hidden="true"></i>
                {tile.label}
              </p>
              <p class="truncate text-2xl font-bold" translate="no">{tile.value}</p>
            </div>
          {/each}
        </div>
      {/if}
    </section>
  {/if}
{/if}
