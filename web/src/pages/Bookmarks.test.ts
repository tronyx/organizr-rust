import { fireEvent, render, screen, within } from '@testing-library/svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { session } from '../lib/session.svelte';
import type { Launch } from '../lib/types';
import { stubApi } from '../test-helpers';
import BookmarkFrame from './BookmarkFrame.svelte';
import Bookmarks from './Bookmarks.svelte';
import BookmarksEditor from './settings/BookmarksEditor.svelte';

function tile(name: string, url: string, more: Record<string, unknown> = {}) {
  return {
    name,
    url,
    ...more,
    image: 'fontawesome::bookmark',
    background_color: '#808080',
    text_color: '#ffffff',
    border_color: '#a7a7a7',
    dark_color: '#5a5a5a',
    light_color: '#8d8d8d',
  };
}

describe('Bookmarks', () => {
  it('shows the bookmarks as links in their categories, with their colors', async () => {
    stubApi({
      'GET plugins/bookmark/page': {
        data: {
          categories: [
            { category: 'Work', tabs: [tile('Wiki', 'https://wiki.example.com')] },
            { category: 'Home', tabs: [tile('Script', 'javascript:alert(1)')] },
          ],
        },
      },
    });
    render(Bookmarks, { title: 'Bookmarks' });

    const work = await screen.findByRole('region', { name: 'Work' });
    const wiki = within(work).getByRole('link', { name: 'Wiki' });
    expect(wiki.getAttribute('href')).toBe('https://wiki.example.com');
    expect(wiki.getAttribute('target')).toBe('_blank');
    expect(wiki.style.color).toBe('rgb(255, 255, 255)');
    expect(wiki.style.borderColor).toBe('rgb(167, 167, 167)');
    // An address that is no web address is no link.
    const home = screen.getByRole('region', { name: 'Home' });
    expect(within(home).queryByRole('link')).toBeNull();
    expect(home.textContent).toContain('Script');
    // The categories stand one under the other, as in PHP.
    expect(work.parentElement?.classList).toContain('org-bookmarks-rows');
  });

  it('opens each bookmark where the editor says, and lays out the categories as columns', async () => {
    stubApi({
      'GET plugins/bookmark/page': {
        data: {
          layout: 'columns',
          categories: [
            {
              category: 'Work',
              tabs: [
                tile('Wiki', 'https://wiki.example.com', { id: 1, target: 'new-tab' }),
                tile('Mail', 'https://mail.example.com', { id: 2, target: 'same-tab' }),
                tile('Grafana', 'https://grafana.example.com', { id: 3, target: 'organizr' }),
                tile('Script', 'javascript:alert(1)', { id: 4, target: 'organizr' }),
              ],
            },
          ],
        },
      },
    });
    render(Bookmarks, { title: 'Bookmarks' });

    const work = await screen.findByRole('region', { name: 'Work' });
    const link = (name: string) => within(work).getByRole('link', { name });
    expect(link('Wiki').getAttribute('target')).toBe('_blank');
    expect(link('Wiki').getAttribute('rel')).toBe('noopener noreferrer');
    // The same tab: the address takes the place of Organizr.
    expect(link('Mail').getAttribute('href')).toBe('https://mail.example.com');
    expect(link('Mail').getAttribute('target')).toBe('_self');
    // Inside Organizr: the page of the interface that shows the address in a frame.
    expect(link('Grafana').getAttribute('href')).toBe('#/bookmark/3');
    expect(link('Grafana').hasAttribute('target')).toBe(false);
    // An address that runs a script is no link, wherever it would open.
    expect(within(work).queryByRole('link', { name: 'Script' })).toBeNull();
    // The categories stand side by side, each a column of tiles.
    const tiles = work.parentElement;
    expect(tiles?.classList).toContain('org-bookmarks-columns');
    expect(tiles?.classList).not.toContain('org-bookmarks-rows');
    expect(work.querySelector('ul')?.className).not.toContain('sm:grid-cols-2');
  });

  it('says so when there are no bookmarks, and why the page was refused', async () => {
    stubApi({ 'GET plugins/bookmark/page': { data: { categories: [] } } });
    const { unmount } = render(Bookmarks, { title: 'Bookmarks' });
    expect(await screen.findByText('There are no bookmarks for you.')).toBeTruthy();
    unmount();

    stubApi({
      'GET plugins/bookmark/page': {
        status: 409,
        message: 'BOOKMARK-enabled module is not enabled',
      },
    });
    render(Bookmarks, { title: 'Bookmarks' });
    expect((await screen.findByRole('alert')).textContent).toContain('is not enabled');
  });
});

const LISTS = {
  tabs: [
    {
      id: 5,
      order: 1,
      category_id: 1,
      name: 'Wiki',
      url: 'https://wiki.example.com',
      enabled: 1,
      group_id: 4,
      image: 'fontawesome::book',
      background_color: '#808080',
      text_color: '#ffffff',
    },
  ],
  categories: [
    { id: 1, order: 1, category: 'Work', category_id: 1, default: 1 },
    { id: 2, order: 2, category: 'Home', category_id: 2, default: 0 },
  ],
  groups: [
    { group: 'Admin', group_id: 0 },
    { group: 'User', group_id: 4 },
    { group: 'Guest', group_id: 999 },
  ],
};

describe('BookmarkFrame', () => {
  afterEach(() => {
    session.launch = null;
  });

  const PAGE = {
    data: {
      categories: [
        {
          category: 'Work',
          tabs: [
            tile('Grafana', 'https://grafana.example.com', { id: 3, target: 'organizr' }),
            tile('Wiki', 'https://wiki.example.com', { id: 1, target: 'new-tab' }),
          ],
        },
      ],
    },
  };

  it('shows a bookmark that opens inside Organizr in a frame, as a tab of the type iFrame', async () => {
    stubApi({ 'GET plugins/bookmark/page': PAGE });
    const { container } = render(BookmarkFrame, { id: 3 });

    await vi.waitFor(() => expect(container.querySelector('iframe')).not.toBeNull());
    const frame = container.querySelector('iframe') as HTMLIFrameElement;
    expect(frame.getAttribute('src')).toBe('https://grafana.example.com');
    expect(frame.title).toBe('Grafana');
  });

  it('gives the frame the allow list and sandbox of the tab frames (issue #41)', async () => {
    session.launch = {
      settings: { misc: { iframeAllow: 'publickey-credentials-get', sandbox: 'allow-scripts' } },
    } as unknown as Launch;
    stubApi({ 'GET plugins/bookmark/page': PAGE });
    const { container } = render(BookmarkFrame, { id: 3 });

    await vi.waitFor(() => expect(container.querySelector('iframe')).not.toBeNull());
    const frame = container.querySelector('iframe') as HTMLIFrameElement;
    expect(frame.getAttribute('allow')).toBe('publickey-credentials-get');
    expect(frame.getAttribute('sandbox')).toBe('allow-scripts');
  });

  it('shows no frame for a bookmark that opens elsewhere or that the person does not see', async () => {
    stubApi({ 'GET plugins/bookmark/page': PAGE });
    const { container, unmount } = render(BookmarkFrame, { id: 1 });
    expect(await screen.findByText('You have no bookmark that opens here.')).toBeTruthy();
    expect(container.querySelector('iframe')).toBeNull();
    unmount();

    render(BookmarkFrame, { id: 99 });
    expect(await screen.findByText('You have no bookmark that opens here.')).toBeTruthy();
  });
});

describe('BookmarksEditor', () => {
  it('lists the bookmarks and adds one with the fields of the form', async () => {
    const sent = stubApi({
      'GET plugins/bookmark/tabs': { data: LISTS },
      'POST plugins/bookmark/tabs': { message: 'Tab added' },
    });
    const ondone = vi.fn();
    render(BookmarksEditor, { ondone });

    const table = await screen.findByRole('table', { name: 'Bookmarks' });
    expect(table.textContent).toContain('Wiki');
    expect(table.textContent).toContain('Work');

    await fireEvent.click(screen.getByRole('button', { name: 'Add a bookmark' }));
    const dialog = await screen.findByRole('dialog', { hidden: true });
    await fireEvent.input(within(dialog).getByLabelText('Name'), { target: { value: 'News' } });
    await fireEvent.input(within(dialog).getByLabelText('Address'), {
      target: { value: 'https://news.example.com' },
    });
    await fireEvent.submit(dialog.querySelector('form') as HTMLFormElement);

    await vi.waitFor(() => expect(ondone).toHaveBeenCalledWith('The bookmark is added.'));
    expect(sent.find((request) => request.method === 'POST')?.body).toEqual({
      name: 'News',
      url: 'https://news.example.com',
      image: '',
      // The default category, and everybody.
      category_id: 1,
      group_id: 999,
      background_color: '#1f2937',
      text_color: '#ffffff',
      enabled: 1,
      // A new bookmark opens a new browser tab, as in PHP.
      target: 'new-tab',
    });
  });

  it('offers where the bookmark opens, and keeps the place of a bookmark', async () => {
    const lists = {
      ...LISTS,
      tabs: [{ ...LISTS.tabs[0], target: 'same-tab' }],
    };
    const sent = stubApi({
      'GET plugins/bookmark/tabs': { data: lists },
      'PUT plugins/bookmark/tabs/5': { message: 'Tab info updated' },
    });
    render(BookmarksEditor, { ondone: vi.fn() });

    await fireEvent.click(await screen.findByRole('button', { name: 'Change Wiki' }));
    const dialog = await screen.findByRole('dialog', { hidden: true });
    const opens = within(dialog).getByLabelText<HTMLSelectElement>('Opens');
    expect([...opens.options].map((option) => [option.value, option.text])).toEqual([
      ['new-tab', 'In a new browser tab'],
      ['same-tab', 'In the same browser tab'],
      ['organizr', 'Inside Organizr'],
    ]);
    expect(opens.value).toBe('same-tab');
    await fireEvent.change(opens, { target: { value: 'organizr' } });
    await fireEvent.submit(dialog.querySelector('form') as HTMLFormElement);

    await vi.waitFor(() =>
      expect(sent.find((request) => request.method === 'PUT')?.body).toMatchObject({
        target: 'organizr',
      }),
    );
  });

  it('changes a bookmark, and shows why the server refused the change', async () => {
    const sent = stubApi({
      'GET plugins/bookmark/tabs': { data: LISTS },
      'PUT plugins/bookmark/tabs/5': { status: 409, message: 'Tab name: Home is already taken' },
    });
    render(BookmarksEditor, { ondone: vi.fn() });

    await fireEvent.click(await screen.findByRole('button', { name: 'Change Wiki' }));
    const dialog = await screen.findByRole('dialog', { hidden: true });
    const name = within(dialog).getByLabelText<HTMLInputElement>('Name');
    expect(name.value).toBe('Wiki');
    await fireEvent.input(name, { target: { value: 'Home' } });
    await fireEvent.submit(dialog.querySelector('form') as HTMLFormElement);

    expect((await within(dialog).findByRole('alert', { hidden: true })).textContent).toContain(
      'Tab name: Home is already taken',
    );
    const body = sent.find((request) => request.method === 'PUT')?.body as Record<string, unknown>;
    expect(body.name).toBe('Home');
    expect(body.group_id).toBe(4);
  });

  it('retries only the list when a saved category cannot be refreshed', async () => {
    let reads = 0;
    const sent = stubApi({
      'GET plugins/bookmark/tabs': () =>
        ++reads === 2 ? { status: 503, message: 'Unavailable' } : { data: LISTS },
      'POST plugins/bookmark/categories': { message: 'Category added' },
    });
    const ondone = vi.fn();
    render(BookmarksEditor, { ondone });
    await fireEvent.input(await screen.findByLabelText('Name of a new category'), {
      target: { value: 'Travel' },
    });
    await fireEvent.click(screen.getByRole('button', { name: 'Add a category' }));
    const alert = await screen.findByRole('alert');
    expect(alert.textContent).toContain('The change was saved');
    expect(alert.textContent).toContain('Unavailable');
    expect(ondone).not.toHaveBeenCalled();
    await fireEvent.click(screen.getByRole('button', { name: 'Reload bookmarks' }));
    expect((await screen.findByLabelText<HTMLInputElement>('Name of a new category')).value).toBe(
      '',
    );
    expect(screen.queryByRole('alert')).toBeNull();
    expect(sent.filter((request) => request.method === 'POST')).toHaveLength(1);
  });

  it('manages the categories and makes the tab of the menu', async () => {
    const sent = stubApi({
      'GET plugins/bookmark/tabs': { data: LISTS },
      'POST plugins/bookmark/categories': { message: 'Category added' },
      'PUT plugins/bookmark/categories/2': { message: 'Category info updated' },
      'DELETE plugins/bookmark/categories/2': { status: 204 },
      'GET plugins/bookmark/setup/tab': { message: 'Tab created' },
      'DELETE plugins/bookmark/tabs/5': { status: 204 },
    });
    const ondone = vi.fn();
    render(BookmarksEditor, { ondone });

    await fireEvent.input(await screen.findByLabelText('Name of a new category'), {
      target: { value: 'Travel' },
    });
    await fireEvent.click(screen.getByRole('button', { name: 'Add a category' }));
    await vi.waitFor(() => expect(ondone).toHaveBeenCalledWith('The category is added.'));
    await fireEvent.click(screen.getByRole('button', { name: 'Make Home the default' }));
    await vi.waitFor(() => expect(ondone).toHaveBeenCalledWith('The default category is changed.'));
    await fireEvent.click(screen.getByRole('button', { name: 'Delete the category Home' }));
    await vi.waitFor(() => expect(ondone).toHaveBeenCalledWith('The category is deleted.'));
    await fireEvent.click(screen.getByRole('button', { name: 'Make the tab Bookmarks' }));
    await vi.waitFor(() => expect(ondone).toHaveBeenCalledWith('The menu has the tab Bookmarks.'));
    await fireEvent.click(screen.getByRole('button', { name: 'Delete Wiki' }));
    await vi.waitFor(() => expect(ondone).toHaveBeenCalledWith('The bookmark is deleted.'));

    const changes = sent
      .filter((request) => request.method !== 'GET' || request.path.includes('setup'))
      .map((request) => `${request.method} ${request.path}`);
    expect(changes).toEqual([
      'POST plugins/bookmark/categories',
      'PUT plugins/bookmark/categories/2',
      'DELETE plugins/bookmark/categories/2',
      'GET plugins/bookmark/setup/tab',
      'DELETE plugins/bookmark/tabs/5',
    ]);
    expect(sent.find((request) => request.path === 'plugins/bookmark/categories')?.body).toEqual({
      category: 'Travel',
    });
  });

  it('moves a category with the arrow keys on its grip and sends every place', async () => {
    const sent = stubApi({
      'GET plugins/bookmark/tabs': { data: LISTS },
      'PUT plugins/bookmark/categories': { message: 'Category Order updated' },
    });
    const ondone = vi.fn();
    render(BookmarksEditor, { ondone });

    // The first category goes no further up.
    await fireEvent.keyDown(await screen.findByRole('button', { name: 'Move Work' }), {
      key: 'ArrowUp',
    });
    expect(sent.filter((request) => request.method === 'PUT')).toEqual([]);

    await fireEvent.keyDown(screen.getByRole('button', { name: 'Move Home' }), { key: 'ArrowUp' });
    await vi.waitFor(() => expect(ondone).toHaveBeenCalledWith('The order is changed.'));
    expect(sent.find((request) => request.method === 'PUT')?.body).toEqual([
      { id: 2, order: 1 },
      { id: 1, order: 2 },
    ]);
  });

  it('ignores matching ids in another list and cancels an unfinished drag on unmount', async () => {
    const sent = stubApi({
      'GET plugins/bookmark/tabs': {
        data: {
          ...LISTS,
          tabs: [...LISTS.tabs, { ...LISTS.tabs[0], id: 2, order: 2, name: 'Mail' }],
        },
      },
    });
    const { unmount } = render(BookmarksEditor, { ondone: vi.fn() });
    const grip = await screen.findByRole('button', { name: 'Move Wiki' });
    const target = (name: string) => screen.getByRole('button', { name: `Move ${name}` });
    const pointer = { pointerId: 1, button: 0 };
    try {
      document.elementFromPoint = vi.fn(() => target('Home'));
      await fireEvent.pointerDown(grip, pointer);
      await fireEvent.pointerMove(grip, pointer);
      await fireEvent.pointerUp(grip, pointer);
      expect(sent).toHaveLength(1);
      document.elementFromPoint = vi.fn(() => target('Mail'));
      await fireEvent.pointerDown(grip, pointer);
      await fireEvent.pointerMove(grip, pointer);
      unmount();
      await fireEvent.pointerUp(window, pointer);
      expect(sent).toHaveLength(1);
    } finally {
      Reflect.deleteProperty(document, 'elementFromPoint');
    }
  });

  it('drags a bookmark by its grip onto another row and sends every place', async () => {
    const lists = {
      ...LISTS,
      tabs: [
        LISTS.tabs[0],
        { ...LISTS.tabs[0], id: 6, order: 2, name: 'Mail' },
        { ...LISTS.tabs[0], id: 7, order: 3, name: 'News' },
      ],
    };
    const sent = stubApi({
      'GET plugins/bookmark/tabs': { data: lists },
      'PUT plugins/bookmark/tabs': { message: 'Tab Order updated' },
    });
    render(BookmarksEditor, { ondone: vi.fn() });

    const grip = await screen.findByRole('button', { name: 'Move News' });
    const row = (name: string) =>
      screen.getByRole('button', { name: `Move ${name}` }).closest('tr') as HTMLElement;
    // The test page has no layout, so the row under the pointer is named here.
    document.elementFromPoint = vi.fn(() => row('Wiki'));
    await fireEvent.pointerDown(grip, { pointerType: 'mouse', pointerId: 1, button: 0 });
    await fireEvent.pointerMove(grip, { pointerType: 'mouse', pointerId: 1 });
    await fireEvent.pointerUp(grip, { pointerType: 'mouse', pointerId: 1 });

    await vi.waitFor(() =>
      expect(sent.find((request) => request.method === 'PUT')?.body).toEqual([
        { id: 7, order: 1 },
        { id: 5, order: 2 },
        { id: 6, order: 3 },
      ]),
    );
    Reflect.deleteProperty(document, 'elementFromPoint');
  });
});
