import { fireEvent, render, screen, within } from '@testing-library/svelte';
import { describe, expect, it, vi } from 'vitest';

import { stubApi } from '../../test-helpers';
import MediaSearch from './MediaSearch.svelte';

describe('MediaSearch', () => {
  it('ignores a late failure and cancels a pending search on unmount', async () => {
    vi.useFakeTimers();
    try {
      const fetcher = vi
        .fn()
        .mockImplementationOnce(
          () =>
            new Promise<Response>((_, reject) => {
              setTimeout(() => reject(new Error('Old request failed')), 1000);
            }),
        )
        .mockResolvedValueOnce(
          Response.json({
            response: { result: 'success', data: { content: [] } },
          }),
        );
      vi.stubGlobal('fetch', fetcher);
      const { unmount } = render(MediaSearch, { service: 'plex' });
      await fireEvent.click(screen.getByRole('button', { name: 'Search My Media' }));
      const input = screen.getByRole('searchbox');
      await fireEvent.input(input, { target: { value: 'Old' } });
      await vi.advanceTimersByTimeAsync(500);
      await fireEvent.input(input, { target: { value: 'New' } });
      await vi.advanceTimersByTimeAsync(1000);
      expect(screen.getByText('No results for New')).toBeInTheDocument();
      expect(screen.queryByRole('alert')).toBeNull();
      await fireEvent.input(input, { target: { value: 'Next' } });
      expect(screen.getByText('No results for New')).toBeInTheDocument();
      unmount();
      await vi.advanceTimersByTimeAsync(500);
      expect(fetcher).toHaveBeenCalledTimes(2);
    } finally {
      vi.useRealTimers();
    }
  });

  it('searches the media server as the person types, and opens the details of a match', async () => {
    const sent = stubApi({
      'GET homepage/plex/search/The%20Film': {
        data: {
          content: [
            {
              type: 'movie',
              title: 'The Film',
              secondaryTitle: '2019',
              summary: 'A made-up film.',
              uid: '815',
              metadataKey: '815',
              imageURL: 'data/cache/plex-815-list.jpg',
              nowPlayingImageURL: '',
              watched: 0,
              state: '',
              sessionType: '',
              user: '',
              address: null,
            },
          ],
        },
      },
      'POST homepage/plex/metadata': { data: { content: [] } },
    });
    render(MediaSearch, { service: 'plex' });

    await fireEvent.click(screen.getByRole('button', { name: 'Search My Media' }));
    await fireEvent.input(screen.getByRole('searchbox', { name: 'Search My Media' }), {
      target: { value: 'The Film' },
    });

    const results = await screen.findByRole('list', { name: 'Results in Plex' }, { timeout: 2000 });
    expect(sent.filter((request) => request.path.includes('/search/'))).toHaveLength(1);
    await fireEvent.input(screen.getByRole('searchbox'), { target: { value: 'The Film 2' } });
    expect(results).toBeInTheDocument();
    await fireEvent.click(within(results).getByRole('button', { name: /The Film/ }));
    expect(await screen.findByText('A made-up film.')).toBeInTheDocument();
  });
});
