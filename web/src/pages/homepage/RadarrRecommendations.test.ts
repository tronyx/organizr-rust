import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { session } from '../../lib/session.svelte';
import type { Launch } from '../../lib/types';
import { type CannedAnswer, stubApi } from '../../test-helpers';
import RadarrRecommendations from './RadarrRecommendations.svelte';

const LIST_PATH = 'homepage/radarr/recommendations';

function movie(tmdbId: number, title: string, more: Record<string, unknown> = {}) {
  return {
    tmdbId,
    title,
    year: 1999,
    runtime: 136,
    rating: 7.2,
    genres: ['Action', 'Science Fiction'],
    overview: `The story of ${title}.`,
    poster: `data/cache/poster-movie-${tmdbId}.jpg`,
    ...more,
  };
}

const MOVIES = [
  movie(603, 'The Matrix'),
  movie(604, 'A Second Film', { year: 2003, runtime: 0, rating: 0, genres: [] }),
];

function stub(canAct: boolean, more: Record<string, CannedAnswer> = {}, movies = MOVIES) {
  return stubApi({ [`GET ${LIST_PATH}`]: { data: { movies, canAct } }, ...more });
}

/**
 * Holds the answers to the changes until `release` is called, as a slow Radarr does. Call
 * it after `stub`.
 */
function holdChanges(): { release: () => void } {
  const answer = globalThis.fetch;
  let release = () => {};
  const held = new Promise<void>((resolve) => {
    release = resolve;
  });
  vi.stubGlobal('fetch', async (address: string, init: RequestInit = {}) => {
    if ((init.method ?? 'GET') !== 'GET') {
      await held;
    }
    return answer(address, init);
  });
  return { release };
}

async function row(): Promise<HTMLElement> {
  return screen.findByRole('list', { name: 'Radarr recommendations' });
}

/** The titles of the films in the row. */
function titles(list: HTMLElement): string[] {
  return within(list)
    .getAllByRole('listitem')
    .map((item) => item.querySelector('.org-recommendation-name')?.textContent?.trim() ?? '');
}

/** Opens the details of The Matrix, and gives the dialog. */
async function details(): Promise<HTMLElement> {
  await fireEvent.click(within(await row()).getByRole('button', { name: 'The Matrix' }));
  return screen.findByRole('dialog', { hidden: true });
}

const button = (dialog: HTMLElement, name: string) =>
  within(dialog).queryByRole('button', { name, hidden: true });

/** The items of the row, without a wait. */
function items(): HTMLElement[] {
  return within(screen.getByRole('list', { name: 'Radarr recommendations' })).getAllByRole(
    'listitem',
  );
}

const posterAt = (index: number) => items()[index]?.querySelector('img') ?? null;

/** Renders the item with a clock that the test moves, and waits for the row. */
async function renderWithClock(sent: unknown[]): Promise<void> {
  vi.useFakeTimers();
  session.launch = {
    settings: { homepage: { refresh: { homepageRadarrRecommendationsRefresh: '60000' } } },
  } as unknown as Launch;
  render(RadarrRecommendations);
  await vi.waitFor(() => expect(sent).toHaveLength(1));
  await vi.waitFor(() => expect(items()).toHaveLength(2));
}

afterEach(() => {
  vi.useRealTimers();
  session.launch = null;
});

describe('RadarrRecommendations', () => {
  it('shows_a_poster_per_film', async () => {
    stub(true);
    render(RadarrRecommendations);

    const list = await row();
    expect(screen.getByRole('heading', { name: /Recommendations/ })).toBeTruthy();
    const items = within(list).getAllByRole('listitem');
    expect(items.map((item) => item.querySelector('img')?.getAttribute('src'))).toEqual([
      'data/cache/poster-movie-603.jpg',
      'data/cache/poster-movie-604.jpg',
    ]);
    expect(items.map((item) => item.textContent?.replace(/\s+/g, ' ').trim())).toEqual([
      'The Matrix The Matrix 1999 ×',
      'A Second Film A Second Film 2003 ×',
    ]);
  });

  it('uses the title that the server sends as the header', async () => {
    stubApi({
      [`GET ${LIST_PATH}`]: { data: { movies: MOVIES, canAct: true, title: 'Radarr Picks' } },
    });
    render(RadarrRecommendations);

    await row();
    expect(screen.getByRole('heading', { name: /Radarr Picks/ })).toBeTruthy();
    expect(screen.queryByRole('heading', { name: /^Recommendations/ })).toBeNull();
  });

  it('plain_card_without_poster', async () => {
    stub(true, {}, [
      movie(603, 'The Matrix', { poster: null }),
      movie(604, 'A Second Film'),
      // A poster comes from the picture cache of the server, and from nowhere else.
      movie(605, 'A Third Film', { poster: 'https://image.tmdb.org/t/p/w300/poster.jpg' }),
    ]);
    render(RadarrRecommendations);

    const items = within(await row()).getAllByRole('listitem');
    expect(items[0]?.querySelector('img')).toBeNull();
    expect(items[0]?.querySelector('.org-recommendation-card')?.textContent).toBe('The Matrix');
    expect(items[2]?.querySelector('img')).toBeNull();

    // A poster that does not load gives way to the plain card too.
    await fireEvent.error(items[1]?.querySelector('img') as HTMLImageElement);
    expect(items[1]?.querySelector('img')).toBeNull();
    expect(items[1]?.querySelector('.org-recommendation-card')?.textContent).toBe('A Second Film');
  });

  it('asks for a poster that did not load again, at most twice', async () => {
    await renderWithClock(stub(true));

    // The server is still fetching the poster: the film shows as a plain card.
    await fireEvent.error(posterAt(0) as HTMLImageElement);
    expect(posterAt(0)).toBeNull();
    await vi.advanceTimersByTimeAsync(3900);
    expect(posterAt(0)).toBeNull();

    // After a moment the poster is asked for again, with another query each time.
    await vi.advanceTimersByTimeAsync(100);
    expect(posterAt(0)?.getAttribute('src')).toBe('data/cache/poster-movie-603.jpg?try=1');
    await fireEvent.error(posterAt(0) as HTMLImageElement);
    expect(posterAt(0)).toBeNull();
    await vi.advanceTimersByTimeAsync(4000);
    expect(posterAt(0)?.getAttribute('src')).toBe('data/cache/poster-movie-603.jpg?try=2');

    // The third failure is the last one: the film stays a plain card.
    await fireEvent.error(posterAt(0) as HTMLImageElement);
    await vi.advanceTimersByTimeAsync(20000);
    expect(posterAt(0)).toBeNull();
    expect(items()[0]?.querySelector('.org-recommendation-card')?.textContent).toBe('The Matrix');
    // The other film was not touched.
    expect(posterAt(1)?.getAttribute('src')).toBe('data/cache/poster-movie-604.jpg');
  });

  it('keeps a poster that loads at the second try', async () => {
    await renderWithClock(stub(true));

    await fireEvent.error(posterAt(0) as HTMLImageElement);
    await vi.advanceTimersByTimeAsync(4000);
    await fireEvent.load(posterAt(0) as HTMLImageElement);
    await vi.advanceTimersByTimeAsync(20000);

    expect(posterAt(0)?.getAttribute('src')).toBe('data/cache/poster-movie-603.jpg?try=1');
  });

  it('gives each poster its tries again when the list comes again', async () => {
    const sent = stub(true);
    await renderWithClock(sent);

    for (const wait of [4000, 4000, 0]) {
      await fireEvent.error(posterAt(0) as HTMLImageElement);
      await vi.advanceTimersByTimeAsync(wait);
    }
    expect(posterAt(0)).toBeNull();

    await vi.advanceTimersByTimeAsync(60000);
    expect(sent).toHaveLength(2);
    expect(posterAt(0)?.getAttribute('src')).toBe('data/cache/poster-movie-603.jpg');

    // The tries start again too.
    await fireEvent.error(posterAt(0) as HTMLImageElement);
    await vi.advanceTimersByTimeAsync(4000);
    expect(posterAt(0)?.getAttribute('src')).toBe('data/cache/poster-movie-603.jpg?try=1');
  });

  it('drops a wait for a poster when the list comes again', async () => {
    const sent = stub(true);
    await renderWithClock(sent);

    // The poster fails 2 seconds before the list comes again.
    await vi.advanceTimersByTimeAsync(58000);
    await fireEvent.error(posterAt(0) as HTMLImageElement);
    await vi.advanceTimersByTimeAsync(2000);
    expect(sent).toHaveLength(2);
    expect(posterAt(0)?.getAttribute('src')).toBe('data/cache/poster-movie-603.jpg');

    // The wait of before the new list does not count as a try.
    await vi.advanceTimersByTimeAsync(10000);
    expect(posterAt(0)?.getAttribute('src')).toBe('data/cache/poster-movie-603.jpg');
  });

  it('shows a film that was excluded here again when the server still lists it', async () => {
    const sent = stub(true, {
      [`POST ${LIST_PATH}/603/exclude`]: { message: 'The Matrix was excluded' },
    });
    await renderWithClock(sent);

    await fireEvent.click(screen.getByRole('button', { name: 'Exclude The Matrix' }));
    await vi.waitFor(() => expect(items()).toHaveLength(1));

    // The list of the server decides which films there are.
    await vi.advanceTimersByTimeAsync(60000);
    expect(sent.filter((one) => one.method === 'GET')).toHaveLength(2);
    expect(titles(await row())).toEqual(['The Matrix 1999', 'A Second Film 2003']);
  });

  it('details_open_on_click', async () => {
    stub(true, {}, [
      movie(603, 'The Matrix', { overview: '<b>A hacker</b> learns what is real.' }),
      MOVIES[1] as ReturnType<typeof movie>,
    ]);
    render(RadarrRecommendations);

    const dialog = await details();
    expect(within(dialog).getByRole('heading', { name: 'The Matrix', hidden: true })).toBeTruthy();
    expect(dialog.textContent).toContain('1999');
    expect(dialog.textContent).toContain('136 min');
    expect(dialog.textContent).toContain('7.2');
    expect(dialog.textContent).toContain('Action, Science Fiction');
    // The text of Radarr is text, not HTML.
    expect(dialog.textContent).toContain('<b>A hacker</b> learns what is real.');
    expect(dialog.querySelector('b')).toBeNull();
    expect(button(dialog, 'Add to Radarr')).not.toBeNull();
    expect(button(dialog, 'Exclude')).not.toBeNull();
  });

  it('leaves out a runtime and a rating of 0', async () => {
    stub(true);
    render(RadarrRecommendations);

    await fireEvent.click(within(await row()).getByRole('button', { name: 'A Second Film' }));
    const dialog = await screen.findByRole('dialog', { hidden: true });
    expect(dialog.textContent).toContain('2003');
    expect(dialog.textContent).not.toContain('min');
    expect(dialog.textContent).not.toContain('0.0');
  });

  it('add_asks_first', async () => {
    const sent = stub(true, {
      [`POST ${LIST_PATH}/603/add`]: { message: 'The Matrix was added to Radarr' },
    });
    render(RadarrRecommendations);
    const dialog = await details();

    await fireEvent.click(button(dialog, 'Add to Radarr') as HTMLElement);

    expect(dialog.textContent).toContain('Add The Matrix (1999) to Radarr?');
    expect(button(dialog, 'Add to Radarr')).toBeNull();
    expect(button(dialog, 'Exclude')).toBeNull();
    expect(sent.filter((one) => one.method !== 'GET')).toEqual([]);

    await fireEvent.click(button(dialog, 'Add') as HTMLElement);

    expect(await screen.findByText('The Matrix was added to Radarr')).toBeTruthy();
    expect(sent.filter((one) => one.method !== 'GET').map((one) => one.path)).toEqual([
      `${LIST_PATH}/603/add`,
    ]);
    expect(titles(await row())).toEqual(['A Second Film 2003']);
    expect(screen.queryByRole('dialog', { hidden: true })).toBeNull();
  });

  it('cancel_sends_nothing', async () => {
    const sent = stub(true);
    render(RadarrRecommendations);
    const dialog = await details();

    await fireEvent.click(button(dialog, 'Add to Radarr') as HTMLElement);
    await fireEvent.click(button(dialog, 'Cancel') as HTMLElement);

    expect(dialog.textContent).not.toContain('to Radarr?');
    expect(button(dialog, 'Add to Radarr')).not.toBeNull();
    expect(button(dialog, 'Exclude')).not.toBeNull();
    expect(sent.filter((one) => one.method !== 'GET')).toEqual([]);
    expect(titles(await row())).toEqual(['The Matrix 1999', 'A Second Film 2003']);
  });

  it('exclude_from_the_row', async () => {
    const sent = stub(true, {
      [`POST ${LIST_PATH}/603/exclude`]: { message: 'The Matrix was excluded' },
    });
    render(RadarrRecommendations);
    const list = await row();

    const exclude = within(list).getByRole('button', { name: 'Exclude The Matrix' });
    expect(exclude.textContent?.trim()).toBe('×');
    await fireEvent.click(exclude);

    expect(await screen.findByText('The Matrix was excluded')).toBeTruthy();
    expect(sent.filter((one) => one.method !== 'GET').map((one) => one.path)).toEqual([
      `${LIST_PATH}/603/exclude`,
    ]);
    expect(titles(list)).toEqual(['A Second Film 2003']);
  });

  it('excludes from the details at once', async () => {
    const sent = stub(true, {
      [`POST ${LIST_PATH}/603/exclude`]: { message: 'The Matrix was excluded' },
    });
    render(RadarrRecommendations);
    const dialog = await details();

    await fireEvent.click(button(dialog, 'Exclude') as HTMLElement);

    expect(await screen.findByText('The Matrix was excluded')).toBeTruthy();
    expect(sent.some((one) => one.path === `${LIST_PATH}/603/exclude`)).toBe(true);
    expect(titles(await row())).toEqual(['A Second Film 2003']);
  });

  it('failure_keeps_the_film', async () => {
    const sent = stub(true, {
      [`POST ${LIST_PATH}/603/add`]: { status: 500, message: 'Radarr said no.' },
      [`POST ${LIST_PATH}/603/exclude`]: { status: 409, message: 'It is excluded already.' },
    });
    render(RadarrRecommendations);
    const list = await row();

    // From the row: the message is above the row.
    await fireEvent.click(within(list).getByRole('button', { name: 'Exclude The Matrix' }));
    expect((await screen.findByRole('alert')).textContent).toContain('It is excluded already.');
    expect(titles(list)).toEqual(['The Matrix 1999', 'A Second Film 2003']);

    // From the details: the message is in the dialog.
    const dialog = await details();
    await fireEvent.click(button(dialog, 'Add to Radarr') as HTMLElement);
    await fireEvent.click(button(dialog, 'Add') as HTMLElement);
    expect((await within(dialog).findByRole('alert', { hidden: true })).textContent).toContain(
      'Radarr said no.',
    );
    await waitFor(() => expect(sent.filter((one) => one.method === 'POST')).toHaveLength(2));
    expect(titles(list)).toEqual(['The Matrix 1999', 'A Second Film 2003']);
  });

  it('takes the success of before away when the next action starts', async () => {
    stub(true, {
      [`POST ${LIST_PATH}/603/exclude`]: { message: 'The Matrix was excluded' },
      [`POST ${LIST_PATH}/604/exclude`]: { status: 500, message: 'Radarr said no.' },
    });
    render(RadarrRecommendations);
    const list = await row();
    await fireEvent.click(within(list).getByRole('button', { name: 'Exclude The Matrix' }));
    expect(await screen.findByText('The Matrix was excluded')).toBeTruthy();

    await fireEvent.click(within(list).getByRole('button', { name: 'Exclude A Second Film' }));

    expect((await screen.findByRole('alert')).textContent).toContain('Radarr said no.');
    expect(screen.queryByText('The Matrix was excluded')).toBeNull();
    expect(screen.getByRole('status').textContent).toBe('');
  });

  it('a failure in the details goes away with them', async () => {
    stub(true, {
      [`POST ${LIST_PATH}/603/exclude`]: { status: 500, message: 'Radarr said no.' },
    });
    render(RadarrRecommendations);
    const dialog = await details();
    await fireEvent.click(button(dialog, 'Exclude') as HTMLElement);
    expect((await within(dialog).findByRole('alert', { hidden: true })).textContent).toContain(
      'Radarr said no.',
    );

    await fireEvent.click(button(dialog, 'Close') as HTMLElement);

    await waitFor(() => expect(screen.queryByRole('dialog', { hidden: true })).toBeNull());
    expect(screen.queryByRole('alert')).toBeNull();
    expect(document.body.textContent).not.toContain('Radarr said no.');
  });

  it('a failure above the row stays when the details of another film close', async () => {
    stub(true, {
      [`POST ${LIST_PATH}/603/exclude`]: { status: 500, message: 'Radarr said no.' },
    });
    const changes = holdChanges();
    render(RadarrRecommendations);
    const list = await row();
    await fireEvent.click(within(list).getByRole('button', { name: 'Exclude The Matrix' }));
    await fireEvent.click(within(list).getByRole('button', { name: 'A Second Film' }));
    const second = await screen.findByRole('dialog', { hidden: true });
    changes.release();
    expect((await screen.findByRole('alert')).textContent).toContain('Radarr said no.');

    await fireEvent.click(button(second, 'Close') as HTMLElement);

    await waitFor(() => expect(screen.queryByRole('dialog', { hidden: true })).toBeNull());
    expect(screen.getByRole('alert').textContent?.trim()).toBe('The Matrix: Radarr said no.');
  });

  it('a held answer that passes leaves the details of another film open', async () => {
    stub(true, {
      [`POST ${LIST_PATH}/603/add`]: { message: 'The Matrix was added to Radarr' },
    });
    const changes = holdChanges();
    render(RadarrRecommendations);
    const first = await details();
    await fireEvent.click(button(first, 'Add to Radarr') as HTMLElement);
    await fireEvent.click(button(first, 'Add') as HTMLElement);

    // The person does not wait: the details of the first film close, and another film opens.
    await fireEvent.click(button(first, 'Close the window') as HTMLElement);
    await fireEvent.click(within(await row()).getByRole('button', { name: 'A Second Film' }));
    const second = await screen.findByRole('dialog', { hidden: true });
    expect(second.textContent).toContain('A Second Film');

    changes.release();

    expect(await screen.findByText('The Matrix was added to Radarr')).toBeTruthy();
    expect(titles(await row())).toEqual(['A Second Film 2003']);
    const still = screen.getByRole('dialog', { hidden: true });
    expect(still.textContent).toContain('A Second Film');
    expect(within(still).queryByRole('alert', { hidden: true })).toBeNull();
  });

  it('a held answer that fails says so above the row, not in the details of another film', async () => {
    stub(true, {
      [`POST ${LIST_PATH}/603/exclude`]: { status: 500, message: 'Radarr said no.' },
    });
    const changes = holdChanges();
    render(RadarrRecommendations);
    const list = await row();
    await fireEvent.click(within(list).getByRole('button', { name: 'Exclude The Matrix' }));

    await fireEvent.click(within(list).getByRole('button', { name: 'A Second Film' }));
    const second = await screen.findByRole('dialog', { hidden: true });

    changes.release();

    // The message names its film, and is not in the details of the other one.
    expect((await screen.findByRole('alert')).textContent?.trim()).toBe(
      'The Matrix: Radarr said no.',
    );
    expect(within(second).queryByRole('alert', { hidden: true })).toBeNull();
    expect(second.textContent).not.toContain('Radarr said no.');
    expect(second.textContent).toContain('A Second Film');
    expect(titles(list)).toEqual(['The Matrix 1999', 'A Second Film 2003']);
  });

  it('no_buttons_without_canAct', async () => {
    stub(false);
    render(RadarrRecommendations);

    const list = await row();
    expect(within(list).queryByRole('button', { name: /^Exclude/ })).toBeNull();
    const dialog = await details();
    expect(dialog.textContent).toContain('136 min');
    expect(button(dialog, 'Add to Radarr')).toBeNull();
    expect(button(dialog, 'Exclude')).toBeNull();
  });

  it('says so when there is nothing to recommend', async () => {
    stub(true, {}, []);
    render(RadarrRecommendations);

    expect(await screen.findByText('There are no recommendations to show.')).toBeTruthy();
  });
});
