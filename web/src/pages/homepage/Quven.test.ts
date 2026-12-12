import { render, screen, within } from '@testing-library/svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';

import type { Launch } from '../../lib/types';
import {
  bitrateText,
  bytesText,
  methodText,
  nextLoadIn,
  type QuvenAnswer,
  type QuvenStream,
  streamTitle,
  timeText,
} from '../../lib/quven';
import { session } from '../../lib/session.svelte';
import { stubApi } from '../../test-helpers';
import Quven from './Quven.svelte';

const EPISODE: QuvenStream = {
  title: 'The Lighthouse',
  kind: 'episode',
  seriesTitle: 'Harbor Lights',
  seasonNumber: 2,
  episodeNumber: 5,
  positionSeconds: 1260,
  durationSeconds: 2520,
  progress: 50,
  playbackMethod: 'Transcode',
  isTranscoding: true,
  bitrateKbps: 8000,
  viewer: 'Robin',
  client: 'web',
  device: 'Den TV',
  platform: 'Linux',
};

const FILM: QuvenStream = {
  title: 'Quiet Fields',
  kind: 'movie',
  seriesTitle: null,
  seasonNumber: null,
  episodeNumber: null,
  positionSeconds: 600,
  durationSeconds: 6000,
  progress: 10,
  playbackMethod: 'DirectPlay',
  isTranscoding: false,
  bitrateKbps: null,
  viewer: null,
  client: null,
  device: null,
  platform: null,
};

function answer(changes: Partial<QuvenAnswer> = {}): QuvenAnswer {
  return {
    server: { name: 'Den Server', version: '1.5.21' },
    link: 'http://quven.lan:5181',
    streams: { items: [EPISODE, FILM], totalBitrateKbps: 8000, refreshAfterSeconds: 15 },
    statistics: { movies: 812, shows: 64, episodes: 3120, files: 4100, storageBytes: 21.99e12 },
    badge: 2,
    ...changes,
  };
}

afterEach(() => {
  vi.useRealTimers();
  session.launch = null;
});

describe('the words of the Quven item', () => {
  it('name an episode by its series, season and number', () => {
    expect(streamTitle(EPISODE)).toBe('Harbor Lights S02E05 · The Lighthouse');
    expect(streamTitle({ ...EPISODE, seasonNumber: null })).toBe('Harbor Lights · The Lighthouse');
    expect(streamTitle(FILM)).toBe('Quiet Fields');
  });

  it('say how a stream plays, also for an older Quven', () => {
    expect(methodText(EPISODE)).toBe('Transcode');
    expect(methodText(FILM)).toBe('Direct Play');
    expect(methodText({ ...FILM, playbackMethod: 'DirectStream' })).toBe('Direct Stream');
    expect(methodText({ ...FILM, playbackMethod: null })).toBe('');
    expect(methodText({ ...FILM, playbackMethod: null, isTranscoding: true })).toBe('Transcode');
  });

  it('write bit rates, sizes and times', () => {
    expect(bitrateText(800)).toBe('800 kbps');
    expect(bitrateText(8000)).toBe('8.0 Mbps');
    expect(bitrateText(null)).toBe('');
    expect(bytesText(21.99e12)).toBe('22.0 TB');
    expect(bytesText(0)).toBe('0 B');
    expect(timeText(1260)).toBe('21:00');
    expect(timeText(3725)).toBe('1:02:05');
  });

  it('never load sooner than Quven asks', () => {
    expect(nextLoadIn(10000, answer())).toBe(15000);
    expect(nextLoadIn(30000, answer())).toBe(30000);
    expect(nextLoadIn(10000, answer({ streams: null }))).toBe(10000);
    expect(nextLoadIn(10000, answer({ streams: { error: 'Quven answered HTTP 429' } }))).toBe(
      10000,
    );
    const streams = { items: [], totalBitrateKbps: 0, refreshAfterSeconds: 9999 };
    expect(nextLoadIn(10000, answer({ streams }))).toBe(60000);
    expect(nextLoadIn(90000, answer({ streams }))).toBe(90000);
    expect(nextLoadIn(10000, null)).toBe(10000);
  });
});

describe('Quven', () => {
  it('shows the streams, their total and the statistics', async () => {
    stubApi({ 'GET homepage/quven/data': { data: answer() } });
    render(Quven);

    const list = await screen.findByRole('list', { name: 'Now Playing on Den Server' });
    const cards = within(list).getAllByRole('listitem');
    expect(cards).toHaveLength(2);
    expect(cards[0]?.textContent).toContain('Harbor Lights S02E05 · The Lighthouse');
    expect(cards[0]?.textContent).toContain('Robin');
    expect(cards[0]?.textContent).toContain('web · Den TV · Linux');
    expect(cards[0]?.textContent).toContain('8.0 Mbps');
    expect(cards[0]?.textContent).toContain('21:00 / 42:00');
    expect(within(cards[0] as HTMLElement).getByText('Transcode').className).toContain(
      'badge-warning',
    );
    expect(within(cards[1] as HTMLElement).getByText('Direct Play').className).toContain(
      'badge-success',
    );
    const bars = within(list).getAllByRole('progressbar');
    expect(bars.map((bar) => bar.getAttribute('value'))).toEqual(['50', '10']);
    // No posters: an icon of the kind instead.
    expect(list.querySelectorAll('img')).toHaveLength(0);
    expect(list.querySelector('.org-stream-kind .mdi-television')).toBeTruthy();
    expect(list.querySelector('.org-stream-kind .mdi-movie')).toBeTruthy();

    const heading = screen.getByRole('heading', { level: 2 });
    expect(heading.textContent).toContain('Den Server');
    expect(within(heading).getByTitle('Streams').textContent).toBe('2');
    expect(within(heading).getByTitle('Total bit rate').textContent).toBe('8.0 Mbps');
    expect(screen.getByText('Quven 1.5.21')).toBeTruthy();
    const link = screen.getByRole('link', { name: 'Open Den Server in Quven' });
    expect(link.getAttribute('href')).toBe('http://quven.lan:5181');
    expect(link.getAttribute('rel')).toBe('noopener noreferrer');

    const statistics = screen.getByRole('region', { name: 'Library Statistics' });
    for (const text of ['Movies', '812', 'Shows', '64', 'Episodes', '3,120', '4,100', '22.0 TB']) {
      expect(statistics.textContent).toContain(text);
    }
  });

  it('says when nothing plays and leaves out the parts that are off', async () => {
    stubApi({
      'GET homepage/quven/data': {
        data: answer({
          streams: { items: [], totalBitrateKbps: 0, refreshAfterSeconds: 15 },
          statistics: null,
          badge: 0,
          link: '',
        }),
      },
    });
    render(Quven);

    expect(await screen.findByText('Nothing is playing')).toBeTruthy();
    expect(screen.queryByRole('region', { name: 'Library Statistics' })).toBeNull();
    expect(screen.queryByRole('link')).toBeNull();
    expect(screen.queryByTitle('Total bit rate')).toBeNull();
  });

  it('shows the failure of a part and of the whole item', async () => {
    stubApi({
      'GET homepage/quven/data': {
        data: answer({ streams: { error: 'Quven answered HTTP 429: too many requests' } }),
      },
    });
    const first = render(Quven);
    expect(await screen.findByText('Quven answered HTTP 429: too many requests')).toBeTruthy();
    expect(screen.getByRole('region', { name: 'Library Statistics' })).toBeTruthy();
    first.unmount();

    stubApi({
      'GET homepage/quven/data': {
        status: 500,
        message: 'This Quven server has no Integration API (update Quven)',
      },
    });
    render(Quven);
    const alert = await screen.findByRole('alert');
    expect(alert.textContent).toContain(
      'Quven: This Quven server has no Integration API (update Quven)',
    );
  });

  it('loads again after the refresh, but not sooner than Quven asks', async () => {
    vi.useFakeTimers();
    session.launch = {
      settings: { homepage: { refresh: { homepageQuvenRefresh: '5000' } } },
    } as unknown as Launch;
    const sent = stubApi({ 'GET homepage/quven/data': { data: answer() } });
    render(Quven);
    await vi.waitFor(() => expect(sent).toHaveLength(1));

    // The setting says 5 seconds, Quven asks for 15.
    await vi.advanceTimersByTimeAsync(10000);
    expect(sent).toHaveLength(1);
    await vi.advanceTimersByTimeAsync(5000);
    expect(sent).toHaveLength(2);
  });
});
