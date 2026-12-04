<script lang="ts">
  // The table of all categories, with the ways to add, change, order and delete them.
  import Picture from '../../components/Picture.svelte';
  import { api } from '../../lib/api';
  import { inMenuOrder, placesAfterDrop, placesAfterMove } from '../../lib/editor';
  import { ROW_ID, RowDrag } from '../../lib/rowDrag.svelte';
  import type { Category, EditorData } from '../../lib/types';
  import CategoryDialog from './CategoryDialog.svelte';

  let {
    data,
    change,
  }: {
    data: EditorData;
    /** Runs a change on the server and loads the data again. Returns the failure, or `null`. */
    change: (request: () => Promise<unknown>, done: string) => Promise<string | null>;
  } = $props();

  const categories = $derived(inMenuOrder(data.categories));

  /** The drag of a row by its grip (issue #14). */
  const drag = new RowDrag(() => drop());
  /** The rows as the table shows them: in the new order while one is dragged. */
  const rows = $derived(drag.shown(categories));

  // The dialog: closed, open for a new category, or open for one that is changed.
  let dialog = $state<{ category: Category | null } | null>(null);
  let error = $state<string | null>(null);

  function tabCount(category: Category): number {
    return data.tabs.filter((tab) => tab.category_id === category.category_id).length;
  }

  async function run(request: () => Promise<unknown>, done: string) {
    error = await change(request, done);
  }

  async function save(fields: Record<string, unknown>): Promise<string | null> {
    const category = dialog?.category;
    const failure = await change(
      () =>
        category
          ? api('PUT', `categories/${category.id}`, fields)
          : api('POST', 'categories', fields),
      category ? 'The category is changed.' : 'The category is added.',
    );
    if (failure === null) {
      dialog = null;
    }
    return failure;
  }

  function move(index: number, step: -1 | 1) {
    const places = placesAfterMove(categories, index, step);
    if (places) {
      void run(() => api('PUT', 'categories', places), 'The order is changed.');
    }
  }

  /** Moves a row one place with the Up and Down keys on its grip, as a drag of one place. */
  function moveByKey(event: KeyboardEvent, index: number) {
    const step = event.key === 'ArrowUp' ? -1 : event.key === 'ArrowDown' ? 1 : 0;
    if (step !== 0) {
      event.preventDefault();
      move(index, step);
    }
  }

  /** Saves the order at the drop of a dragged row, as the keys on its grip do. */
  function drop() {
    const dropped = drag.end(categories);
    const places = dropped && placesAfterDrop(categories, dropped.from, dropped.to);
    if (places) {
      void run(() => api('PUT', 'categories', places), 'The order is changed.');
    }
  }

  function remove(category: Category) {
    if (confirm(`Delete the category ${category.category}?`)) {
      void run(() => api('DELETE', `categories/${category.id}`), 'The category is deleted.');
    }
  }
</script>

{#if error}
  <div role="alert" class="alert alert-error mb-4">
    <span>{error}</span>
  </div>
{/if}

{#snippet grip(id: number, name: string, index: number)}
  <!-- Dragged with the mouse or a touch; from the keyboard, Up and Down move the row. -->
  <button
    type="button"
    class="org-row-grip"
    aria-label={`Move ${name}`}
    aria-keyshortcuts="ArrowUp ArrowDown"
    title={`Drag ${name} to another place, or use the Up and Down keys`}
    onpointerdown={(event) => drag.start(event, id)}
    onkeydown={(event) => moveByKey(event, index)}
  >
    <i class="oi-simpleline icon-options-vertical" aria-hidden="true"></i>
  </button>
{/snippet}

<section class="org-panel" aria-labelledby="category-editor-title">
  <div class="org-panel-heading">
    <h2 id="category-editor-title">Category Editor</h2>
    <button
      class="org-round-button org-round-info org-round-small"
      aria-label="Add a category"
      title="Add a category"
      onclick={() => (dialog = { category: null })}
    >
      <i class="oi-themify ti-plus" aria-hidden="true"></i>
    </button>
  </div>
  <div class="overflow-x-auto">
    <table class="org-table">
      <thead>
        <tr>
          <th scope="col"><span class="sr-only">Order</span></th>
          <th scope="col" class="text-center">#</th>
          <th scope="col">Name</th>
          <th scope="col" class="text-center">Tabs</th>
          <th scope="col" class="text-center">Default</th>
          <th scope="col" class="text-center">Edit</th>
          <th scope="col" class="text-center">Delete</th>
        </tr>
      </thead>
      <tbody>
        {#each rows as category, index (category.id)}
          <tr {...{ [ROW_ID]: category.id }} class:org-row-dragged={drag.dragged === category.id}>
            <td class="org-row-grip-cell">
              {@render grip(category.id, category.category, index)}
            </td>
            <td class="org-table-picture text-center">
              <Picture image={category.image} name={category.category} editor />
            </td>
            <th scope="row" translate="no">{category.category}</th>
            <td class="text-center">{tabCount(category)}</td>
            <td class="text-center">
              <button
                class="org-round-button {category.default === 1
                  ? 'org-round-info'
                  : 'org-round-warning'}"
                aria-label={`Put new tabs into ${category.category}`}
                aria-pressed={category.default === 1}
                disabled={category.default === 1}
                onclick={() =>
                  run(
                    () => api('PUT', `categories/${category.id}`, { default: 1 }),
                    'The category is changed.',
                  )}
              >
                <i
                  class="oi-simpleline {category.default === 1
                    ? 'icon-user-following'
                    : 'icon-user-follow'}"
                  aria-hidden="true"
                ></i>
              </button>
            </td>
            <td class="text-center">
              <button
                class="org-round-button org-round-info"
                onclick={() => (dialog = { category })}
              >
                <i class="oi-themify ti-pencil-alt" aria-hidden="true"></i>
                <span class="sr-only">Change {category.category}</span>
              </button>
            </td>
            <td class="text-center">
              <button class="org-round-button org-round-danger" onclick={() => remove(category)}>
                <i class="oi-themify ti-trash" aria-hidden="true"></i>
                <span class="sr-only">Delete {category.category}</span>
              </button>
            </td>
          </tr>
        {:else}
          <tr><td colspan="7">There is no category yet.</td></tr>
        {/each}
      </tbody>
    </table>
  </div>
</section>

{#if dialog}
  {#key dialog.category?.id}
    <CategoryDialog category={dialog.category} onsave={save} onclose={() => (dialog = null)} />
  {/key}
{/if}
