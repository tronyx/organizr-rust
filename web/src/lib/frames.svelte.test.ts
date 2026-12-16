import { afterEach, describe, expect, it } from 'vitest';

import { frameAllow, frames, frameSandbox } from './frames.svelte';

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

describe('frame settings (issue #41)', () => {
  it('turns "iFrame Allow" into the allow list of a frame, as PHP Organizr does', () => {
    expect(frameAllow('fullscreen,publickey-credentials-get, autoplay')).toBe(
      'fullscreen; publickey-credentials-get; autoplay',
    );
    // An empty setting gives the frame no list, as in PHP.
    expect(frameAllow('')).toBeUndefined();
    expect(frameAllow(' , ')).toBeUndefined();
    // Without the setting, the frame may still go full screen.
    expect(frameAllow(undefined)).toBe('fullscreen');
  });

  it('turns "iFrame Sandbox" into the sandbox of a frame, as PHP Organizr does', () => {
    expect(frameSandbox('allow-scripts,allow-same-origin, allow-forms')).toBe(
      'allow-scripts allow-same-origin allow-forms',
    );
    // An empty setting or no setting puts no sandbox on the frame.
    expect(frameSandbox('')).toBeUndefined();
    expect(frameSandbox(undefined)).toBeUndefined();
    expect(frameSandbox(null)).toBeUndefined();
  });
});
