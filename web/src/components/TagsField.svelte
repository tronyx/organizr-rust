<script lang="ts">
  // A list of values that the Admin types, as PHP's select2 with `tags: true` holds them:
  // the addresses of an application, its API keys, or the local IP ranges. Each value is
  // a chip with a button that removes it. The box after the chips adds a value with Enter
  // or a comma, and when it loses the focus. A click on a chip puts its value back in the
  // box, to change it.
  //
  // A field with choices, as iFrame Allow, lists the labels of the choices not chosen yet
  // under the box while it has the focus, as PHP's select2 does, narrowed to what was typed.
  // It shows a value of a choice by its label, and stores a typed label as its value. A value
  // that is none of the choices stays as it is (issue #41, D-250).
  import type { Choice } from '../settings/model';

  let {
    id,
    values,
    choices = [],
    placeholder,
    hidden = false,
    disabled = false,
    describedby,
    onchange,
  }: {
    id: string;
    values: string[];
    /** The choices to suggest: the label shows, the value is stored. */
    choices?: Choice[];
    placeholder?: string;
    /** Whether the values are secrets, shown as dots, as PHP's `password-alt`. */
    hidden?: boolean;
    /** Whether the field shows the values and cannot change them. */
    disabled?: boolean;
    describedby?: string;
    onchange: (values: string[]) => void;
  } = $props();

  let typed = $state('');
  let box = $state<HTMLInputElement>();

  let focused = $state(false);
  /** The place in the list of the choice that Enter picks, or -1 for none. */
  let active = $state(-1);

  /** The choices not chosen yet whose label or value holds what was typed. */
  const matches = $derived.by(() => {
    const lower = typed.trim().toLowerCase();
    return choices.filter(
      (choice) =>
        !values.includes(choice.value) &&
        (choice.label.toLowerCase().includes(lower) || choice.value.includes(lower)),
    );
  });
  const listed = $derived(focused && !disabled && matches.length > 0);

  /** The label of a value of a choice, or the value itself. */
  function labelOf(value: string): string {
    return choices.find((choice) => choice.value === value)?.label ?? value;
  }

  /** The value of a typed label of a choice, in any case, or what was typed. */
  function valueOf(part: string): string {
    const lower = part.toLowerCase();
    return choices.find((choice) => choice.label.toLowerCase() === lower)?.value ?? part;
  }

  /** Adds what was typed, split at commas, leaving out empty parts and repeats. */
  function add() {
    const parts = typed
      .split(',')
      .map((part) => part.trim())
      .filter((part) => part !== '')
      .map(valueOf);
    typed = '';
    const next = [...values];
    for (const part of parts) {
      if (!next.includes(part)) {
        next.push(part);
      }
    }
    if (next.length !== values.length) {
      onchange(next);
    }
  }

  /** Adds a choice from the list, and keeps the box ready for the next one. */
  function pick(choice: Choice) {
    typed = '';
    active = -1;
    if (!values.includes(choice.value)) {
      onchange([...values, choice.value]);
    }
    box?.focus();
  }

  /** What was typed: the first choice that holds it is ready for Enter, as in select2. */
  function input() {
    active = typed.trim() === '' ? -1 : 0;
  }

  function remove(index: number) {
    if (disabled) {
      return;
    }
    onchange(values.filter((_, at) => at !== index));
  }

  function edit(index: number) {
    if (disabled) {
      return;
    }
    add();
    typed = labelOf(values[index] ?? '');
    remove(index);
    box?.focus();
  }

  function keydown(event: KeyboardEvent) {
    if (listed && (event.key === 'ArrowDown' || event.key === 'ArrowUp')) {
      event.preventDefault();
      const step = event.key === 'ArrowDown' ? 1 : -1;
      active = (active + step + matches.length + 1) % (matches.length + 1);
      if (active === matches.length) {
        active = -1;
      }
    } else if (event.key === 'Escape' && active !== -1) {
      event.preventDefault();
      active = -1;
    } else if (event.key === 'Enter' && listed && active >= 0 && active < matches.length) {
      event.preventDefault();
      pick(matches[active] as Choice);
    } else if (event.key === 'Enter' || event.key === ',') {
      event.preventDefault();
      add();
    } else if (event.key === 'Backspace' && typed === '' && values.length > 0) {
      edit(values.length - 1);
      event.preventDefault();
    }
  }
</script>

<div class="org-form-control org-tags" class:org-tags-hidden={hidden}>
  <ul class="contents" translate="no">
    {#each values as value, index (value)}
      <li class="org-tag">
        <button
          type="button"
          class="org-tag-text"
          {disabled}
          aria-label={hidden ? `Change value ${index + 1}` : `Change ${labelOf(value)}`}
          title={!hidden && labelOf(value) !== value ? value : undefined}
          onclick={() => edit(index)}
        >
          {hidden ? value : labelOf(value)}
        </button>
        <button
          type="button"
          class="org-tag-remove"
          {disabled}
          aria-label={hidden ? `Remove value ${index + 1}` : `Remove ${labelOf(value)}`}
          onclick={() => remove(index)}
        >
          ×
        </button>
      </li>
    {/each}
  </ul>
  <input
    {id}
    bind:this={box}
    bind:value={typed}
    class="org-tags-input"
    type={hidden ? 'password' : 'text'}
    autocomplete="off"
    {disabled}
    placeholder={values.length === 0 ? placeholder : ''}
    aria-describedby={describedby}
    role={choices.length > 0 ? 'combobox' : undefined}
    aria-expanded={choices.length > 0 ? listed : undefined}
    aria-controls={choices.length > 0 ? `${id}-choices` : undefined}
    aria-autocomplete={choices.length > 0 ? 'list' : undefined}
    aria-activedescendant={listed && active >= 0 ? `${id}-choice-${active}` : undefined}
    oninput={input}
    onkeydown={keydown}
    onfocus={() => (focused = true)}
    onblur={() => {
      focused = false;
      active = -1;
      add();
    }}
  />
  {#if listed}
    <!-- A press on a choice keeps the focus in the box, so the list stays for the next. The
         keys work in the box, which names the active choice (aria-activedescendant), so a
         choice itself takes no keys. -->
    <ul id={`${id}-choices`} class="org-tags-choices" role="listbox" translate="no">
      {#each matches as choice, index (choice.value)}
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <li
          id={`${id}-choice-${index}`}
          role="option"
          aria-selected={index === active}
          class:org-tags-active={index === active}
          onmousedown={(event) => event.preventDefault()}
          onclick={() => pick(choice)}
        >
          {choice.label}
        </li>
      {/each}
    </ul>
  {/if}
</div>
