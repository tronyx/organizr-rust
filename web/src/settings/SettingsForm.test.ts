import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { createRawSnippet } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { plexToken } from '../lib/plexLogin';
import { session } from '../lib/session.svelte';
import type { Launch, Tab } from '../lib/types';
import { unsaved } from '../lib/unsaved.svelte';
import { stubApi, type CannedAnswer, type SentRequest } from '../test-helpers';
import { withValue } from './lists';
import { GENERAL } from './forms/general';
import { PHP_MAILER_PLUGIN } from './forms/plugins/phpMailer';
import { SIGN_IN } from './forms/signIn';
import type { FormPage } from './model';
import SettingsForm, { type SectionPart } from './SettingsForm.svelte';

// The login at Plex itself happens in another window, at plex.tv.
vi.mock('../lib/plexLogin', () => ({ plexToken: vi.fn() }));

type Answers = Record<string, CannedAnswer | ((request: SentRequest) => CannedAnswer)>;

/** The answer of `GET launch`, for a caller of the given group. */
function launch(groupID: number): Launch {
  return {
    categories: [],
    tabs: [],
    user: { loggedin: true, groupID, locked: 0 },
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
  } as unknown as Launch;
}

/** A short page with the kinds of entries of the main settings. */
const PAGE: FormPage = {
  id: 'test',
  title: 'Test Settings',
  sections: [
    {
      id: 'api',
      title: 'API',
      entries: [
        { key: 'organizrAPI', kind: 'secret-copy', label: 'Organizr API' },
        {
          kind: 'button',
          label: 'Generate New API Key',
          text: 'Generate',
          action: { kind: 'new-key', key: 'organizrAPI' },
        },
      ],
    },
    {
      id: 'sign-in',
      title: 'Sign-in Method',
      entries: [
        {
          key: 'authType',
          kind: 'select',
          label: 'Authentication Type',
          choices: [
            { label: 'Organizr DB', value: 'internal' },
            { label: 'Organizr DB + Backend', value: 'both' },
          ],
        },
        {
          key: 'authBackend',
          kind: 'select',
          label: 'Authentication Backend',
          shownWhen: 'backend',
          choices: [
            { label: 'Ldap', value: 'ldap' },
            { label: 'Plex', value: 'plex' },
          ],
        },
        { key: 'authBackendHost', kind: 'text', label: 'Host Address', shownWhen: ['ldap', 'ftp'] },
        {
          key: 'plexAdmin',
          kind: 'text',
          label: 'Plex Admin Username or Email',
          shownWhen: 'plex',
        },
        {
          kind: 'button',
          label: 'Test Connection',
          text: 'Test Connection',
          action: { kind: 'test', path: 'test/ldap', method: 'POST' },
          shownWhen: 'ldap',
        },
        {
          kind: 'button',
          label: 'Test Login',
          text: 'Test Login',
          action: { kind: 'login-test', path: 'test/ldap/login' },
          shownWhen: 'ldap',
        },
      ],
    },
    {
      id: 'login',
      title: 'Login',
      entries: [
        { key: 'registrationPassword', kind: 'secret', label: 'Registration Password' },
        { key: 'loginAttempts', kind: 'number', label: 'Max Login Attempts', min: 1 },
        { key: 'ignoreTFALocal', kind: 'switch', label: 'Ignore External 2FA on Local Subnet' },
        { key: 'businessOnly', kind: 'text', label: 'Business Field', license: 'business' },
      ],
    },
  ],
};

const CONFIG = {
  organizrAPI: '***Secure***',
  authType: 'internal',
  authBackend: '',
  authBackendHost: '',
  plexAdmin: '',
  registrationPassword: '***Secure***',
  loginAttempts: '5',
  ignoreTFALocal: false,
  businessOnly: '',
  license: 'personal',
};

/** Shows a page on a stand-in for the API, and waits for its first section. */
async function show(
  page: FormPage,
  answers: Answers = {},
  props: Partial<{
    extra: Record<string, ReturnType<typeof createRawSnippet>>;
    parts: Record<string, SectionPart>;
    hiddenSections: string[];
    hiddenKeys: string[];
    onload: (config: Record<string, unknown> | null) => void;
  }> = {},
) {
  const sent = stubApi({
    'GET config': { data: CONFIG },
    'GET launch': { data: launch(0) },
    ...answers,
  });
  const ondone = vi.fn();
  render(SettingsForm, { page, ondone, ...props });
  await screen.findByRole('tablist');
  return { sent, ondone };
}

/** The requests that changed something. */
function changes(sent: SentRequest[]) {
  return sent
    .filter((request) => request.method !== 'GET')
    .map((request) => [`${request.method} ${request.path}`, request.body]);
}

function section(name: string) {
  return fireEvent.click(screen.getByRole('tab', { name }));
}

function save() {
  return fireEvent.click(screen.getByRole('button', { name: 'Save' }));
}

/** Waits for the one `PUT config` and gives its body. */
async function sentBody(sent: SentRequest[]): Promise<unknown> {
  await waitFor(() => expect(sent.some((request) => request.method === 'PUT')).toBe(true));
  return sent.find((request) => request.method === 'PUT')?.body;
}

beforeEach(() => {
  session.launch = launch(0);
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  session.launch = null;
});

describe('SettingsForm', () => {
  it('shows the sections as tabs in the order of the definition, with the stored values', async () => {
    await show(PAGE);

    const tabs = within(screen.getByRole('tablist', { name: 'Test Settings' }));
    expect(tabs.getAllByRole('tab').map((tab) => tab.textContent?.trim())).toEqual([
      'API',
      'Sign-in Method',
      'Login',
    ]);
    expect(screen.getByRole('heading', { name: 'Test Settings' })).toBeInTheDocument();
    await section('Login');
    expect(screen.getByLabelText('Max Login Attempts')).toHaveValue(5);
    expect(screen.getByLabelText('Max Login Attempts')).toHaveAttribute('min', '1');
    expect(screen.getByLabelText('Ignore External 2FA on Local Subnet')).not.toBeChecked();
    // A stored secret is never sent to the page: the field says that it has a value.
    expect(screen.getByLabelText('Registration Password')).toHaveValue('');
    expect(screen.getByLabelText('Registration Password')).toHaveAttribute(
      'placeholder',
      'A value is stored',
    );
  });

  it('wiggles Save once and rings it while there are unsaved changes', async () => {
    const animate = vi.fn();
    Element.prototype.animate = animate as unknown as Element['animate'];
    try {
      await show(PAGE);
      const button = screen.getByRole('button', { name: 'Save' });
      expect(button).not.toHaveClass('org-save-ready');
      expect(animate).not.toHaveBeenCalled();

      await section('Login');
      await fireEvent.input(screen.getByLabelText('Max Login Attempts'), {
        target: { value: '9' },
      });
      expect(button).toHaveClass('org-save-ready');
      expect(animate).toHaveBeenCalledOnce();
      expect(animate.mock.contexts[0]).toBe(button);

      // A second change does not wiggle again.
      await fireEvent.input(screen.getByLabelText('Max Login Attempts'), {
        target: { value: '8' },
      });
      expect(animate).toHaveBeenCalledOnce();

      // Undoing the change ends the ring.
      await fireEvent.input(screen.getByLabelText('Max Login Attempts'), {
        target: { value: '5' },
      });
      expect(button).not.toHaveClass('org-save-ready');
    } finally {
      delete (Element.prototype as Partial<Element>).animate;
    }
  });

  it('shakes Save hard and says why when leaving with unsaved changes is held back', async () => {
    const animate = vi.fn();
    Element.prototype.animate = animate as unknown as Element['animate'];
    try {
      await show(PAGE);
      await section('Login');
      await fireEvent.input(screen.getByLabelText('Max Login Attempts'), {
        target: { value: '9' },
      });
      const gentle = animate.mock.calls[0]?.[1] as KeyframeAnimationOptions;

      expect(unsaved.mayLeave()).toBe(false);
      const note = await screen.findByText(
        'You have unsaved changes. Save them, or leave again to discard them.',
      );
      expect(note.closest('[role="status"]')).not.toBeNull();
      expect(animate).toHaveBeenCalledTimes(2);
      const shake = animate.mock.calls[1]?.[1] as KeyframeAnimationOptions;
      expect(Number(shake.duration)).toBeGreaterThan(Number(gentle.duration));
    } finally {
      delete (Element.prototype as Partial<Element>).animate;
      unsaved.mayLeave();
    }
  });

  it('asks the browser to confirm closing the page while there are unsaved changes', async () => {
    await show(PAGE);
    const calm = new Event('beforeunload', { cancelable: true });
    window.dispatchEvent(calm);
    expect(calm.defaultPrevented).toBe(false);

    await section('Login');
    await fireEvent.input(screen.getByLabelText('Max Login Attempts'), { target: { value: '9' } });
    const leaving = new Event('beforeunload', { cancelable: true });
    window.dispatchEvent(leaving);
    expect(leaving.defaultPrevented).toBe(true);
  });

  it('sends only the settings that changed, with one request, and loads again', async () => {
    const { sent, ondone } = await show(PAGE, {
      'PUT config': { message: 'Config items updated' },
    });
    expect(screen.getByRole('button', { name: 'Save' })).toBeDisabled();

    await section('Login');
    await fireEvent.input(screen.getByLabelText('Max Login Attempts'), { target: { value: '9' } });
    await save();

    await waitFor(() => expect(ondone).toHaveBeenCalledWith('The settings are saved.'));
    expect(changes(sent)).toEqual([['PUT config', { loginAttempts: '9' }]]);
    // The form and the session load again after the save.
    expect(
      sent.filter((request) => request.path === 'config' && request.method === 'GET'),
    ).toHaveLength(2);
    expect(sent.some((request) => request.path === 'launch')).toBe(true);
  });

  it('stored_secret_left_alone_is_not_sent', async () => {
    const { sent } = await show(PAGE, { 'PUT config': {} });

    await section('Login');
    await fireEvent.click(screen.getByLabelText('Ignore External 2FA on Local Subnet'));
    await save();

    expect(await sentBody(sent)).toEqual({ ignoreTFALocal: true });
  });

  it('a_stored_secret_can_be_removed_and_kept_again', async () => {
    const { sent } = await show(PAGE, { 'PUT config': {} });

    await section('Login');
    const field = screen.getByLabelText('Registration Password');
    await fireEvent.click(screen.getByRole('button', { name: 'Remove Registration Password' }));
    expect(field).toHaveAttribute('placeholder', 'Removed when you save');
    // A second press keeps the stored value again.
    await fireEvent.click(screen.getByRole('button', { name: 'Keep Registration Password' }));
    expect(field).toHaveAttribute('placeholder', 'A value is stored');
    await fireEvent.click(screen.getByRole('button', { name: 'Remove Registration Password' }));
    await save();

    // The empty text is what the server stores for "nothing".
    expect(await sentBody(sent)).toEqual({ registrationPassword: '' });
  });

  it('a_stored_value_outside_the_choices_is_kept', async () => {
    const { sent } = await show(PAGE, {
      'GET config': { data: { ...CONFIG, authType: 'old-value' } },
      'PUT config': {},
    });

    await section('Sign-in Method');
    const type = screen.getByLabelText('Authentication Type');
    expect(type).toHaveValue('old-value');
    expect(within(type).getByRole('option', { name: 'old-value' })).toBeInTheDocument();
    await section('Login');
    await fireEvent.input(screen.getByLabelText('Max Login Attempts'), { target: { value: '6' } });
    await save();

    expect(await sentBody(sent)).toEqual({ loginAttempts: '6' });
  });

  it('shows why the server refused, and keeps what was entered', async () => {
    await show(PAGE, { 'PUT config': { status: 422, message: 'loginAttempts must be a number' } });

    await section('Login');
    await fireEvent.input(screen.getByLabelText('Max Login Attempts'), { target: { value: '7' } });
    await save();

    expect(await screen.findByRole('alert')).toHaveTextContent('loginAttempts must be a number');
    expect(screen.getByLabelText('Max Login Attempts')).toHaveValue(7);
  });

  it('says so when the form cannot be loaded', async () => {
    stubApi({ 'GET config': { status: 401, message: 'Not Authorized' } });
    render(SettingsForm, { page: PAGE, ondone: vi.fn() });

    expect(await screen.findByRole('alert')).toHaveTextContent('Not Authorized');
  });

  it('shows the fields of the chosen back end only', async () => {
    await show(PAGE);
    await section('Sign-in Method');

    expect(screen.queryByLabelText('Authentication Backend')).toBeNull();
    expect(screen.queryByLabelText('Host Address')).toBeNull();

    await fireEvent.change(screen.getByLabelText('Authentication Type'), {
      target: { value: 'both' },
    });
    await fireEvent.change(screen.getByLabelText('Authentication Backend'), {
      target: { value: 'ldap' },
    });
    expect(screen.getByLabelText('Host Address')).toBeInTheDocument();
    expect(screen.queryByLabelText('Plex Admin Username or Email')).toBeNull();
    expect(screen.getByRole('button', { name: 'Test Connection' })).toBeInTheDocument();

    await fireEvent.change(screen.getByLabelText('Authentication Backend'), {
      target: { value: 'plex' },
    });
    expect(screen.queryByLabelText('Host Address')).toBeNull();
    expect(screen.getByLabelText('Plex Admin Username or Email')).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Test Connection' })).toBeNull();
  });

  it('shows a field with a license condition only for that license', async () => {
    await show(PAGE);
    await section('Login');
    expect(screen.queryByLabelText('Business Field')).toBeNull();
    cleanup();

    await show(PAGE, { 'GET config': { data: { ...CONFIG, license: 'business' } } });
    await section('Login');
    expect(screen.getByLabelText('Business Field')).toBeInTheDocument();
  });

  it('makes a new API key of 20 characters', async () => {
    const { sent } = await show(PAGE, { 'PUT config': {} });

    await fireEvent.click(screen.getByRole('button', { name: 'Generate' }));
    await save();

    const body = (await sentBody(sent)) as { organizrAPI: string };
    expect(body.organizrAPI).toMatch(/^[A-Za-z0-9]{20}$/);
  });

  it('tests the LDAP connection, and a login with a typed name and password', async () => {
    const { sent } = await show(PAGE, {
      'GET config': { data: { ...CONFIG, authType: 'both', authBackend: 'ldap' } },
      'POST test/ldap': { message: 'LDAP connection successful' },
      'POST test/ldap/login': { status: 401, message: 'Invalid credentials' },
    });
    await section('Sign-in Method');

    await fireEvent.click(screen.getByRole('button', { name: 'Test Connection' }));
    expect(await screen.findByText('LDAP connection successful')).toHaveAttribute('role', 'status');

    await fireEvent.input(screen.getByLabelText('User name for the test'), {
      target: { value: 'robin' },
    });
    await fireEvent.input(screen.getByLabelText('Password for the test'), {
      target: { value: 'secret' },
    });
    await fireEvent.click(screen.getByRole('button', { name: 'Test Login' }));
    expect(await screen.findByText('Invalid credentials')).toHaveAttribute('role', 'alert');
    expect(changes(sent)).toEqual([
      ['POST test/ldap', undefined],
      ['POST test/ldap/login', { username: 'robin', password: 'secret' }],
    ]);
  });

  it('asks for a save before a test, while the form has changes', async () => {
    await show(PAGE, {
      'GET config': { data: { ...CONFIG, authType: 'both', authBackend: 'ldap' } },
    });
    await section('Sign-in Method');

    await fireEvent.input(screen.getByLabelText('Host Address'), { target: { value: 'ldap.lan' } });

    expect(screen.getByRole('button', { name: 'Test Connection' })).toBeDisabled();
    expect(screen.getAllByText('Save the settings before you test.')).not.toHaveLength(0);
  });

  it('resets the colors of the section', async () => {
    const colors: FormPage = {
      id: 'colors',
      title: 'Colors',
      sections: [
        {
          id: 'style',
          title: 'Style',
          entries: [
            {
              kind: 'button',
              label: 'Reset Colors',
              text: 'Reset',
              action: { kind: 'reset-colors' },
            },
            { key: 'headerColor', kind: 'color', label: 'Nav Bar Color' },
            { key: 'accentColor', kind: 'color', label: 'Accent Color' },
            {
              key: 'netdata1Colour',
              kind: 'color',
              label: 'Fixed color',
              bareHex: true,
              placeholder: 'Empty = colors by value',
            },
            { key: 'title', kind: 'text', label: 'Title' },
          ],
        },
      ],
    };
    const { sent } = await show(colors, {
      'GET config': {
        data: { headerColor: '#112233', accentColor: '', netdata1Colour: '', title: 'Home' },
      },
      'PUT config': {},
    });
    expect(screen.getByLabelText('Nav Bar Color')).toHaveValue('#112233');
    expect(screen.getByLabelText('Pick Nav Bar Color')).toHaveValue('#112233');
    // A color field says what an empty value means: the theme's color, unless it says more.
    expect(screen.getByLabelText('Accent Color')).toHaveAttribute(
      'placeholder',
      'The color of the theme',
    );
    expect(screen.getByLabelText('Fixed color')).toHaveAttribute(
      'placeholder',
      'Empty = colors by value',
    );

    await fireEvent.click(screen.getByRole('button', { name: 'Reset' }));
    await save();

    expect(await sentBody(sent)).toEqual({ headerColor: '' });
  });

  it('runs the test of the value of a schedule', async () => {
    const cron: FormPage = {
      id: 'cron',
      title: 'Backup',
      sections: [
        {
          id: 'backup',
          title: 'Backup',
          entries: [{ key: 'autoBackupCronSchedule', kind: 'cron', label: 'Schedule' }],
        },
      ],
    };
    const { sent } = await show(cron, {
      'GET config': { data: { autoBackupCronSchedule: '0 3 * * *' } },
      'POST test/cron': { message: 'The schedule is valid' },
    });

    await fireEvent.click(screen.getByRole('button', { name: 'Test Schedule' }));

    expect(await screen.findByText('The schedule is valid')).toHaveAttribute('role', 'status');
    expect(changes(sent)).toEqual([['POST test/cron', '0 3 * * *']]);
  });

  it('shows the first choice for an empty stored value, and does not send it', async () => {
    const { sent } = await show(PAGE, {
      'GET config': { data: { ...CONFIG, authType: 'both', authBackend: '' } },
      'PUT config': {},
    });
    await section('Sign-in Method');

    const backend = screen.getByLabelText('Authentication Backend');
    expect(backend).toHaveValue('ldap');
    expect(
      within(backend)
        .getAllByRole('option')
        .map((option) => option.textContent),
    ).toEqual(['Ldap', 'Plex']);
    await section('Login');
    await fireEvent.input(screen.getByLabelText('Max Login Attempts'), { target: { value: '6' } });
    await save();

    expect(await sentBody(sent)).toEqual({ loginAttempts: '6' });
  });

  it('makes notices, texts and socks boxes wide only when the definition says so', async () => {
    const boxes: FormPage = {
      id: 'boxes',
      title: 'Boxes',
      sections: [
        {
          id: 'all',
          title: 'All',
          entries: [
            { kind: 'notice', tone: 'info', title: 'Wide notice', body: 'One', wide: true },
            { kind: 'notice', tone: 'info', title: 'Narrow notice', body: 'Two' },
            { kind: 'about', title: 'Wide about', body: 'Three', wide: true },
            { kind: 'socks', app: 'sonarr' },
          ],
        },
      ],
    };
    await show(boxes, { 'GET config': { data: {} } });

    const group = (name: string) =>
      screen.getByRole('heading', { name }).closest('.org-form-group');
    expect(group('Wide notice')).toHaveClass('org-form-wide');
    expect(group('Narrow notice')).not.toHaveClass('org-form-wide');
    expect(group('Wide about')).toHaveClass('org-form-wide');
    expect(group('API SOCKS')).not.toHaveClass('org-form-wide');
  });
});

describe('SettingsForm, the Plex buttons', () => {
  const PLEX: FormPage = {
    id: 'sso',
    title: 'SSO',
    sections: [
      {
        id: 'plex',
        title: 'Plex',
        entries: [
          { key: 'plexToken', kind: 'secret', label: 'API Key/Token' },
          {
            kind: 'button',
            label: 'Get Plex Token',
            text: 'Retrieve',
            action: { kind: 'plex-token' },
          },
          { key: 'plexID', kind: 'text', label: 'Plex Machine' },
          {
            kind: 'button',
            label: 'Get Plex Machine',
            text: 'Retrieve',
            action: { kind: 'plex-machine' },
          },
        ],
      },
    ],
  };
  const SERVER = { address: '203.0.113.5', owned: 1 };

  async function showPlex(servers: CannedAnswer | (() => CannedAnswer)) {
    const { sent } = await show(PLEX, {
      'GET config': { data: { plexToken: '', plexID: '' } },
      'GET plex/servers': servers,
      'PUT config': {},
    });
    return sent;
  }

  it('fills in the token of the login of Plex, which the Admin then saves', async () => {
    const popup = { closed: false, close: vi.fn(), location: { href: '' } };
    const open = vi.spyOn(window, 'open').mockReturnValue(popup as unknown as Window);
    vi.mocked(plexToken).mockResolvedValue('made-up-plex-token');
    const sent = await showPlex({ data: [] });
    const buttons = screen.getAllByRole('button', { name: 'Retrieve' });

    await fireEvent.click(buttons[0] as HTMLElement);

    expect(await screen.findByText(/Plex gave a token/)).toHaveAttribute('role', 'status');
    expect(open).toHaveBeenCalledWith('', 'Plex-OAuth', 'width=600,height=700');
    expect(vi.mocked(plexToken).mock.calls[0]?.[0]).toEqual({
      id: 'made-up-install-id',
      product: 'Organizr',
    });
    // An unsaved token is not the one that the server would ask Plex with.
    await fireEvent.click(buttons[1] as HTMLElement);
    expect(await screen.findByText(/Save the token before/)).toHaveAttribute('role', 'alert');

    await save();
    expect(await sentBody(sent)).toEqual({ plexToken: 'made-up-plex-token' });
    open.mockRestore();
  });

  it('sets the machine of the one owned server, or lets the Admin choose one', async () => {
    let servers = [{ ...SERVER, name: 'Media', machineIdentifier: 'made-up-id' }];
    const sent = await showPlex(() => ({ data: servers }));
    const machine = screen.getAllByRole('button', { name: 'Retrieve' })[1] as HTMLElement;

    await fireEvent.click(machine);
    expect(await screen.findByText(/The machine of Media is set/)).toHaveAttribute(
      'role',
      'status',
    );

    servers = [
      { ...SERVER, name: 'Media', machineIdentifier: 'made-up-id' },
      { ...SERVER, name: 'Other', machineIdentifier: 'other-id' },
    ];
    await fireEvent.click(machine);
    const choice = await screen.findByRole('combobox', { name: 'Plex server' });
    await fireEvent.change(choice, { target: { value: 'other-id' } });
    await save();
    expect(await sentBody(sent)).toEqual({ plexID: 'other-id' });
  });

  it('hides the stored Plex machine ID on the sign-in page, and lets the Admin show and clear it', async () => {
    const { sent } = await show(SIGN_IN, {
      'GET config': { data: { authType: 'both', authBackend: 'plex', plexID: 'stored-id' } },
      'PUT config': {},
    });

    const machine = screen.getByLabelText('Plex Machine ID');
    expect(machine).toHaveAttribute('type', 'password');
    expect(machine).toHaveValue('stored-id');
    await fireEvent.click(screen.getByRole('button', { name: 'Show Plex Machine ID' }));
    expect(machine).toHaveAttribute('type', 'text');
    expect(screen.getByRole('button', { name: 'Hide Plex Machine ID' })).toBeTruthy();
    await fireEvent.input(machine, { target: { value: '' } });
    await save();
    expect(await sentBody(sent)).toEqual({ plexID: '' });
  });
});

describe('SettingsForm, the lists', () => {
  function tab(id: number, name: string, changes: Partial<Tab> = {}): Tab {
    return {
      id,
      order: id,
      category_id: 0,
      name,
      url: `https://${name.toLowerCase()}.example.com/`,
      url_local: null,
      default: 0,
      enabled: 1,
      group_id: 4,
      group_id_max: 0,
      add_to_admin: 0,
      image: null,
      type: 1,
      splash: 0,
      ping: 0,
      ping_url: null,
      timeout: 0,
      timeout_ms: null,
      preload: 0,
      ...changes,
    };
  }

  const TABS = {
    tabs: [
      tab(1, 'Lidarr'),
      tab(2, 'Settings', { type: 0 }),
      tab(3, 'Off', { enabled: 0 }),
      tab(4, 'Window', { type: 2 }),
      tab(5, 'Music', { url: 'https://other.example.com/', url_local: 'http://lidarr.lan/' }),
    ],
    categories: [],
    groups: [],
  };

  const CALENDAR: FormPage = {
    id: 'lidarr',
    title: 'Lidarr',
    sections: [
      {
        id: 'connection',
        title: 'Connection',
        entries: [{ key: 'lidarrURL', kind: 'tags', label: 'URL' }],
      },
      {
        id: 'options',
        title: 'Options',
        entries: [
          {
            key: 'lidarrCalendarLink',
            kind: 'select-or-type',
            label: 'Target URL',
            source: 'setting-values',
            sourceArg: 'lidarrURL',
            choices: [{ label: 'Use Default', value: '' }],
          },
          {
            key: 'lidarrFrameTarget',
            kind: 'select',
            label: 'Target Tab',
            choices: [{ label: 'Open in New Window', value: '' }],
            source: 'frame-tabs',
            sourceArg: 'lidarrCalendarLink',
          },
          {
            key: 'homepageLidarrAuth',
            kind: 'select',
            label: 'Minimum Authentication',
            source: 'groups',
          },
          { key: 'theme', kind: 'select', label: 'Theme', source: 'themes' },
          { key: 'plexUser', kind: 'select', label: 'User', source: 'users' },
        ],
      },
    ],
  };

  const LIST_ANSWERS: Answers = {
    'GET config': {
      data: {
        lidarrURL: 'https://lidarr.example.com/,http://lidarr.lan/',
        lidarrCalendarLink: '',
        lidarrFrameTarget: '',
        homepageLidarrAuth: '1',
        theme: 'Organizr',
        plexUser: '3',
      },
    },
    'GET tabs': { data: TABS },
    'GET groups': {
      data: [
        { id: 1, group: 'Admin', group_id: 0, image: null, default: 0 },
        { id: 2, group: 'Co-Admin', group_id: 1, image: null, default: 0 },
      ],
    },
    'GET themes': { data: { Organizr: {}, Dark: {} } },
    'GET users': { data: [{ id: 3, username: 'zoe' }] },
  };

  function options(label: string): string[] {
    return within(screen.getByLabelText(label))
      .getAllByRole('option')
      .map((option) => option.textContent?.trim() ?? '');
  }

  it('puts the fixed choices first, then the frame tabs of the caller', async () => {
    await show(CALENDAR, LIST_ANSWERS);
    await section('Options');

    expect(options('Target Tab')).toEqual(['Open in New Window', 'Lidarr', 'Music']);
    expect(screen.getByLabelText('Target Tab')).toHaveValue('');
  });

  it('lists only the frame tabs with the address that the other setting holds', async () => {
    await show(CALENDAR, LIST_ANSWERS);
    await section('Options');

    await fireEvent.input(screen.getByLabelText('Target URL'), {
      target: { value: 'http://lidarr.lan/' },
    });

    expect(options('Target Tab')).toEqual(['Open in New Window', 'Music']);
  });

  it('names a stored tab that the address leaves out, and keeps its value', async () => {
    const { sent } = await show(CALENDAR, {
      ...LIST_ANSWERS,
      'GET config': {
        data: {
          ...((LIST_ANSWERS['GET config'] as CannedAnswer).data as object),
          lidarrCalendarLink: 'http://lidarr.lan/',
          lidarrFrameTarget: '1',
        },
      },
      'PUT config': {},
    });
    await section('Options');

    // Lidarr has another address, yet the stored tab shows by its name.
    expect(options('Target Tab')).toEqual(['Open in New Window', 'Music', 'Lidarr']);
    expect(screen.getByLabelText('Target Tab')).toHaveValue('1');

    // The value stays as it is stored: a save of another change leaves it out.
    await fireEvent.change(screen.getByLabelText('Minimum Authentication'), {
      target: { value: '0' },
    });
    await save();
    expect(await sentBody(sent)).toEqual({ homepageLidarrAuth: '0' });
  });

  it('shows the raw value of a stored tab that does not exist', async () => {
    await show(CALENDAR, {
      ...LIST_ANSWERS,
      'GET config': {
        data: {
          ...((LIST_ANSWERS['GET config'] as CannedAnswer).data as object),
          lidarrFrameTarget: '42',
        },
      },
    });
    await section('Options');

    expect(options('Target Tab')).toEqual(['Open in New Window', 'Lidarr', 'Music', '42']);
    expect(screen.getByLabelText('Target Tab')).toHaveValue('42');
  });

  it('names a stored tab that is off by its name', async () => {
    await show(CALENDAR, {
      ...LIST_ANSWERS,
      'GET config': {
        data: {
          ...((LIST_ANSWERS['GET config'] as CannedAnswer).data as object),
          lidarrFrameTarget: '3',
        },
      },
    });
    await section('Options');

    expect(options('Target Tab')).toEqual(['Open in New Window', 'Lidarr', 'Music', 'Off']);
  });

  it('offers the values of another setting, after the fixed choices', async () => {
    await show(CALENDAR, LIST_ANSWERS);
    await section('Options');

    const box = screen.getByLabelText('Target URL');
    const list = document.getElementById(box.getAttribute('list') ?? '');
    expect([...(list?.querySelectorAll('option') ?? [])].map((option) => option.value)).toEqual([
      '',
      'https://lidarr.example.com/',
      'http://lidarr.lan/',
    ]);
  });

  it('fills the lists of groups, themes and users', async () => {
    await show(CALENDAR, LIST_ANSWERS);
    await section('Options');

    expect(options('Minimum Authentication')).toEqual(['Admin', 'Co-Admin']);
    expect(screen.getByLabelText('Minimum Authentication')).toHaveValue('1');
    expect(options('Theme')).toEqual(['Organizr', 'Dark']);
    expect(options('User')).toEqual(['zoe']);
    expect(screen.getByLabelText('User')).toHaveValue('3');
  });

  it('takes a stored value of a plugin list as a text with commas', async () => {
    const plugin: FormPage = {
      id: 'invites',
      title: 'Invites',
      sections: [
        {
          id: 'plex',
          title: 'Plex',
          entries: [
            {
              key: 'INVITES-plexLibraries',
              kind: 'multi-select',
              label: 'Libraries',
              source: 'plex-libraries',
            },
          ],
        },
      ],
    };
    const { sent } = await show(plugin, {
      'GET config': { data: { 'INVITES-plexLibraries': 'films,shows' } },
      'PUT config': {},
    });

    const box = screen.getByLabelText('Libraries');
    expect(box.tagName).toBe('INPUT');
    expect(box).toHaveValue('films,shows');
    await fireEvent.input(box, { target: { value: 'films,shows,music' } });
    await save();

    expect(await sentBody(sent)).toEqual({ 'INVITES-plexLibraries': 'films,shows,music' });
  });

  /** A page with one multi-select of the libraries of Plex. */
  const LIBRARIES: FormPage = {
    id: 'invites',
    title: 'Invites',
    sections: [
      {
        id: 'plex',
        title: 'Plex',
        entries: [
          {
            key: 'INVITES-plexLibraries',
            kind: 'multi-select',
            label: 'Libraries',
            help: 'The libraries to share.',
            source: 'plex-libraries',
          },
        ],
      },
    ],
  };
  const NO_CHOICES =
    'No choices were found. Set up the service and save, then open this form again.';

  it('says how to get choices when a plugin list answers with none', async () => {
    await show(LIBRARIES, {
      'GET config': { data: { 'INVITES-plexLibraries': '' } },
      'GET plugins/plexlibraries/libraries': { data: [] },
    });

    expect(screen.getByLabelText('Libraries').tagName).toBe('INPUT');
    expect(screen.getByText(NO_CHOICES)).toBeInTheDocument();
    // The note is part of the description of the field, after its help.
    expect(screen.getByLabelText('Libraries')).toHaveAccessibleDescription(
      `The libraries to share. ${NO_CHOICES}`,
    );
    expect(screen.queryByText('The list could not be loaded.')).not.toBeInTheDocument();
  });

  it('says that a plugin list failed, and not that it is empty, when it cannot be loaded', async () => {
    await show(LIBRARIES, {
      'GET config': { data: { 'INVITES-plexLibraries': '' } },
      'GET plugins/plexlibraries/libraries': { status: 500, message: 'Plex is down' },
    });

    expect(screen.getByText('The list could not be loaded.')).toBeInTheDocument();
    expect(screen.queryByText(NO_CHOICES)).not.toBeInTheDocument();
    expect(screen.getByLabelText('Libraries')).toHaveAccessibleDescription(
      'The libraries to share. The list could not be loaded.',
    );
  });

  it('says why a plugin list is empty when the server names the reason (issue #7)', async () => {
    await show(LIBRARIES, {
      'GET config': { data: { 'INVITES-plexLibraries': '' } },
      'GET plugins/plexlibraries/libraries': {
        data: [],
        message: 'plex.tv refused the Plex token',
      },
    });

    const note = 'No choices were found: plex.tv refused the Plex token.';
    expect(screen.getByText(note)).toBeInTheDocument();
    expect(screen.queryByText(NO_CHOICES)).not.toBeInTheDocument();
    expect(screen.getByLabelText('Libraries')).toHaveAccessibleDescription(
      `The libraries to share. ${note}`,
    );
  });

  it('adds no note to a plugin list with choices', async () => {
    await show(LIBRARIES, {
      'GET config': { data: { 'INVITES-plexLibraries': '1' } },
      'GET plugins/plexlibraries/libraries': { data: [{ label: 'Films', value: '1' }] },
    });

    expect(screen.getByLabelText('Libraries').tagName).toBe('SELECT');
    expect(screen.queryByText(NO_CHOICES)).not.toBeInTheDocument();
  });

  it('adds a stored value that is none of the choices once, and an empty one not at all', () => {
    const choices = [{ label: 'Admin', value: '0' }];

    expect(withValue(choices, ['a', 'a', '0'])).toEqual([...choices, { label: 'a', value: 'a' }]);
    expect(withValue(choices, '')).toEqual(choices);
    expect(withValue(choices, 'old')).toEqual([...choices, { label: 'old', value: 'old' }]);
  });

  it('draws a stored list with a repeated value', async () => {
    await show(CALENDAR, {
      ...LIST_ANSWERS,
      'GET config': {
        data: { ...((LIST_ANSWERS['GET config'] as CannedAnswer).data as object), plexUser: '7' },
      },
    });
    await section('Options');

    expect(options('User')).toEqual(['zoe', '7']);
  });

  it('keeps the page when a list cannot be loaded, with the fixed choices and a note', async () => {
    await show(CALENDAR, {
      ...LIST_ANSWERS,
      'GET groups': { status: 500, message: 'The database is busy' },
    });
    await section('Options');

    expect(options('Minimum Authentication')).toEqual(['1']);
    expect(screen.getByLabelText('Minimum Authentication')).toHaveAccessibleDescription(
      'The list could not be loaded.',
    );
    const group = screen.getByLabelText('Minimum Authentication').closest('.org-form-group');
    expect(group).toHaveTextContent('The list could not be loaded.');
    expect(options('Theme')).toEqual(['Organizr', 'Dark']);
    expect(screen.getAllByText('The list could not be loaded.')).toHaveLength(1);
  });
});

describe('SettingsForm, the parts and the boxes', () => {
  const PARTS: FormPage = {
    id: 'parts',
    title: 'Parts',
    sections: [
      {
        id: 'general',
        title: 'General',
        entries: [
          { key: 'title', kind: 'text', label: 'Title' },
          {
            key: 'customJs',
            kind: 'code',
            language: 'javascript',
            label: 'Script',
            adminOnly: true,
          },
          { kind: 'part', id: 'scripts-note', adminOnly: true },
        ],
      },
      {
        id: 'certificate',
        title: 'Certificate',
        entries: [{ kind: 'part', id: 'certificate' }],
      },
      {
        id: 'hidden',
        title: 'Hidden',
        entries: [{ key: 'hiddenSetting', kind: 'text', label: 'Hidden Setting' }],
      },
    ],
  };
  const PART_CONFIG = { title: 'Home', customJs: '', hiddenSetting: 'x', other: 'y' };

  function part(changes: Record<string, unknown> = {}): SectionPart {
    return {
      load: vi.fn(async () => undefined),
      changes: vi.fn(() => changes),
      saved: vi.fn(),
    };
  }

  const NOTE = createRawSnippet(() => ({ render: () => '<p>The scripts note</p>' }));
  const CERTIFICATE = createRawSnippet(() => ({ render: () => '<p>The certificate part</p>' }));

  it('draws a part from the snippet of its id, and sends its changes with the fields', async () => {
    const certificate = part({ certificateChanged: true });
    const { sent } = await show(
      PARTS,
      { 'GET config': { data: PART_CONFIG }, 'PUT config': {} },
      { extra: { certificate: CERTIFICATE, 'scripts-note': NOTE }, parts: { certificate } },
    );
    expect(screen.getByText('The scripts note')).toBeInTheDocument();
    await section('Certificate');
    expect(screen.getByText('The certificate part')).toBeInTheDocument();
    // The part takes the settings that the form loaded, and loads none of its own.
    expect(certificate.load).toHaveBeenCalledWith(PART_CONFIG);

    await save();

    expect(await sentBody(sent)).toEqual({ certificateChanged: true });
    await waitFor(() => expect(certificate.saved).toHaveBeenCalled());
    await waitFor(() => expect(certificate.load).toHaveBeenCalledTimes(2));
  });

  it('hands the loaded settings to the page, after it loads and after it saves', async () => {
    const onload = vi.fn();
    const { sent, ondone } = await show(
      PARTS,
      { 'GET config': { data: PART_CONFIG }, 'PUT config': {} },
      { onload },
    );
    expect(onload).toHaveBeenCalledExactlyOnceWith(PART_CONFIG);

    await fireEvent.input(screen.getByLabelText('Title'), { target: { value: 'Away' } });
    await save();

    await waitFor(() => expect(ondone).toHaveBeenCalled());
    expect(onload).toHaveBeenCalledTimes(2);
    expect(
      sent.filter((request) => request.method === 'GET' && request.path === 'config'),
    ).toHaveLength(2);
  });

  it('tells the page when the settings cannot be loaded', async () => {
    const onload = vi.fn();
    stubApi({ 'GET config': { status: 500, message: 'The database is busy' } });
    render(SettingsForm, { page: PARTS, ondone: vi.fn(), onload });

    expect(await screen.findByRole('alert')).toHaveTextContent('The database is busy');
    expect(onload).toHaveBeenCalledExactlyOnceWith(null);
  });

  it('leaves out the Admin-only fields and parts for a Co-Admin, and never sends them', async () => {
    session.launch = launch(1);
    const note = part({ fromNote: 'x' });
    const { sent } = await show(
      PARTS,
      { 'GET config': { data: PART_CONFIG }, 'GET launch': { data: launch(1) }, 'PUT config': {} },
      { extra: { 'scripts-note': NOTE }, parts: { 'scripts-note': note } },
    );

    expect(screen.queryByLabelText('Script')).toBeNull();
    expect(screen.queryByText('The scripts note')).toBeNull();
    expect(note.load).not.toHaveBeenCalled();
    await fireEvent.input(screen.getByLabelText('Title'), { target: { value: 'Away' } });
    await save();

    expect(await sentBody(sent)).toEqual({ title: 'Away' });
  });

  it('shows the Admin-only fields to the Admin', async () => {
    await show(PARTS, { 'GET config': { data: PART_CONFIG } });

    expect(screen.getByLabelText('Script')).toBeInTheDocument();
  });

  describe('a field that only the Admin changes while a switch is on', () => {
    const TRUST: FormPage = {
      id: 'trust',
      title: 'Trust',
      sections: [
        {
          id: 'one',
          title: 'One',
          entries: [
            {
              key: 'html01',
              kind: 'code',
              label: 'HTML 01',
              adminChanges: { key: 'trusted01', values: [true] },
            },
            { key: 'trusted01', kind: 'switch', label: 'Trust 01', adminOnly: true },
            {
              key: 'html02',
              kind: 'code',
              label: 'HTML 02',
              adminChanges: { key: 'trusted02', values: [true] },
            },
            { key: 'backend', kind: 'text', label: 'Backend', adminChanges: true },
            {
              key: 'address',
              kind: 'text',
              label: 'Address',
              adminChanges: { key: 'backend', values: ['jellyfin', 'emby_local'] },
            },
            {
              key: 'shared',
              kind: 'text',
              label: 'Shared',
              adminChanges: [
                { key: 'backend', values: ['jellyfin'] },
                { key: 'trusted01', values: [true] },
              ],
            },
          ],
        },
      ],
    };
    const STORED = {
      html01: '<p>1</p>',
      trusted01: true,
      html02: '<p>2</p>',
      trusted02: false,
      backend: 'emby_local',
      address: 'http://emby',
    };

    it('shows the field to a Co-Admin without letting them change it', async () => {
      session.launch = launch(1);
      const { sent } = await show(TRUST, {
        'GET config': { data: STORED },
        'GET launch': { data: launch(1) },
        'PUT config': {},
      });

      expect(screen.getByLabelText('HTML 01')).toBeDisabled();
      expect(screen.getByLabelText('HTML 01')).toHaveValue('<p>1</p>');
      expect(screen.queryByLabelText('Trust 01')).toBeNull();
      expect(screen.getByLabelText('HTML 02')).toBeEnabled();
      expect(screen.getByLabelText('Backend')).toBeDisabled();
      expect(screen.getByLabelText('Backend')).toHaveValue('emby_local');
      expect(screen.getByLabelText('Address')).toBeDisabled();
      // The second rule of the list holds.
      expect(screen.getByLabelText('Shared')).toBeDisabled();
      await fireEvent.input(screen.getByLabelText('HTML 02'), { target: { value: '<p>Two</p>' } });
      await save();

      expect(await sentBody(sent)).toEqual({ html02: '<p>Two</p>' });
    });

    it('lets the Admin change it', async () => {
      await show(TRUST, { 'GET config': { data: STORED } });

      expect(screen.getByLabelText('HTML 01')).toBeEnabled();
      expect(screen.getByLabelText('Backend')).toBeEnabled();
      expect(screen.getByLabelText('Address')).toBeEnabled();
    });

    it('leaves a field to a Co-Admin while the stored value names no rule', async () => {
      session.launch = launch(1);
      await show(TRUST, {
        'GET config': { data: { ...STORED, backend: 'emby_connect', trusted01: false } },
        'GET launch': { data: launch(1) },
      });

      expect(screen.getByLabelText('Address')).toBeEnabled();
      expect(screen.getByLabelText('Shared')).toBeEnabled();
    });
  });

  describe('the settings that only the Admin changes', () => {
    const STORED = {
      organizrAPI: 'abcdefghij0123456789',
      defaultSettingsTab: '0',
      authType: 'internal',
      authProxyEnabled: true,
      authProxyWhitelist: '10.0.0.0/24',
      authProxyHeaderName: 'X-Forwarded-User',
      license: 'personal',
    };
    const LISTS = { 'GET groups': { status: 500, message: 'Not in this test' } };

    function tabNames(): (string | undefined)[] {
      return screen.getAllByRole('tab').map((tab) => tab.textContent?.trim());
    }

    it('leaves out the API key and its button for a Co-Admin, with the section', async () => {
      session.launch = launch(1);
      const { sent } = await show(GENERAL, {
        'GET config': { data: STORED },
        'GET launch': { data: launch(1) },
        'PUT config': {},
      });

      expect(tabNames()).not.toContain('API key');
      expect(screen.queryByLabelText('Organizr API')).toBeNull();
      expect(screen.queryByRole('button', { name: 'Generate' })).toBeNull();
      await fireEvent.change(screen.getByLabelText('Default Settings Tab'), {
        target: { value: '1' },
      });
      await save();

      expect(await sentBody(sent)).toEqual({ defaultSettingsTab: '1' });
    });

    it('shows the API key and its button to the Admin', async () => {
      await show(GENERAL, { 'GET config': { data: STORED } });
      expect(tabNames()).toContain('API key');
      expect(screen.getByLabelText('Organizr API')).toBeInTheDocument();
      expect(screen.getByRole('button', { name: 'Generate' })).toBeInTheDocument();
    });

    it('shows no Auth proxy, not even to the Admin, and sends none of its stored values', async () => {
      const { sent } = await show(SIGN_IN, {
        'GET config': { data: STORED },
        'PUT config': {},
        ...LISTS,
      });

      expect(tabNames()).not.toContain('Auth proxy');
      expect(screen.queryByLabelText('Auth Proxy Whitelist')).toBeNull();
      await fireEvent.change(screen.getByLabelText('Authentication Type'), {
        target: { value: 'both' },
      });
      await save();

      expect(await sentBody(sent)).toEqual({ authType: 'both' });
    });

    it('keeps a section that holds only texts for a Co-Admin', async () => {
      session.launch = launch(1);
      await show(
        {
          id: 'texts',
          title: 'Texts',
          sections: [
            { id: 'about', title: 'About', entries: [{ kind: 'about', body: 'What it does' }] },
            {
              id: 'key',
              title: 'Key',
              entries: [
                { key: 'organizrAPI', kind: 'secret-copy', label: 'Key', adminOnly: true },
                { kind: 'notice', tone: 'info', body: 'About the key' },
              ],
            },
          ],
        },
        { 'GET config': { data: STORED }, 'GET launch': { data: launch(1) } },
      );

      expect(tabNames()).toEqual(['About']);
      expect(screen.getByText('What it does')).toBeInTheDocument();
    });
  });

  it('leaves out the hidden sections and settings', async () => {
    const { sent } = await show(
      PARTS,
      { 'GET config': { data: PART_CONFIG }, 'PUT config': {} },
      { hiddenSections: ['hidden'], hiddenKeys: ['title'] },
    );

    expect(screen.queryByRole('tab', { name: 'Hidden' })).toBeNull();
    expect(screen.queryByLabelText('Title')).toBeNull();
    await fireEvent.input(screen.getByLabelText('Script'), { target: { value: 'x()' } });
    await save();

    expect(await sentBody(sent)).toEqual({ customJs: 'x()' });
  });

  const TEMPLATES: FormPage = {
    id: 'mail',
    title: 'Mail',
    sections: [
      {
        id: 'templates',
        title: 'Templates',
        entries: [
          { kind: 'heading', text: 'Edit Template' },
          { key: 'resetSubject', kind: 'text', label: 'Subject', fold: 'Reset Password' },
          { key: 'reset', kind: 'textbox', label: 'Body', fold: 'Reset Password' },
          {
            key: 'customName',
            kind: 'text',
            label: 'Name',
            fold: 'Custom template 1',
            foldTitleKey: 'customName',
          },
          {
            key: 'customSubject',
            kind: 'text',
            label: 'Custom Subject',
            fold: 'Custom template 1',
            foldTitleKey: 'customName',
          },
        ],
      },
    ],
  };

  it('puts the fields of a fold in one box, titled by the stored name when there is one', async () => {
    await show(TEMPLATES, {
      'GET config': {
        data: { resetSubject: 'Reset', reset: 'Body', customName: 'Welcome', customSubject: '' },
      },
    });

    const titles = () =>
      [...document.querySelectorAll('details.org-accordion summary')].map((summary) =>
        summary.textContent?.trim(),
      );
    expect(titles()).toEqual(['Reset Password', 'Welcome']);
    const reset = document.querySelector('details.org-accordion') as HTMLElement;
    expect(within(reset).getByLabelText('Subject')).toHaveValue('Reset');
    expect(within(reset).getByLabelText('Body')).toHaveValue('Body');

    await fireEvent.input(screen.getByLabelText('Name'), { target: { value: 'Hello' } });
    expect(titles()).toEqual(['Reset Password', 'Hello']);
    await fireEvent.input(screen.getByLabelText('Name'), { target: { value: '' } });
    expect(titles()).toEqual(['Reset Password', 'Custom template 1']);
  });

  it('draws the heading of the boxes above them, in their cell', async () => {
    await show(TEMPLATES, { 'GET config': { data: {} } });

    const heading = screen.getByText('Edit Template');
    expect(heading).toHaveClass('org-form-label');
    expect(heading.closest('.org-form-group')?.querySelectorAll('details')).toHaveLength(2);
  });

  it('leaves out a box whose fields are all hidden, and the heading when no box is left', async () => {
    const business = { license: 'business' } as const;
    const page: FormPage = {
      id: 'mail',
      title: 'Mail',
      sections: [
        {
          id: 'templates',
          title: 'Templates',
          entries: [
            { kind: 'heading', text: 'Edit Template' },
            { key: 'resetSubject', kind: 'text', label: 'Subject', fold: 'Reset Password' },
            { key: 'hidden', kind: 'text', label: 'Hidden', fold: 'Business', ...business },
            { key: 'title', kind: 'text', label: 'Title' },
            { kind: 'heading', text: 'Business Templates' },
            { key: 'other', kind: 'text', label: 'Other', fold: 'Other', ...business },
          ],
        },
      ],
    };
    await show(page, { 'GET config': { data: { license: 'personal' } } });

    const titles = [...document.querySelectorAll('details.org-accordion summary')].map((summary) =>
      summary.textContent?.trim(),
    );
    expect(titles).toEqual(['Reset Password']);
    expect(screen.getByText('Edit Template')).toBeInTheDocument();
    expect(screen.queryByText('Business Templates')).toBeNull();
  });

  it('keeps a box open when a box before it hides', async () => {
    const page: FormPage = {
      id: 'boxes',
      title: 'Boxes',
      sections: [
        {
          id: 'one',
          title: 'One',
          entries: [
            {
              key: 'authType',
              kind: 'select',
              label: 'Type',
              choices: [{ label: 'Both', value: 'both' }],
            },
            {
              key: 'authBackend',
              kind: 'select',
              label: 'Backend',
              choices: [
                { label: 'Plex', value: 'plex' },
                { label: 'Ldap', value: 'ldap' },
              ],
            },
            { key: 'plexAdmin', kind: 'text', label: 'Admin', fold: 'Plex', shownWhen: 'plex' },
            { key: 'title', kind: 'text', label: 'Title', fold: 'Always' },
          ],
        },
      ],
    };
    await show(page, { 'GET config': { data: { authType: 'both', authBackend: 'plex' } } });
    const always = screen.getByText('Always').closest('details') as HTMLDetailsElement;
    always.open = true;

    await fireEvent.change(screen.getByLabelText('Backend'), { target: { value: 'ldap' } });

    const boxes = [...document.querySelectorAll('details.org-accordion')];
    expect(boxes.map((box) => box.querySelector('summary')?.textContent?.trim())).toEqual([
      'Always',
    ]);
    expect((boxes[0] as HTMLDetailsElement).open).toBe(true);
  });

  it('gives the templates of the mails their heading', () => {
    const templates = PHP_MAILER_PLUGIN.sections.find((one) => one.id === 'templates');

    expect(templates?.entries[0]).toEqual({ kind: 'heading', text: 'Edit Template' });
  });
});

describe('SettingsForm, the buttons, fields and texts', () => {
  const KINDS: FormPage = {
    id: 'kinds',
    title: 'Kinds',
    sections: [
      {
        id: 'buttons',
        title: 'Buttons',
        entries: [
          {
            kind: 'button',
            label: 'Sign in at Trakt',
            text: 'Open Trakt',
            action: { kind: 'open', url: 'api/v2/oauth/trakt' },
          },
          {
            kind: 'button',
            label: 'Find the place',
            text: 'Open the map',
            action: { kind: 'open', url: 'https://www.latlong.net/' },
          },
          {
            kind: 'button',
            label: 'Grab the sites',
            text: 'Grab',
            action: { kind: 'lookup', path: 'test/unifi/site' },
          },
          {
            kind: 'button',
            label: 'Update now',
            text: 'Update',
            action: { kind: 'none', why: 'The image updates itself.' },
          },
        ],
      },
      {
        id: 'fields',
        title: 'Fields',
        entries: [
          { key: 'organizrAPI', kind: 'secret-copy', label: 'Organizr API' },
          { key: 'sonarrURL', kind: 'tags', label: 'URL' },
        ],
      },
      {
        id: 'texts',
        title: 'Texts',
        entries: [
          { kind: 'notice', tone: 'warning', title: 'Careful', body: 'Read this first.' },
          { kind: 'notice', tone: 'danger', body: 'This cannot be undone.' },
          { kind: 'about', title: 'About Sonarr', body: 'What the item does.' },
          { kind: 'socks', app: 'sonarr' },
        ],
      },
    ],
  };
  const KIND_CONFIG = {
    organizrAPI: 'abcdefghij0123456789',
    sonarrURL: 'http://a:8989,http://b:8989',
  };

  it('opens an address of the API at the API, and another address as it is', async () => {
    const open = vi.spyOn(window, 'open').mockReturnValue(null);
    const { sent } = await show(KINDS, { 'GET config': { data: KIND_CONFIG } });

    await fireEvent.click(screen.getByRole('button', { name: 'Open Trakt' }));
    expect(open).toHaveBeenLastCalledWith(
      expect.stringMatching(/^http:\/\/[^/]+\/api\/v2\/oauth\/trakt$/),
      '_blank',
      'noopener',
    );
    await fireEvent.click(screen.getByRole('button', { name: 'Open the map' }));
    expect(open).toHaveBeenLastCalledWith('https://www.latlong.net/', '_blank', 'noopener');
    expect(changes(sent)).toEqual([]);
    open.mockRestore();
  });

  it('looks up the sites and names them', async () => {
    const { sent } = await show(KINDS, {
      'GET config': { data: KIND_CONFIG },
      'POST test/unifi/site': {
        data: { data: [{ name: 'default', desc: 'Home' }, { name: 'shop' }] },
      },
    });

    await fireEvent.click(screen.getByRole('button', { name: 'Grab' }));

    expect(
      await screen.findByText('The names of the sites are: Home: default, shop'),
    ).toHaveAttribute('role', 'status');
    expect(changes(sent)).toEqual([['POST test/unifi/site', undefined]]);
  });

  it('fills the place, the latitude and the longitude from a search, and enables Save', async () => {
    const page: FormPage = {
      id: 'places',
      title: 'Places',
      sections: [
        {
          id: 'where',
          title: 'Where',
          entries: [
            {
              kind: 'place-search',
              label: 'Find a Place',
              path: 'homepage/weather/coordinates',
              latitude: 'lat',
              longitude: 'lon',
              place: 'name',
              wide: true,
            },
            { key: 'lat', kind: 'text', label: 'Latitude' },
            { key: 'lon', kind: 'text', label: 'Longitude' },
            { key: 'name', kind: 'text', label: 'Place Name' },
          ],
        },
      ],
    };
    await show(page, {
      'GET config': { data: { lat: '', lon: '', name: '' } },
      'POST homepage/weather/coordinates': {
        data: [{ label: 'Rome, Lazio, Italy', latitude: 41.89, longitude: 12.51 }],
      },
    });
    expect(screen.getByRole('button', { name: 'Save' })).toBeDisabled();

    await fireEvent.input(screen.getByLabelText('Find a Place'), { target: { value: 'Rome' } });
    await fireEvent.click(screen.getByRole('button', { name: 'Search' }));
    await fireEvent.click(await screen.findByRole('button', { name: 'Rome, Lazio, Italy' }));

    expect(screen.getByLabelText('Latitude')).toHaveValue('41.89');
    expect(screen.getByLabelText('Longitude')).toHaveValue('12.51');
    expect(screen.getByLabelText('Place Name')).toHaveValue('Rome, Lazio, Italy');
    expect(screen.getByRole('button', { name: 'Save' })).toBeEnabled();
  });

  it('says why a button does nothing, and sends nothing', async () => {
    const { sent } = await show(KINDS, { 'GET config': { data: KIND_CONFIG } });
    const before = sent.length;

    await fireEvent.click(screen.getByRole('button', { name: 'Update' }));

    expect(await screen.findByText('The image updates itself.')).toHaveAttribute('role', 'alert');
    expect(sent).toHaveLength(before);
  });

  it('shows and hides a secret, and copies it', async () => {
    const writeText = vi.fn(async () => undefined);
    vi.stubGlobal('navigator', { ...navigator, clipboard: { writeText } });
    await show(KINDS, { 'GET config': { data: KIND_CONFIG } });
    await section('Fields');

    const key = screen.getByLabelText('Organizr API');
    expect(key).toHaveAttribute('type', 'password');
    expect(key).toHaveValue('abcdefghij0123456789');
    await fireEvent.click(screen.getByRole('button', { name: 'Show Organizr API' }));
    expect(key).toHaveAttribute('type', 'text');
    await fireEvent.click(screen.getByRole('button', { name: 'Hide Organizr API' }));
    expect(key).toHaveAttribute('type', 'password');

    await fireEvent.click(screen.getByRole('button', { name: 'Copy Organizr API' }));
    expect(writeText).toHaveBeenCalledWith('abcdefghij0123456789');
  });

  it('shows the stored values of a tags field, and saves an edit as a text with commas', async () => {
    const { sent } = await show(KINDS, {
      'GET config': { data: KIND_CONFIG },
      'PUT config': {},
    });
    await section('Fields');

    expect(screen.getByRole('button', { name: 'Change http://a:8989' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Change http://b:8989' })).toBeInTheDocument();
    await fireEvent.click(screen.getByRole('button', { name: 'Remove http://a:8989' }));
    const box = screen.getByLabelText('URL');
    await fireEvent.input(box, { target: { value: 'http://c:8989' } });
    await fireEvent.keyDown(box, { key: 'Enter' });
    await save();

    expect(await sentBody(sent)).toEqual({ sonarrURL: 'http://b:8989,http://c:8989' });
  });

  it('draws a disabled tags field that cannot be changed', async () => {
    await show(
      {
        id: 'locked',
        title: 'Locked',
        sections: [
          {
            id: 'one',
            title: 'One',
            entries: [{ key: 'sonarrURL', kind: 'tags', label: 'URL', disabled: true }],
          },
        ],
      },
      { 'GET config': { data: KIND_CONFIG } },
    );

    expect(screen.getByLabelText('URL')).toBeDisabled();
    expect(screen.getByRole('button', { name: 'Remove http://a:8989' })).toBeDisabled();
  });

  it('draws the notices with their tone and title, the texts and the socks box', async () => {
    await show(KINDS, { 'GET config': { data: KIND_CONFIG } });
    await section('Texts');

    const careful = screen
      .getByRole('heading', { name: 'Careful', level: 3 })
      .closest('.org-notice');
    expect(careful).toHaveClass('org-notice-warning');
    expect(careful).toHaveTextContent('Read this first.');
    const danger = screen.getByText('This cannot be undone.').closest('.org-notice');
    expect(danger).toHaveClass('org-notice-danger');
    expect(danger?.querySelector('h3')).toBeNull();
    const about = screen
      .getByRole('heading', { name: 'About Sonarr', level: 3 })
      .closest('.org-notice');
    expect(about).toHaveTextContent('What the item does.');
    expect(about).not.toHaveClass('org-notice-warning');
    const socks = screen
      .getByRole('heading', { name: 'API SOCKS', level: 3 })
      .closest('.org-notice');
    expect(socks?.querySelectorAll('code')).toHaveLength(2);
    expect(socks).toHaveTextContent('api/v2/socks/sonarr/');
    expect(socks).toHaveTextContent('api/v2/multiple/socks/sonarr/1/');
  });
});
