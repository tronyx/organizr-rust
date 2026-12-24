import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { describe, expect, it, vi } from 'vitest';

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
