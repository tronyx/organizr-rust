import { fireEvent, render, screen, within } from '@testing-library/svelte';
import { createRawSnippet } from 'svelte';
import { describe, expect, it } from 'vitest';

import { session } from '../lib/session.svelte';
import { stubApi } from '../test-helpers';
import Shell from './Shell.svelte';

const page = createRawSnippet(() => ({ render: () => '<p>The page</p>' }));

describe('Shell', () => {
  it('the_user_menu_look_entry_opens_the_picker', async () => {
    stubApi({
      'GET launch': {
        data: {
          user: {
            username: 'robin',
            group: 'Admin',
            groupID: 1,
            email: null,
            image: null,
            userID: 5,
            loggedin: true,
            locked: 0,
          },
          look: { layout: 'og', theme: 'Organizr', colorSet: 'dark', source: 'default' },
          tabs: [],
          categories: [],
          plugins: { includes: {} },
          appearance: { title: 'My Organizr', useLogo: false },
          settings: {
            sso: { plex: { oAuthEnabled: false } },
            homepage: { refresh: {}, options: {} },
            misc: { checkForUpdate: false },
            ping: { auth: 999, adminRefresh: 60000, everyoneRefresh: 60000 },
          },
          status: { status: 'ok' },
        },
      },
    });
    await session.load();
    render(Shell, { shown: undefined, children: page });

    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    const menu = screen.getByLabelText('Menu of the user').closest('details');
    await fireEvent.click(within(menu as HTMLElement).getByRole('button', { name: 'Look' }));

    const dialog = await screen.findByRole('dialog');
    expect(within(dialog).getByRole('radio', { name: 'OG Organizr' })).toBeChecked();
    // The themes are radios, the one of the look checked.
    const themes = within(dialog).getByRole('group', { name: 'Theme' });
    expect(within(themes).getByRole('radio', { name: 'Organizr' })).toBeChecked();
    expect(within(themes).getByRole('radio', { name: 'Nord' })).not.toBeChecked();
  });

  it('the_user_menu_opens_the_debug_area_for_the_groups_of_debug_area_auth', async () => {
    stubApi({
      'GET launch': {
        data: {
          user: {
            username: 'robin',
            group: 'Admin',
            groupID: 1,
            userID: 5,
            loggedin: true,
            locked: 0,
          },
          look: { layout: 'og', theme: 'Organizr', colorSet: 'dark', source: 'default' },
          tabs: [],
          categories: [],
          plugins: { includes: {} },
          appearance: { title: 'My Organizr', useLogo: false },
          settings: {
            sso: { plex: { oAuthEnabled: false } },
            homepage: { refresh: {}, options: {} },
            misc: { checkForUpdate: false, debugArea: true },
            user: { ip: '10.0.0.4' },
            ping: { auth: 999, adminRefresh: 60000, everyoneRefresh: 60000 },
          },
          status: { status: 'ok' },
        },
      },
    });
    await session.load();
    render(Shell, { shown: undefined, children: page });

    const menu = screen.getByLabelText('Menu of the user').closest('details');
    await fireEvent.click(within(menu as HTMLElement).getByRole('button', { name: 'Debug Area' }));

    const dialog = await screen.findByRole('dialog', { name: 'Debug Area' });
    expect(within(dialog).getByRole('cell', { name: '10.0.0.4' })).toBeInTheDocument();
  });

  it('the_guest_menu_offers_the_invite_code_when_invites_are_on', async () => {
    stubApi({
      'GET launch': {
        data: {
          user: { username: 'guest', group: 'Guest', groupID: 999, loggedin: false },
          look: { layout: 'og', theme: 'Organizr', colorSet: 'dark', source: 'default' },
          tabs: [],
          categories: [],
          plugins: { includes: {}, 'INVITES-enabled': true },
          appearance: { title: 'My Organizr', useLogo: false },
          settings: {
            sso: { plex: { oAuthEnabled: false } },
            homepage: { refresh: {}, options: {} },
            misc: { checkForUpdate: false },
            ping: { auth: 999, adminRefresh: 60000, everyoneRefresh: 60000 },
          },
          status: { status: 'ok' },
        },
      },
    });
    await session.load();
    render(Shell, { shown: undefined, children: page });

    // As in PHP, the menu of the guest has the login and the invite code (issue #9).
    const menu = screen.getByLabelText('Menu of the guest').closest('details') as HTMLElement;
    expect(within(menu).getByRole('link', { name: 'Login/Register' })).toHaveAttribute(
      'href',
      '#/login',
    );
    expect(within(menu).getByRole('link', { name: 'Use Invite Code' })).toHaveAttribute(
      'href',
      '#/invite',
    );
  });
});
