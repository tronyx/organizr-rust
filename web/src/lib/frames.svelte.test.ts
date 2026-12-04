import { afterEach, describe, expect, it } from 'vitest';

import { frames } from './frames.svelte';

describe('frames', () => {
  afterEach(() => frames.reset());

  it('keeps the tabs in the order they were last shown (issue #5)', () => {
    frames.open(1);
    frames.open(2);
    frames.open(3);
    // Showing a tab again makes it the most recent one.
    frames.open(1);
    expect(frames.recent).toEqual([2, 3, 1]);

    frames.close(1);
    expect(frames.recent).toEqual([2, 3]);
    expect(frames.opened).toEqual([2, 3]);
  });
});
