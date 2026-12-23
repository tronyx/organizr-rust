import { cleanup, fireEvent, render, screen, within } from '@testing-library/svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { keptSettings } from '../lib/keptSettings.svelte';
import { stubApi } from '../test-helpers';
import SettingsLayer from './SettingsLayer.svelte';

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

/** Shows the page General of the settings in the kept layer. */
async function showGeneral() {
  stubApi({
    'GET tabs': { data: { tabs: [], categories: [], groups: [] } },
    'GET users': { data: [] },
    'GET groups': { data: [] },
    'GET config': { data: { defaultSettingsTab: '5' } },
    'GET status': { data: { action: 'launch', database: 'sqlite' } },
  });
  const view = render(SettingsLayer, { section: 'general', shown: true });
  await screen.findByRole('button', { name: 'Save' });
  return view;
}

function chosenTab(): string | null | undefined {
  const tabs = screen.getByRole('tablist', { name: 'General', hidden: true });
  return within(tabs)
    .getAllByRole('tab', { hidden: true })
    .find((tab) => tab.getAttribute('aria-selected') === 'true')?.textContent;
}

describe('SettingsLayer', () => {
  it('keeps the settings as they were behind another page, as PHP Organizr does (issue #49)', async () => {
    const view = await showGeneral();
    const layer = view.container.firstElementChild as HTMLElement;
    await fireEvent.click(screen.getByRole('tab', { name: 'Database' }));
    expect(chosenTab()).toContain('Database');
    expect(keptSettings.element).toBe(layer);
    expect(keptSettings.hidden).toBe(false);

    await view.rerender({ section: 'general', shown: false });
    expect(layer.inert).toBe(true);
    expect(layer).toHaveClass('org-frame-away');
    expect(keptSettings.hidden).toBe(true);

    await view.rerender({ section: 'general', shown: true });
    expect(layer.inert).toBe(false);
    expect(layer).not.toHaveClass('org-frame-away');
    expect(chosenTab()).toContain('Database');
  });

  it('closes a dialog of the settings when another page takes their place', async () => {
    const view = await showGeneral();
    const layer = view.container.firstElementChild as HTMLElement;
    const dialog = document.createElement('dialog');
    const closed = vi.fn();
    dialog.addEventListener('close', closed);
    layer.append(dialog);
    dialog.setAttribute('open', '');
    dialog.close = vi.fn(() => {
      dialog.removeAttribute('open');
      dialog.dispatchEvent(new Event('close'));
    });

    await view.rerender({ section: 'general', shown: false });
    expect(dialog.close).toHaveBeenCalledOnce();
    expect(closed).toHaveBeenCalledOnce();
  });

  it('lets go of its element when it leaves the page', async () => {
    const view = await showGeneral();
    view.unmount();
    expect(keptSettings.element).toBeUndefined();
    expect(keptSettings.hidden).toBe(false);
  });
});
