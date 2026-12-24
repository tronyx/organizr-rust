<script lang="ts">
  // The films that Radarr recommends: a row of posters. A poster opens the details of
  // its film. Who may act can add a film to Radarr, or exclude it from the recommendations.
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
  }

  const PATH = 'homepage/radarr/recommendations';
  /** Where the server keeps the posters. No poster loads from another place. */
  const PICTURE_CACHE = 'data/cache/';

  const item = itemData<Answer>(PATH, 'homepageRadarrRecommendationsRefresh');

  /** The films that were added or excluded here, by their id at TMDB. */
  let gone = $state<number[]>([]);
  /** The films whose poster did not load. */
  let noPoster = $state<number[]>([]);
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

  /** The poster of a film, or nothing for a film that shows as a plain card. */
  function posterOf(movie: Movie): string | null {
    const poster = movie.poster ?? '';
    return poster.startsWith(PICTURE_CACHE) && !noPoster.includes(movie.tmdbId) ? poster : null;
  }

  function show(movie: Movie) {
    open = movie;
    asking = false;
    error = null;
  }

  /**
   * Adds a film to Radarr or excludes it. The film then leaves the row. The person can open
   * another film before the answer comes: the answer changes only what is about its own film.
   */
  async function act(movie: Movie, action: 'add' | 'exclude') {
    busy = true;
    error = null;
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
  <PosterRow title="Recommendations" label="Radarr recommendations">
    {#each shown as movie (movie.tmdbId)}
      {@const picture = posterOf(movie)}
      <li class="org-poster org-recommendation">
        <button type="button" title={movie.title} onclick={() => show(movie)}>
          {#if picture}
            <img
              src={picture}
              alt=""
              loading="lazy"
              onerror={() => (noPoster = [...noPoster, movie.tmdbId])}
            />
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
  <Dialog title={movie.title} onclose={() => (open = null)}>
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
        <button type="button" class="btn btn-sm btn-primary" onclick={() => (open = null)}>
          Close
        </button>
      {/if}
    </div>
  </Dialog>
{/if}
