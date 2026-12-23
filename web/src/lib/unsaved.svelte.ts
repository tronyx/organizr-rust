// The settings forms that hold changes nobody saved. Leaving such a form is held back once:
// the first try to go to another page, or to close the dialog of the form, stays where it
// is, so that the form can remind the Admin to save. The second try goes, and the changes
// are dropped.

class Unsaved {
  /** The forms with changes, each with the element it stands in, when it has one. */
  #forms = new Map<symbol, Element | undefined>();
  /** The forms that the last held try to leave was about. */
  #held = $state<symbol[]>([]);
  /** Whether a try to leave was held back, and the next one goes. */
  warned = $state(false);
  /** Goes up by one at each try to leave that is held back. */
  held = $state(0);

  /** Notes whether the form `form`, which stands in `element`, has changes. */
  mark(form: symbol, element: Element | undefined, pending: boolean): void {
    if (pending) {
      this.#forms.set(form, element);
      return;
    }
    this.#forms.delete(form);
    if (this.#held.includes(form)) {
      this.#held = this.#held.filter((held) => held !== form);
    }
    if (this.#held.length === 0 && this.warned) {
      this.warned = false;
    }
  }

  /**
   * Whether the page, or the part `within` of it, may be left. The first try with
   * changes in a form there is held back, the next one goes. A form in the part `kept`
   * stays loaded, with its changes, so it holds nothing back; a dialog there still closes.
   */
  mayLeave(within?: Element, kept?: Element): boolean {
    const pending = [...this.#forms]
      .filter(
        ([, element]) =>
          within === undefined || (element !== undefined && within.contains(element)),
      )
      .filter(
        ([, element]) =>
          kept === undefined ||
          element === undefined ||
          !kept.contains(element) ||
          element.closest('dialog') !== null,
      )
      .map(([form]) => form);
    if (pending.length === 0) {
      return true;
    }
    if (this.warned) {
      this.warned = false;
      this.#held = [];
      return true;
    }
    this.warned = true;
    this.#held = pending;
    this.held += 1;
    return false;
  }

  /** Whether the last held try to leave was about the form `form`. */
  isHeld(form: symbol): boolean {
    return this.warned && this.#held.includes(form);
  }
}

export const unsaved = new Unsaved();
