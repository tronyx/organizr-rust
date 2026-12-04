import { fireEvent, render, screen, within } from '@testing-library/svelte';
import { describe, expect, it } from 'vitest';

import { stubApi } from '../../test-helpers';
import Downloaders from './Downloaders.svelte';
import Shelfmark from './Shelfmark.svelte';

const ACTIVITY = {
  downloads: [
    {
      title: 'Dune',
      status: 'Downloading from [link]',
      state: 'downloading',
      size: '2.4 MB',
      source: 'Libgen',
      progress: 47,
    },
    {
      title: 'Ulysses',
      status: 'No source had the book',
      state: 'error',
      size: '',
      source: '',
      progress: 0,
    },
    {
      title: 'Emma',
      status: 'Complete',
      state: 'complete',
      size: '845.0 kB',
      source: '',
      progress: 100,
    },
  ],
  requests: [
    { title: 'Persuasion', author: 'Jane Austen', status: 'pending', type: 'ebook' },
    { title: 'Beloved', author: 'Toni Morrison', status: 'rejected', type: 'audiobook' },
    { title: 'Emma', author: 'Jane Austen', status: 'fulfilled', type: 'ebook' },
  ],
  badge: 2,
  showType: true,
};

describe('Shelfmark', () => {
  it('shows the downloads with their state, size, source and bar', async () => {
    stubApi({ 'GET homepage/shelfmark/activity': { data: ACTIVITY } });
    render(Shelfmark);

    const table = await screen.findByRole('table', { name: 'Downloads of Shelfmark' });
    const rows = within(table).getAllByRole('row');
    expect(rows).toHaveLength(4);
    expect(rows[1]?.textContent).toContain('Dune');
    expect(rows[1]?.textContent).toContain('Downloading from [link]');
    expect(rows[1]?.textContent).toContain('2.4 MB');
    expect(within(rows[1] as HTMLElement).getByText('Libgen').className).toContain(
      'org-queue-label',
    );
    const bars = within(table).getAllByRole('progressbar');
    expect(bars.map((bar) => bar.getAttribute('aria-valuenow'))).toEqual(['47', '0', '100']);
    // Red for an error, green when complete, the info color otherwise.
    expect(bars[0]?.className).toContain('org-tone-info');
    expect(bars[1]?.className).toContain('org-tone-error');
    expect(bars[2]?.className).toContain('org-tone-success');
    // The number of the item, for assistive tools.
    expect(screen.getByText('Downloads of Shelfmark: 2')).toBeTruthy();
  });

  it('shows the requests with a colored status and their type', async () => {
    stubApi({ 'GET homepage/shelfmark/activity': { data: ACTIVITY } });
    render(Shelfmark);

    await screen.findByRole('table', { name: 'Downloads of Shelfmark' });
    await fireEvent.click(screen.getByRole('tab', { name: 'Requests' }));
    const table = screen.getByRole('table', { name: 'Requests of Shelfmark' });
    expect(within(table).getByRole('columnheader', { name: 'Type' })).toBeTruthy();
    const rows = within(table).getAllByRole('row');
    expect(rows[1]?.textContent).toContain('Persuasion');
    expect(rows[1]?.textContent).toContain('Jane Austen');
    expect(rows[1]?.textContent).toContain('Ebook');
    expect(within(table).getByText('Pending').className).toContain('org-tone-warning');
    expect(within(table).getByText('Rejected').className).toContain('org-tone-error');
    expect(within(table).getByText('Fulfilled').className).toContain('org-tone-success');
  });

  it('leaves out the type when its setting is off', async () => {
    stubApi({
      'GET homepage/shelfmark/activity': {
        data: {
          ...ACTIVITY,
          showType: false,
          requests: [{ title: 'Persuasion', author: 'Jane Austen', status: 'pending' }],
        },
      },
    });
    render(Shelfmark);

    await screen.findByRole('table', { name: 'Downloads of Shelfmark' });
    await fireEvent.click(screen.getByRole('tab', { name: 'Requests' }));
    const table = screen.getByRole('table', { name: 'Requests of Shelfmark' });
    expect(within(table).queryByRole('columnheader', { name: 'Type' })).toBeNull();
    expect(within(table).getAllByRole('columnheader')).toHaveLength(3);
  });

  it('says so when there are no downloads and no requests', async () => {
    stubApi({
      'GET homepage/shelfmark/activity': {
        data: { downloads: [], requests: [], badge: 0, showType: true },
      },
    });
    render(Shelfmark);

    expect(await screen.findByText('Nothing in queue')).toBeTruthy();
    await fireEvent.click(screen.getByRole('tab', { name: 'Requests' }));
    expect(screen.getByText('No requests')).toBeTruthy();
    expect(screen.queryByRole('table')).toBeNull();
  });

  it('shows the error of the server', async () => {
    stubApi({
      'GET homepage/shelfmark/activity': {
        status: 500,
        message: 'Could not reach Shelfmark: the server refused the connection',
      },
    });
    render(Shelfmark);

    const alert = await screen.findByRole('alert');
    expect(alert.textContent).toContain('Shelfmark: Could not reach Shelfmark');
  });

  it('gives its number to the tab of the combined downloader', async () => {
    stubApi({ 'GET homepage/shelfmark/activity': { data: { ...ACTIVITY, badge: 5 } } });
    render(Downloaders, { members: ['shelfmark'] });

    expect(await screen.findByRole('tab', { name: 'Shelfmark: 5' })).toBeTruthy();
    // In the combined item it keeps its tabs Downloads and Requests.
    expect(screen.getByRole('tab', { name: 'Downloads' })).toBeTruthy();
    expect(screen.getByRole('tab', { name: 'Requests' })).toBeTruthy();
  });
});
