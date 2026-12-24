<script lang="ts">
  // The films that Radarr recommends: a row of posters. A poster opens the details of
  // its film. Who may act can add a film to Radarr, or exclude it from the recommendations.
  import { onDestroy, untrack } from 'svelte';

  import Dialog from '../../components/Dialog.svelte';
  import { api, failureText } from '../../lib/api';
  import { itemData } from '../../lib/itemData.svelte';
  import PosterRow from './PosterRow.svelte';

  interface Movie {
    tmdbId: number;
    title: string;
    year: number;
    /** In minutes, or 0 when Radarr does not know it. */
    runtime: number;
    /** From 0 to 10, or 0 when Radarr does not know it. */
    rating: number;
    genres: string[];
    overview: string;
    /** The address of the poster in the picture cache of the server. */
    poster: string | null;
  }

  interface Answer {
    movies: Movie[];
    /** Whether the person may add and exclude films. */
    canAct: boolean;
    /** The header of the row, as the Admin set it. */
    title?: string;
  }

  const PATH = 'homepage/radarr/recommendations';
  /** Where the server keeps the posters. No poster loads from another place. */
  const PICTURE_CACHE = 'data/cache/';
  /**
   * The server answers with the address of a poster at once, and fetches the poster
   * after that. A poster that does not load is asked for again after this time, in
   * milliseconds.
   */
  const POSTER_WAIT = 4000;
  /** How often a poster that does not load is asked for again. */
  const POSTER_RETRIES = 2;

  const item = itemData<Answer>(PATH, 'homepageRadarrRecommendationsRefresh');

  /**
   * The films that were added or excluded here, by their id at TMDB. They stay out of
   * the row until the server sends the list again.
   */
  let gone = $state<number[]>([]);
  /** The films whose poster did not load. They show as a plain card for now. */
  let noPoster = $state<number[]>([]);
  /** How often the poster of a film was asked for again, by the id of the film. */
  let retries = $state<Record<number, number>>({});
  /** The timers that ask for a poster again. */
  let waiting: ReturnType<typeof setTimeout>[] = [];
  let open = $state<Movie | null>(null);
  /** Whether the details ask if the film is to be added. */
  let asking = $state(false);
  let busy = $state(false);
  /** Why the last action failed, and the film it was about. */
  let error = $state<{ movie: Movie; text: string } | null>(null);
  let done = $state<string | null>(null);

  const canAct = $derived(item.data?.canAct === true);
  /** A failure shows in the details only while they show the film it is about. */
  const errorInDetails = $derived(
    error !== null && open?.tmdbId === error.movie.tmdbId ? error.text : null,
  );
  const shown = $derived((item.data?.movies ?? []).filter((movie) => !gone.includes(movie.tmdbId)));

  function stopWaiting() {
    waiting.forEach(clearTimeout);
    waiting = [];
  }

  // A new list from the server starts again: it says which films there are, and each
  // poster gets its tries again.
  $effect(() => {
    void item.data;
    untrack(() => {
      stopWaiting();
      gone = [];
      noPoster = [];
      retries = {};
    });
  });

  onDestroy(stopWaiting);

  /**
   * The poster of a film, or nothing for a film that shows as a plain card. A poster
   * that is asked for again has another query, so the browser asks the server again.
   * The server does not read the query.
   */
  function posterOf(movie: Movie): string | null {
    const poster = movie.poster ?? '';
    if (!poster.startsWith(PICTURE_CACHE) || noPoster.includes(movie.tmdbId)) {
      return null;
    }
    const tries = retries[movie.tmdbId] ?? 0;
    return tries > 0 ? `${poster}?try=${tries}` : poster;
  }

  /**
   * A poster did not load: the film shows as a plain card. The poster is asked for again
   * after a moment, at most `POSTER_RETRIES` times, because the server can still be
   * fetching it.
   */
  function posterFailed(tmdbId: number) {
    if (noPoster.includes(tmdbId)) {
      return;
    }
    noPoster = [...noPoster, tmdbId];
    const tries = retries[tmdbId] ?? 0;
    if (tries >= POSTER_RETRIES) {
      return;
    }
    waiting.push(
      setTimeout(() => {
        retries = { ...retries, [tmdbId]: tries + 1 };
        noPoster = noPoster.filter((id) => id !== tmdbId);
      }, POSTER_WAIT),
    );
  }

  function show(movie: Movie) {
    open = movie;
    asking = false;
    error = null;
  }

  /** Closes the details. A failure that they showed goes with them. */
  function close() {
    if (errorInDetails !== null) {
      error = null;
    }
    open = null;
  }

  /**
   * Adds a film to Radarr or excludes it. The film then leaves the row. The person can open
   * another film before the answer comes: the answer changes only what is about its own film.
   */
  async function act(movie: Movie, action: 'add' | 'exclude') {
    busy = true;
    error = null;
    done = null;
    try {
      done = (await api('POST', `${PATH}/${movie.tmdbId}/${action}`)).message;
      gone = [...gone, movie.tmdbId];
      if (open?.tmdbId === movie.tmdbId) {
        open = null;
      }
    } catch (failure) {
      error = { movie, text: failureText(failure) };
    } finally {
      busy = false;
    }
  }
</script>

{#if item.error}
  <div role="alert" class="alert alert-error"><span>Radarr: {item.error}</span></div>
{:else if item.data}
  <p role="status" class="text-success text-sm">{done ?? ''}</p>
  {#if error && !errorInDetails}
    <div role="alert" class="alert alert-error my-2">
      <span>{error.movie.title}: {error.text}</span>
    </div>
  {/if}
  <PosterRow title={item.data.title || 'Recommendations'} label="Radarr recommendations">
    {#each shown as movie (movie.tmdbId)}
      {@const picture = posterOf(movie)}
      <li class="org-poster org-recommendation">
        <button type="button" title={movie.title} onclick={() => show(movie)}>
          {#if picture}
            <img src={picture} alt="" loading="lazy" onerror={() => posterFailed(movie.tmdbId)} />
            <span class="sr-only">{movie.title}</span>
          {:else}
            <span class="org-recommendation-card">{movie.title}</span>
          {/if}
        </button>
        <p class="org-recommendation-name">
          {movie.title}
          {#if movie.year > 0}
            <span>{movie.year}</span>
          {/if}
        </p>
        {#if canAct}
          <button
            type="button"
            class="org-recommendation-exclude"
            aria-label="Exclude {movie.title}"
            title="Exclude"
            disabled={busy}
            onclick={() => act(movie, 'exclude')}
          >
            <span aria-hidden="true">×</span>
          </button>
        {/if}
      </li>
    {/each}
  </PosterRow>
  {#if shown.length === 0}
    <p class="text-sm">There are no recommendations to show.</p>
  {/if}
{/if}

{#if open}
  {@const movie = open}
  <Dialog title={movie.title} onclose={close}>
    <p class="my-2 flex flex-wrap gap-1">
      {#if movie.year > 0}
        <span class="badge badge-outline">{movie.year}</span>
      {/if}
      {#if movie.runtime > 0}
        <span class="badge badge-outline">{movie.runtime} min</span>
      {/if}
      {#if movie.rating > 0}
        <span class="badge badge-outline">
          <span class="sr-only">Rating</span>
          {movie.rating.toFixed(1)}
        </span>
      {/if}
    </p>
    {#if movie.genres.length > 0}
      <p class="text-sm opacity-70">{movie.genres.join(', ')}</p>
    {/if}
    {#if movie.overview}
      <p class="mt-2 text-sm">{movie.overview}</p>
    {/if}
    {#if errorInDetails}
      <div role="alert" class="alert alert-error mt-2"><span>{errorInDetails}</span></div>
    {/if}
    {#if asking}
      <p class="mt-4 font-bold">
        Add {movie.title}{movie.year > 0 ? ` (${movie.year})` : ''} to Radarr?
      </p>
    {/if}
    <div class="modal-action flex-wrap">
      {#if asking}
        <button
          type="button"
          class="btn btn-sm btn-primary"
          disabled={busy}
          onclick={() => act(movie, 'add')}
        >
          Add
        </button>
        <button type="button" class="btn btn-sm" disabled={busy} onclick={() => (asking = false)}>
          Cancel
        </button>
      {:else}
        {#if canAct}
          <button type="button" class="btn btn-sm" disabled={busy} onclick={() => (asking = true)}>
            Add to Radarr
          </button>
          <button
            type="button"
            class="btn btn-sm"
            disabled={busy}
            onclick={() => act(movie, 'exclude')}
          >
            Exclude
          </button>
        {/if}
        <button type="button" class="btn btn-sm btn-primary" onclick={close}> Close </button>
      {/if}
    </div>
  </Dialog>
{/if}
