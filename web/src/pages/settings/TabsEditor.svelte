<script lang="ts">
  // The table of all tabs, with the ways to add, change, order and delete them.
  import Dialog from '../../components/Dialog.svelte';
  import Picture from '../../components/Picture.svelte';
  import { api, failureText } from '../../lib/api';
  import {
    asSwitch,
    homepageItemOfTab,
    inMenuOrder,
    placesAfterDrop,
    placesAfterMove,
  } from '../../lib/editor';
  import { ROW_ID, RowDrag } from '../../lib/rowDrag.svelte';
  import type { EditorData, Tab } from '../../lib/types';
  import { HOMEPAGE_ITEMS } from '../../settings/forms';
  import type { HomepageItemForm } from '../../settings/model';
  import SettingsForm from '../../settings/SettingsForm.svelte';
  import TabDialog from './TabDialog.svelte';

  let {
    data,
    change,
    ondone = () => {},
  }: {
    data: EditorData;
    /** Runs a change on the server and loads the data again. Returns the failure, or `null`. */
    change: (request: () => Promise<unknown>, done: string) => Promise<string | null>;
    /** Called with a sentence about what the form of a homepage item saved. */
    ondone?: (message: string) => void;
  } = $props();

  /** The kinds of tab, with the names that the Tab Editor of PHP gives them. */
  const KINDS = ['Organizr', 'iFrame', 'New Window'] as const;

  /** The switches of a tab that the table changes at once, with the column of PHP. */
  const SWITCHES = [
    ['enabled', 'Active'],
    ['splash', 'Splash'],
    ['ping', 'Ping'],
    ['preload', 'Preload'],
    ['add_to_admin', 'Add to Admin'],
  ] as const;

  const tabs = $derived(inMenuOrder(data.tabs));

  /** The drag of a row by its grip (issue #14). */
  const drag = new RowDrag(() => drop());
  /** The rows as the table shows them: in the new order while one is dragged. */
  const rows = $derived(drag.shown(tabs));

  // The dialog: closed, open for a new tab, or open for a tab that is changed.
  let dialog = $state<{ tab: Tab | null } | null>(null);
  let error = $state<string | null>(null);

  const categories = $derived(inMenuOrder(data.categories));

  /** The homepage item that a tab belongs to, as the Tab Editor of PHP finds it. */
  function itemOf(tab: Tab): HomepageItemForm | undefined {
    const id = homepageItemOfTab(tab);
    return HOMEPAGE_ITEMS.find((item) => item.id === id);
  }

  /** The homepage item whose form is open, as PHP's `editHomepageItem()`. */
  let item = $state<HomepageItemForm | null>(null);

  /** Changes one field of a tab at once, as the Tab Editor of PHP does. */
  function set(tab: Tab, fields: Record<string, unknown>) {
    void run(() => api('PUT', `tabs/${tab.id}`, fields), 'The tab is changed.');
  }

  /** The label of a switch for a person who cannot see the column. */
  function switchLabel(key: string, name: string): string {
    switch (key) {
      case 'enabled':
        return `Show ${name} in the menu`;
      case 'splash':
        return `Show ${name} on the splash page`;
      case 'ping':
        return `Ping ${name}`;
      case 'preload':
        return `Preload ${name}`;
      default:
        return `Add ${name} to the menu of the Admin`;
    }
  }

  async function run(request: () => Promise<unknown>, done: string) {
    error = await change(request, done);
  }

  async function edit(tab: Tab) {
    // The list holds the addresses with their placeholders filled in. The form needs
    // them as they are stored.
    try {
      dialog = { tab: (await api<Tab>('GET', `tabs/${tab.id}`)).data };
      error = null;
    } catch (failure) {
      error = failureText(failure);
    }
  }

  async function save(fields: Record<string, unknown>): Promise<string | null> {
    const tab = dialog?.tab;
    const failure = await change(
      () => (tab ? api('PUT', `tabs/${tab.id}`, fields) : api('POST', 'tabs', fields)),
      tab ? 'The tab is changed.' : 'The tab is added.',
    );
    if (failure === null) {
      dialog = null;
    }
    return failure;
  }

  function move(index: number, step: -1 | 1) {
    const places = placesAfterMove(tabs, index, step);
    if (places) {
      void run(() => api('PUT', 'tabs', places), 'The order is changed.');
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
    const dropped = drag.end(tabs);
    const places = dropped && placesAfterDrop(tabs, dropped.from, dropped.to);
    if (places) {
      void run(() => api('PUT', 'tabs', places), 'The order is changed.');
    }
  }

  function remove(tab: Tab) {
    if (confirm(`Delete the tab ${tab.name}?`)) {
      void run(() => api('DELETE', `tabs/${tab.id}`), 'The tab is deleted.');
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

<section class="org-panel" aria-labelledby="tab-editor-title">
  <div class="org-panel-heading">
    <h2 id="tab-editor-title">Tab Editor</h2>
    <button
      class="org-round-button org-round-info org-round-small"
      aria-label="Add a tab"
      title="Add a tab"
      onclick={() => (dialog = { tab: null })}
    >
      <i class="oi-themify ti-plus" aria-hidden="true"></i>
    </button>
  </div>
  <div class="overflow-x-auto">
    <table class="org-table">
      <thead>
        <tr>
          <th scope="col"><span class="sr-only">Order</span></th>
          <th scope="col"><span class="sr-only">Picture</span></th>
          <th scope="col">Name</th>
          <th scope="col">Category</th>
          <th scope="col">Min Group</th>
          <th scope="col">Max Group</th>
          <th scope="col">Type</th>
          <th scope="col" class="text-center">Default</th>
          {#each SWITCHES as [key, label] (key)}
            <th scope="col" class="text-center">{label}</th>
          {/each}
          <th scope="col" class="text-center">Edit</th>
          <th scope="col" class="text-center">Delete</th>
        </tr>
      </thead>
      <tbody>
        {#each rows as tab, index (tab.id)}
          {@const homepage = itemOf(tab)}
          <tr {...{ [ROW_ID]: tab.id }} class:org-row-dragged={drag.dragged === tab.id}>
            <td class="org-row-grip-cell">
              {@render grip(tab.id, tab.name, index)}
            </td>
            <td class="org-table-picture text-center">
              <Picture image={tab.image} name={tab.name} editor />
            </td>
            <!-- The address shows when the pointer is on the name, as in PHP. -->
            <th
              scope="row"
              class="whitespace-nowrap"
              translate="no"
              aria-label={tab.name}
              aria-describedby={tab.url ? `tab-address-${tab.id}` : undefined}
            >
              <span class="org-tab-name">{tab.name}</span>
              {#if tab.url}
                <span id={`tab-address-${tab.id}`} role="tooltip" class="org-tab-address">
                  {tab.url}
                </span>
              {/if}
              {#if homepage}
                <button
                  type="button"
                  class="org-tab-homepage"
                  aria-label={`Settings of the homepage item ${homepage.name}`}
                  title={`Settings of the homepage item ${homepage.name}`}
                  onclick={() => (item = homepage)}
                >
                  <i class="oi-themify ti-home" aria-hidden="true"></i>
                </button>
              {/if}
            </th>
            <td>
              <select
                class="org-table-select"
                aria-label={`Category of ${tab.name}`}
                value={tab.category_id ?? 0}
                onchange={(event) => set(tab, { category_id: Number(event.currentTarget.value) })}
              >
                {#each categories as category (category.id)}
                  <option value={category.category_id} translate="no">{category.category}</option>
                {/each}
              </select>
            </td>
            <td>
              <select
                class="org-table-select"
                aria-label={`Least group that sees ${tab.name}`}
                value={tab.group_id}
                onchange={(event) => set(tab, { group_id: Number(event.currentTarget.value) })}
              >
                {#each data.groups as group (group.id)}
                  <option value={group.group_id} translate="no">{group.group}</option>
                {/each}
              </select>
            </td>
            <td>
              <select
                class="org-table-select"
                aria-label={`Most group that sees ${tab.name}`}
                value={tab.group_id_max}
                onchange={(event) => set(tab, { group_id_max: Number(event.currentTarget.value) })}
              >
                {#each data.groups as group (group.id)}
                  <option value={group.group_id} translate="no">{group.group}</option>
                {/each}
              </select>
            </td>
            <td>
              <select
                class="org-table-select"
                aria-label={`Type of ${tab.name}`}
                value={tab.type}
                onchange={(event) => set(tab, { type: Number(event.currentTarget.value) })}
              >
                {#each KINDS as kind, value (kind)}
                  <option {value}>{kind}</option>
                {/each}
              </select>
            </td>
            <td class="text-center">
              <input
                type="radio"
                class="org-table-check"
                name="default-tab"
                aria-label={`Open ${tab.name} at the start`}
                checked={tab.default === 1}
                onchange={() => set(tab, { default: 1 })}
              />
            </td>
            {#each SWITCHES as [key] (key)}
              <td class="text-center">
                <input
                  type="checkbox"
                  class="org-table-check"
                  aria-label={switchLabel(key, tab.name)}
                  checked={tab[key] === 1}
                  onchange={(event) => set(tab, { [key]: asSwitch(event.currentTarget.checked) })}
                />
              </td>
            {/each}
            <td class="text-center">
              <button class="org-round-button org-round-info" onclick={() => edit(tab)}>
                <i class="oi-themify ti-pencil-alt" aria-hidden="true"></i>
                <span class="sr-only">Change {tab.name}</span>
              </button>
            </td>
            <td class="text-center">
              <button class="org-round-button org-round-danger" onclick={() => remove(tab)}>
                <i class="oi-themify ti-trash" aria-hidden="true"></i>
                <span class="sr-only">Delete {tab.name}</span>
              </button>
            </td>
          </tr>
        {:else}
          <tr><td colspan="15">There is no tab yet.</td></tr>
        {/each}
      </tbody>
    </table>
  </div>
</section>

{#if item}
  <Dialog title={item.name} hideTitle onclose={() => (item = null)}>
    {#key item.id}
      <SettingsForm page={item.page} {ondone} />
    {/key}
  </Dialog>
{/if}

{#if dialog}
  {#key dialog.tab?.id}
    <TabDialog
      tab={dialog.tab}
      {categories}
      groups={data.groups}
      onsave={save}
      onclose={() => (dialog = null)}
    />
  {/key}
{/if}
