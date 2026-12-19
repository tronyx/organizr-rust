import { fireEvent, render, screen } from '@testing-library/svelte';
import { describe, expect, it, vi } from 'vitest';

import { stubApi } from '../../test-helpers';
import TabDialog from './TabDialog.svelte';

function open() {
  render(TabDialog, {
    tab: null,
    categories: [],
    groups: [],
    onsave: async () => null,
    onclose: () => {},
  });
}

describe('the frame test of the tab dialog', () => {
  it('needs an address', async () => {
    stubApi({ 'GET page-files': { data: [] } });
    open();
    const button = (await screen.findByRole('button', {
      name: 'Test the tab',
    })) as HTMLButtonElement;
    expect(button.disabled).toBe(true);
  });

  it('sends the address in the form, and says that the page can show inside Organizr', async () => {
    const sent = stubApi({
      'GET page-files': { data: [] },
      'POST test/iframe': { message: 'URL approved for iFrame' },
    });
    open();
    await fireEvent.input(screen.getByLabelText('Address'), {
      target: { value: 'https://sonarr.example.com' },
    });
    await fireEvent.click(screen.getByRole('button', { name: 'Test the tab' }));

    expect((await screen.findByRole('status')).textContent).toContain(
      'The page can show inside Organizr.',
    );
    expect(sent.filter((request) => request.method === 'POST')).toEqual([
      { method: 'POST', path: 'test/iframe', body: { url: 'https://sonarr.example.com' } },
    ]);
  });

  it('tells to open the tab in a new window when the page refuses frames', async () => {
    stubApi({
      'GET page-files': { data: [] },
      'POST test/iframe': { status: 409, message: 'URL failed approval for iFrame' },
    });
    open();
    await fireEvent.input(screen.getByLabelText('Address'), {
      target: { value: 'https://bank.example.com' },
    });
    await fireEvent.click(screen.getByRole('button', { name: 'Test the tab' }));

    expect((await screen.findByRole('alert')).textContent).toContain(
      'Let the tab open in a new window.',
    );
  });
});

describe('the pages of the data folder (issue #44)', () => {
  it('offers each HTML page as an address under /pages/', async () => {
    stubApi({ 'GET page-files': { data: ['news.html', 'my page.htm'] } });
    open();
    const field = screen.getByLabelText('Address') as HTMLInputElement;
    await vi.waitFor(() => expect(field.getAttribute('list')).toBe('tab-page-files'));

    const options = [...document.querySelectorAll('#tab-page-files option')].map((option) => [
      (option as HTMLOptionElement).value,
      option.textContent,
    ]);
    expect(options).toEqual([
      ['/pages/news.html', 'news.html'],
      ['/pages/my%20page.htm', 'my page.htm'],
    ]);
    expect(screen.getByText(/HTML pages of the folder/)).toBeTruthy();
  });

  it('keeps a plain field when there are no pages or the list fails', async () => {
    const sent = stubApi({ 'GET page-files': { status: 401, message: 'Not Authorized' } });
    open();
    await vi.waitFor(() => expect(sent.length).toBe(1));
    const field = screen.getByLabelText('Address') as HTMLInputElement;
    expect(field.hasAttribute('list')).toBe(false);
    expect(document.querySelector('#tab-page-files')).toBeNull();
    expect(screen.queryByText(/HTML pages of the folder/)).toBeNull();
  });
});
