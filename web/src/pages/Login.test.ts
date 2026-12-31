import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import { browser, NO_REDIRECT } from '../lib/oidc';
import { plexToken } from '../lib/plexLogin';
import { PAGES, router } from '../lib/route.svelte';
import { session } from '../lib/session.svelte';
import { stubApi } from '../test-helpers';
import Login from './Login.svelte';

// The login at Plex itself happens in another window, at plex.tv.
vi.mock('../lib/plexLogin', () => ({ plexToken: vi.fn() }));

const LAUNCH = {
  'GET launch': {
    data: {
      categories: [],
      tabs: [],
      user: { username: 'zoe', group: 'User', groupID: 4, loggedin: true },
      version: '0.1.0',
      appearance: { title: 'Organizr' },
      plugins: {},
      settings: {
        sso: { plex: { oAuthEnabled: false } },
        homepage: { refresh: {}, options: { healthChecksTags: '' } },
        misc: { unsortedTabs: 'top', uuid: 'made-up-install-id' },
        ping: { auth: '1', adminRefresh: '60000', everyoneRefresh: '600000' },
      },
      status: { status: 'ok' },
    },
  },
};

async function fillIn(username: string, password: string) {
  await fireEvent.input(screen.getByLabelText('User name or e-mail address'), {
    target: { value: username },
  });
  await fireEvent.input(screen.getByLabelText('Password'), { target: { value: password } });
}

describe('Login', () => {
  beforeEach(() => {
    router.go(PAGES.login);
  });

  it('sends the name and the password, and then goes to the start', async () => {
    const sent = stubApi({ ...LAUNCH, 'POST login': {} });
    render(Login);
    await fillIn('zoe', 'the password');

    await fireEvent.click(screen.getByRole('button', { name: 'Log in' }));

    await waitFor(() => expect(router.route).toEqual({ page: 'home' }));
    expect(sent[0]).toEqual({
      method: 'POST',
      path: 'login',
      body: { username: 'zoe', password: 'the password' },
    });
    // The interface asks who the caller is now.
    expect(sent[1]?.path).toBe('launch');
  });

  it('asks the server to remember the login only when the box is ticked', async () => {
    const sent = stubApi({ ...LAUNCH, 'POST login': {} });
    render(Login);
    await fillIn('zoe', 'the password');
    await fireEvent.click(screen.getByLabelText('Stay logged in on this device'));

    await fireEvent.click(screen.getByRole('button', { name: 'Log in' }));

    await waitFor(() => expect(sent).toHaveLength(2));
    expect(sent[0]?.body).toEqual({ username: 'zoe', password: 'the password', remember: true });
  });

  it('shows why the server refused the login, and stays on the page', async () => {
    const sent = stubApi({ 'POST login': { status: 401, message: 'User credentials incorrect' } });
    render(Login);
    await fillIn('zoe', 'not the password');

    await fireEvent.click(screen.getByRole('button', { name: 'Log in' }));

    expect(await screen.findByRole('alert')).toHaveTextContent('User credentials incorrect');
    expect(router.route).toEqual({ page: 'login' });
    expect(sent).toHaveLength(1);
    expect(screen.getByRole('button', { name: 'Log in' })).toBeEnabled();
  });

  it('asks for the code of a second factor when the server needs one', async () => {
    let logins = 0;
    const sent = stubApi({
      ...LAUNCH,
      'POST login': (request) => {
        logins += 1;
        const body = request.body as { tfaCode?: string };
        if (body.tfaCode === undefined) {
          return { status: 422, result: 'warning', message: '2FA Code Needed' };
        }
        return body.tfaCode === '123456'
          ? { message: 'Verification code verified' }
          : { status: 422, message: 'Wrong 2FA' };
      },
    });
    render(Login);
    await fillIn('zoe', 'the password');
    expect(screen.queryByLabelText('Code from your authenticator app')).not.toBeInTheDocument();

    await fireEvent.click(screen.getByRole('button', { name: 'Log in' }));

    // No error: the page asks for the code, on its own, and says the password was right
    // (issue #8).
    const code = await screen.findByLabelText('Code from your authenticator app');
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
    expect(screen.getByRole('status')).toHaveTextContent('Your name and password are right.');
    expect(screen.queryByLabelText('Password')).not.toBeInTheDocument();
    expect(screen.queryByLabelText('User name or e-mail address')).not.toBeInTheDocument();
    expect(screen.queryByRole('link', { name: 'Make an account' })).not.toBeInTheDocument();

    await fireEvent.input(code, { target: { value: '000000' } });
    await fireEvent.click(screen.getByRole('button', { name: 'Log in' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('This code is not right.');
    expect(code).toHaveValue('');

    await fireEvent.input(code, { target: { value: '123456' } });
    await fireEvent.click(screen.getByRole('button', { name: 'Log in' }));

    await waitFor(() => expect(router.route).toEqual({ page: 'home' }));
    expect(logins).toBe(3);
    expect(sent[2]?.body).toEqual({ username: 'zoe', password: 'the password', tfaCode: '123456' });
  });

  it('goes back from the code to the name and password', async () => {
    stubApi({
      ...LAUNCH,
      'POST login': { status: 422, result: 'warning', message: '2FA Code Needed' },
    });
    render(Login);
    await fillIn('zoe', 'the password');
    await fireEvent.click(screen.getByRole('button', { name: 'Log in' }));
    await screen.findByLabelText('Code from your authenticator app');

    await fireEvent.click(screen.getByRole('button', { name: 'Back' }));

    expect(screen.queryByLabelText('Code from your authenticator app')).not.toBeInTheDocument();
    expect(screen.getByLabelText('User name or e-mail address')).toHaveValue('zoe');
    expect(screen.getByLabelText('Password')).toHaveValue('the password');
  });

  it('offers a new password by e-mail only when the server sends e-mails', async () => {
    const launch = (plugins: Record<string, unknown>) => ({
      'GET launch': { data: { ...LAUNCH['GET launch'].data, user: null, plugins } },
    });

    stubApi(launch({ 'PHPMAILER-enabled': false }));
    await session.load();
    const { unmount } = render(Login);
    expect(screen.queryByRole('link', { name: 'Forgot your password?' })).not.toBeInTheDocument();
    unmount();

    stubApi(launch({ 'PHPMAILER-enabled': true }));
    await session.load();
    render(Login);
    expect(screen.getByRole('link', { name: 'Forgot your password?' })).toHaveAttribute(
      'href',
      PAGES.recover,
    );
  });

  /** Shows the login page as a guest, with these plugins and switches of the login page. */
  async function showAsGuest(plugins: Record<string, unknown>, login: Record<string, unknown>) {
    const launch = LAUNCH['GET launch'].data;
    const settings = { ...launch.settings, login };
    stubApi({ 'GET launch': { data: { ...launch, user: null, plugins, settings } } });
    await session.load();
    return render(Login);
  }

  it('starts the box to stay logged in as the Remember Me setting says', async () => {
    const box = () => screen.getByLabelText('Stay logged in on this device');
    const on = await showAsGuest({}, { rememberMe: true });
    expect(box()).toBeChecked();
    on.unmount();

    await showAsGuest({}, { rememberMe: false });
    expect(box()).not.toBeChecked();
  });

  it('remembers a login with Plex unless the person clears the box', async () => {
    vi.mocked(plexToken).mockResolvedValue('made-up-plex-token');
    vi.spyOn(window, 'open').mockReturnValue({} as Window);
    const launch = LAUNCH['GET launch'].data;
    const settings = {
      ...launch.settings,
      sso: { plex: { oAuthEnabled: true } },
      login: { rememberMe: true },
    };
    const answers = {
      'GET launch': { data: { ...launch, user: null, settings } },
      'POST login': {},
    };
    const plex = { oAuth: 'made-up-plex-token', oAuthType: 'plex' };

    let sent = stubApi(answers);
    await session.load();
    const shown = render(Login);
    await fireEvent.click(screen.getByRole('button', { name: 'Log in with Plex' }));
    await waitFor(() => expect(sent).toHaveLength(3));
    expect(sent[1]?.body).toEqual({ ...plex, remember: true });
    shown.unmount();

    sent = stubApi(answers);
    render(Login);
    await fireEvent.click(screen.getByLabelText('Stay logged in on this device'));
    await fireEvent.click(screen.getByRole('button', { name: 'Log in with Plex' }));
    await waitFor(() => expect(sent).toHaveLength(2));
    expect(sent[0]?.body).toEqual(plex);
  });

  it('hides the links that the settings switch off (issue #9)', async () => {
    const mail = { 'PHPMAILER-enabled': true };
    const shown = await showAsGuest(mail, { hideRegistration: false, disableRecoverPass: false });
    expect(screen.getByRole('link', { name: 'Forgot your password?' })).toBeInTheDocument();
    expect(screen.getByRole('link', { name: 'Make an account' })).toBeInTheDocument();
    shown.unmount();

    await showAsGuest(mail, { hideRegistration: true, disableRecoverPass: true });
    expect(screen.queryByRole('link', { name: 'Forgot your password?' })).not.toBeInTheDocument();
    expect(screen.queryByRole('link', { name: 'Make an account' })).not.toBeInTheDocument();
  });

  it('leaves the invite code to the menu of the guest, as PHP does (issue #9)', async () => {
    await showAsGuest({ 'INVITES-enabled': true }, {});
    expect(screen.queryByRole('link', { name: /invite code/i })).not.toBeInTheDocument();
  });

  /** Shows the login page of an install with the OpenID Connect login of `oidc`. */
  async function showWithOidc(
    oidc: { enabled: boolean; autoRedirect: string; logoutURL: string },
    answers: Parameters<typeof stubApi>[0] = {},
  ) {
    const launch = LAUNCH['GET launch'].data;
    const data = { ...launch, user: null, settings: { ...launch.settings, login: { oidc } } };
    const sent = stubApi({ 'GET launch': { data }, ...answers });
    await session.load();
    render(Login);
    return sent;
  }

  it('offers a button for each provider that the server has switched on', async () => {
    const go = vi.spyOn(browser, 'go').mockImplementation(() => undefined);
    await showWithOidc(
      { enabled: true, autoRedirect: '', logoutURL: '' },
      {
        'GET oidc/providers': {
          data: {
            keycloak: { name: 'Company login', enabled: true },
            pocketid: { name: 'PocketID', enabled: true },
          },
        },
      },
    );

    const button = await screen.findByRole('link', { name: 'Log in with Company login' });
    expect(button.getAttribute('href')).toMatch(/\/api\/v2\/oidc\/keycloak\/authorize$/);
    expect(screen.getByRole('link', { name: 'Log in with PocketID' })).toBeInTheDocument();
    expect(go).not.toHaveBeenCalled();
    go.mockRestore();
  });

  it('asks for no providers while the login is switched off', async () => {
    const sent = await showWithOidc({ enabled: false, autoRedirect: '', logoutURL: '' });
    expect(sent.map((request) => request.path)).toEqual(['launch']);
    expect(screen.queryByRole('link', { name: /^Log in with/ })).not.toBeInTheDocument();
  });

  it('goes to the provider by itself, unless the address says #noredirect', async () => {
    const go = vi.spyOn(browser, 'go').mockImplementation(() => undefined);
    const oidc = { enabled: true, autoRedirect: 'keycloak', logoutURL: '' };
    const { unmount } = render(Login);
    unmount();
    await showWithOidc(oidc);
    expect(go).toHaveBeenCalledWith(expect.stringMatching(/\/api\/v2\/oidc\/keycloak\/authorize$/));
    cleanup();

    go.mockClear();
    window.location.hash = '#noredirect';
    await showWithOidc(oidc, { 'GET oidc/providers': { data: [] } });
    expect(go).not.toHaveBeenCalled();
    window.location.hash = '';
    cleanup();

    window.sessionStorage.setItem(NO_REDIRECT, '1');
    await showWithOidc(oidc, { 'GET oidc/providers': { data: [] } });
    expect(go).not.toHaveBeenCalled();
    window.sessionStorage.clear();
    go.mockRestore();
    // The next test starts without the settings of the redirect.
    session.launch = null;
  });

  /** Shows the login page of an install with or without the login through Plex. */
  async function showWithPlex(enabled: boolean, answers: Parameters<typeof stubApi>[0] = {}) {
    const launch = LAUNCH['GET launch'].data;
    const data = {
      ...launch,
      user: null,
      settings: { ...launch.settings, sso: { plex: { oAuthEnabled: enabled } } },
    };
    const sent = stubApi({ 'GET launch': { data }, ...answers });
    await session.load();
    render(Login);
    return sent;
  }

  it('offers the login with Plex only when the install has it switched on', async () => {
    const { unmount } = render(Login);
    await showWithPlex(false);
    expect(screen.queryByRole('button', { name: 'Log in with Plex' })).not.toBeInTheDocument();
    unmount();
  });

  it('logs in with the token that the window of Plex gave, without a password', async () => {
    const popup = { closed: false, close: vi.fn(), location: { href: '' } };
    const open = vi.spyOn(window, 'open').mockReturnValue(popup as unknown as Window);
    vi.mocked(plexToken).mockResolvedValue('made-up-plex-token');
    const sent = await showWithPlex(true, { 'POST login': {} });

    await fireEvent.click(screen.getByRole('button', { name: 'Log in with Plex' }));

    await waitFor(() => expect(router.route).toEqual({ page: 'home' }));
    expect(open).toHaveBeenCalledWith('', 'Plex-OAuth', 'width=600,height=700');
    // Plex gets the id and the name of this install.
    expect(vi.mocked(plexToken).mock.calls[0]?.[0]).toEqual({
      id: 'made-up-install-id',
      product: 'Organizr',
    });
    const login = sent.find((request) => request.path === 'login');
    expect(login?.body).toEqual({ oAuth: 'made-up-plex-token', oAuthType: 'plex' });
    open.mockRestore();
  });

  it('asks for the code of a second factor after Plex, and sends the token again', async () => {
    const popup = { closed: false, close: vi.fn(), location: { href: '' } };
    const open = vi.spyOn(window, 'open').mockReturnValue(popup as unknown as Window);
    vi.mocked(plexToken).mockResolvedValue('made-up-plex-token');
    const sent = await showWithPlex(true, {
      'POST login': (request) =>
        (request.body as { tfaCode?: string }).tfaCode === '123456'
          ? {}
          : { status: 422, result: 'warning', message: '2FA Code Needed' },
    });

    await fireEvent.click(screen.getByRole('button', { name: 'Log in with Plex' }));
    const code = await screen.findByLabelText('Code from your authenticator app');
    // The code stands on its own, and the page says that Plex took the login (issue #8).
    expect(screen.getByRole('status')).toHaveTextContent('The login with Plex worked.');
    expect(screen.queryByLabelText('Password')).not.toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Log in with Plex' })).not.toBeInTheDocument();
    await fireEvent.input(code, { target: { value: '123456' } });
    await fireEvent.submit(code.closest('form') as HTMLFormElement);

    await waitFor(() => expect(router.route).toEqual({ page: 'home' }));
    const logins = sent.filter((request) => request.path === 'login');
    expect(logins[1]?.body).toEqual({
      oAuth: 'made-up-plex-token',
      oAuthType: 'plex',
      tfaCode: '123456',
    });
    open.mockRestore();
  });

  it('says why the login with Plex did not work', async () => {
    const open = vi.spyOn(window, 'open').mockReturnValue(null);
    await showWithPlex(true);
    const button = screen.getByRole('button', { name: 'Log in with Plex' });

    // The browser did not open the window.
    await fireEvent.click(button);
    expect(await screen.findByRole('alert')).toHaveTextContent('Allow pop-up windows');

    // The person closed the window of Plex.
    const popup = { closed: false, close: vi.fn(), location: { href: '' } };
    open.mockReturnValue(popup as unknown as Window);
    vi.mocked(plexToken).mockRejectedValue(new Error('The window of Plex was closed.'));
    await fireEvent.click(button);
    await waitFor(() =>
      expect(screen.getByRole('alert')).toHaveTextContent('The window of Plex was closed.'),
    );
    expect(button).toBeEnabled();
    open.mockRestore();
  });
});
