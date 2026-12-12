// Dragging a row of an editor table by its grip into another place: the Tab Editor and
// the Categories editor (issue #14). PHP dragged the rows of its Tab Editor with
// SortableJS by a grip with three dots; the grip here is drawn the same way. The rows
// show the new order while the pointer moves, and the drop saves it at once. The grip
// takes the pointer, so on a touch screen the rest of the table still scrolls; it is a
// button, and from the keyboard its Up and Down keys move the row one place.
// `end` gives the places of the drop, and `cancel` stops a drag without one.

import { onDestroy } from 'svelte';

/** The attribute that marks a row with the id of its record. */
export const ROW_ID = 'data-drag-id';

export class RowDrag {
  /** The id of the record whose row is dragged. */
  dragged = $state<number | null>(null);
  /** The id of the record whose row the pointer is over. */
  over = $state<number | null>(null);

  /** Called at a drop, after `end` has the places. */
  #ondrop: () => void;
  /** Removes the listeners of a running drag. */
  #stop: (() => void) | null = null;

  constructor(ondrop: () => void) {
    this.#ondrop = ondrop;
    onDestroy(() => this.cancel());
  }

  /**
   * Starts a drag from the grip of the row of `id`, with the main button or a touch. The
   * window follows the pointer from here on: the rows move while it is dragged, and a
   * moved element would lose a capture of the pointer.
   */
  start(event: PointerEvent, id: number) {
    if (event.button !== 0 || this.dragged !== null) {
      return;
    }
    const grip = event.currentTarget;
    const list = grip instanceof Element ? grip.closest(`[${ROW_ID}]`)?.parentElement : null;
    if (!list) return;
    event.preventDefault();
    this.dragged = id;
    this.over = id;
    const move = (moved: PointerEvent) => {
      if (moved.pointerId === event.pointerId) this.move(moved, list);
    };
    const up = (released: PointerEvent) => {
      if (released.pointerId !== event.pointerId) return;
      this.#release();
      this.#ondrop();
    };
    const cancel = (cancelled: PointerEvent) => {
      if (cancelled.pointerId === event.pointerId) this.cancel();
    };
    window.addEventListener('pointermove', move);
    window.addEventListener('pointerup', up);
    window.addEventListener('pointercancel', cancel);
    this.#stop = () => {
      window.removeEventListener('pointermove', move);
      window.removeEventListener('pointerup', up);
      window.removeEventListener('pointercancel', cancel);
    };
  }

  #release() {
    this.#stop?.();
    this.#stop = null;
  }

  /** Follows the pointer: the row under it is the place of the drop. */
  move(event: PointerEvent, list: HTMLElement) {
    if (this.dragged === null) {
      return;
    }
    const row = document
      .elementFromPoint(event.clientX, event.clientY)
      ?.closest<HTMLElement>(`[${ROW_ID}]`);
    // A category and a bookmark can share the same numeric id.
    if (row?.parentElement !== list) {
      this.over = this.dragged;
      return;
    }
    const id = Number(row.getAttribute(ROW_ID));
    // The dragged row moves under the pointer as the order changes; over it, the place
    // stays where it is, or the rows would swap back and forth.
    if (Number.isInteger(id) && id !== this.dragged) {
      this.over = id;
    }
  }

  /**
   * Ends the drag. Returns the places in `items` (in the order of the table) of the
   * dragged record and of the record it was dropped on, or `null` when there was no drag.
   */
  end(items: { id: number }[]): { from: number; to: number } | null {
    const { dragged, over } = this;
    this.dragged = null;
    this.over = null;
    if (dragged === null || over === null) {
      return null;
    }
    const from = items.findIndex((item) => item.id === dragged);
    const to = items.findIndex((item) => item.id === over);
    return from < 0 || to < 0 ? null : { from, to };
  }

  /** Stops a drag without a drop. */
  cancel() {
    this.#release();
    this.dragged = null;
    this.over = null;
  }

  /** The records in the order that the table shows while a row is dragged. */
  shown<T extends { id: number }>(items: T[]): T[] {
    const { dragged, over } = this;
    if (dragged === null || over === null || dragged === over) {
      return items;
    }
    const moved = items.find((item) => item.id === dragged);
    const to = items.findIndex((item) => item.id === over);
    if (!moved || to < 0) {
      return items;
    }
    const order = items.filter((item) => item.id !== dragged);
    order.splice(to, 0, moved);
    return order;
  }
}
