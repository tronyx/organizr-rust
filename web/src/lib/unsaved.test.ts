import { afterEach, describe, expect, it } from 'vitest';

import { unsaved } from './unsaved.svelte';

describe('unsaved', () => {
  const form = Symbol('form');
  const other = Symbol('other');

  afterEach(() => {
    unsaved.mark(form, undefined, false);
    unsaved.mark(other, undefined, false);
  });

  it('lets a page go when no form has unsaved changes', () => {
    expect(unsaved.mayLeave()).toBe(true);
    expect(unsaved.warned).toBe(false);
  });

  it('holds the first try to leave a form with changes, and lets the second go', () => {
    unsaved.mark(form, undefined, true);
    const held = unsaved.held;

    expect(unsaved.mayLeave()).toBe(false);
    expect(unsaved.warned).toBe(true);
    expect(unsaved.held).toBe(held + 1);

    expect(unsaved.mayLeave()).toBe(true);
    expect(unsaved.warned).toBe(false);
    expect(unsaved.held).toBe(held + 1);
  });

  it('forgets the warning when the changes are saved or undone', () => {
    unsaved.mark(form, undefined, true);
    expect(unsaved.mayLeave()).toBe(false);

    unsaved.mark(form, undefined, false);
    expect(unsaved.warned).toBe(false);

    unsaved.mark(form, undefined, true);
    expect(unsaved.mayLeave()).toBe(false);
  });

  it('holds a dialog only for a form with changes inside it', () => {
    const dialog = document.createElement('div');
    const inside = document.createElement('section');
    dialog.append(inside);
    const outside = document.createElement('section');

    unsaved.mark(other, outside, true);
    expect(unsaved.mayLeave(dialog)).toBe(true);

    unsaved.mark(form, inside, true);
    expect(unsaved.mayLeave(dialog)).toBe(false);
    expect(unsaved.mayLeave(dialog)).toBe(true);
  });

  it('tells which forms a held leave is about', () => {
    const dialog = document.createElement('div');
    const inside = document.createElement('section');
    dialog.append(inside);
    const outside = document.createElement('section');
    unsaved.mark(form, inside, true);
    unsaved.mark(other, outside, true);

    expect(unsaved.mayLeave(dialog)).toBe(false);
    expect(unsaved.isHeld(form)).toBe(true);
    expect(unsaved.isHeld(other)).toBe(false);

    expect(unsaved.mayLeave()).toBe(true);
    expect(unsaved.mayLeave()).toBe(false);
    expect(unsaved.isHeld(form)).toBe(true);
    expect(unsaved.isHeld(other)).toBe(true);
  });

  it('lets a page go when its forms with changes stay loaded in a kept part (issue #49)', () => {
    const kept = document.createElement('div');
    const inside = document.createElement('section');
    kept.append(inside);
    unsaved.mark(form, inside, true);

    expect(unsaved.mayLeave(undefined, kept)).toBe(true);
    expect(unsaved.warned).toBe(false);
    expect(unsaved.mayLeave()).toBe(false);
  });

  it('holds a form in a dialog of a kept part, as the dialog closes when the part hides', () => {
    const kept = document.createElement('div');
    const dialog = document.createElement('dialog');
    const inside = document.createElement('section');
    dialog.append(inside);
    kept.append(dialog);
    unsaved.mark(form, inside, true);

    expect(unsaved.mayLeave(undefined, kept)).toBe(false);
    expect(unsaved.mayLeave(undefined, kept)).toBe(true);
  });
});
