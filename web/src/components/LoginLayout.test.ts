import { render, screen } from '@testing-library/svelte';
import { createRawSnippet } from 'svelte';
import { describe, expect, it } from 'vitest';

import { session } from '../lib/session.svelte';
import { stubApi } from '../test-helpers';
import LoginLayout from './LoginLayout.svelte';

const form = createRawSnippet(() => ({ render: () => '<p>The form</p>' }));

async function loadLaunch(minimalLoginScreen: boolean) {
  stubApi({
    'GET launch': {
      data: {
        user: { username: 'guest', group: 'Guest', groupID: 999, loggedin: false },
        tabs: [],
        categories: [],
        plugins: { includes: {} },
        appearance: { title: 'Organizr', loginWallpaper: 'data/userTabs/clouds.png' },
        settings: {
          sso: { plex: { oAuthEnabled: false } },
          homepage: { refresh: {}, options: {} },
          misc: { minimalLoginScreen, unsortedTabs: 'top', uuid: 'x' },
          ping: {},
        },
        status: { status: 'ok' },
      },
    },
  });
  await session.load();
}

describe('LoginLayout', () => {
  it('shows the wallpaper behind the panel of the login', async () => {
    await loadLaunch(false);
    render(LoginLayout, { children: form });

    expect(screen.getByRole('main')).toHaveStyle({
      backgroundImage: "url('data/userTabs/clouds.png')",
    });
  });

  it('shows the wallpaper behind the minimal login screen too, as PHP does (issue #9)', async () => {
    await loadLaunch(true);
    render(LoginLayout, { children: form });

    const main = screen.getByRole('main');
    expect(main).toHaveClass('org-login-minimal');
    expect(main).toHaveStyle({ backgroundImage: "url('data/userTabs/clouds.png')" });
  });
});
