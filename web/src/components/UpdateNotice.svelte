<script lang="ts">
  // The notice for Admins and Co-Admins that a new version of Organizr is out. The
  // server finds it with its version check. The person updates by pulling the new image
  // of the container.
  import type { UpdateStatus } from '../lib/types';

  let { update }: { update: UpdateStatus | null | undefined } = $props();

  /** Where the browser keeps the version whose notice the person closed. */
  const CLOSED_KEY = 'organizr.updateClosed';

  function readClosed(): string | null {
    try {
      return localStorage.getItem(CLOSED_KEY);
    } catch {
      return null;
    }
  }

  // A notice that the person closed stays closed for that version, also after the page
  // loads again. A newer version shows it again (issue #52).
  let closed = $state(readClosed());

  function close(version: string) {
    closed = version;
    try {
      localStorage.setItem(CLOSED_KEY, version);
    } catch {
      // Without storage the notice stays closed until the page loads again.
    }
  }
</script>

{#if update?.updateAvailable && update.latest && closed !== update.latest}
  <div role="status" class="alert alert-info m-4">
    <span>
      Version {update.latest} of Organizr is out. This install runs version {update.current}. To
      update, pull the new image of the container.
      {#if update.releaseUrl?.startsWith('https://')}
        <a class="link" href={update.releaseUrl} target="_blank" rel="noopener noreferrer">
          What is new
        </a>
      {/if}
    </span>
    <button
      type="button"
      class="btn btn-ghost btn-xs"
      aria-label="Close the notice about the new version"
      onclick={() => update.latest && close(update.latest)}
    >
      Close
    </button>
  </div>
{/if}
