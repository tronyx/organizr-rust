<script lang="ts">
  // A dialog on top of the page. It is open as long as it is part of the page. The ×
  // in its corner closes it, as in PHP, and so does the Escape key. A wide dialog takes
  // ten of the twelve columns of a wide screen, as the settings of a plugin do in PHP.
  // A settings form in it with unsaved changes keeps it open at the first try to close it.
  import type { Snippet } from 'svelte';

  import { unsaved } from '../lib/unsaved.svelte';

  let {
    title,
    onclose,
    children,
    wide = false,
    hideTitle = false,
  }: {
    title: string;
    /** Called when the user closes the dialog, for example with the Escape key. */
    onclose: () => void;
    children: Snippet;
    /** Whether the dialog takes most of the width of the screen. */
    wide?: boolean;
    /**
     * Whether the title is for screen readers only, because the content shows it
     * already, as the settings form of a homepage item does.
     */
    hideTitle?: boolean;
  } = $props();

  const titleId = $props.id();
  let dialog = $state<HTMLDialogElement>();

  $effect(() => {
    const element = dialog;
    if (!element) {
      return;
    }
    // A parent can still move the dialog to another place of the page. A dialog that is
    // moved after it opened is no longer on top of the page, so opening waits for that.
    queueMicrotask(() => {
      if (element.isConnected && !element.open) {
        element.showModal();
      }
    });
  });
</script>

<dialog
  class="modal"
  bind:this={dialog}
  {onclose}
  oncancel={(event) => {
    if (dialog && !unsaved.mayLeave(dialog)) {
      event.preventDefault();
    }
  }}
  aria-labelledby={titleId}
>
  <div class={['modal-box', wide ? 'max-w-none md:w-10/12' : 'max-w-2xl']}>
    <button
      type="button"
      class="btn btn-sm btn-circle btn-ghost absolute top-2 right-2"
      aria-label="Close the window"
      onclick={() => {
        if (dialog && unsaved.mayLeave(dialog)) {
          dialog.close();
        }
      }}
    >
      <span class="text-xl leading-none" aria-hidden="true">×</span>
    </button>
    <h2 id={titleId} class={hideTitle ? 'sr-only' : 'pr-8 text-lg font-bold'}>{title}</h2>
    {@render children()}
  </div>
</dialog>
