import { describe, expect, it } from 'vitest';

import { debugReport, debugSections } from './debugArea';
import type { Launch } from './types';

const LAUNCH = {
  version: '2.1.5000',
  branch: 'v2-master',
  theme: 'Organizr',
  look: { layout: 'modern' },
  status: { status: 'ok', os: 'Linux' },
  user: {
    username: 'robin',
    group: 'Admin',
    groupID: 0,
    loggedin: true,
    locked: 0,
    authService: 'internal',
    tokenExpire: { date: '2026-12-09 10:00:00.000000' },
    tokenList: [{ id: 1 }, { id: 2 }],
  },
  settings: {
    misc: { authType: 'internal', authBackend: 'plex', authDebug: false, installedPlugins: '' },
    user: { ip: '10.0.0.4', local: true, bypass: false, oAuthLogin: false, agent: 'Firefox' },
    sso: {
      plex: {
        enabled: true,
        cookie: false,
        machineID: true,
        token: true,
        plexAdmin: 'robin',
        strict: false,
        oAuthEnabled: true,
        backend: true,
      },
      ombi: {
        enabled: true,
        cookie: true,
        url: 'https://admin:hunter2@ombi.example.com/?apikey=abc',
        api: true,
      },
      jellyfin: { enabled: false, url: false, ssoUrl: false },
    },
  },
} as unknown as Launch;

describe('debugSections', () => {
  it('shows the install, the request, the account and each service of single sign-on', () => {
    const sections = debugSections(LAUNCH, true);
    const report = debugReport(sections);

    expect(sections.map((section) => section.title)).toEqual([
      'Organizr',
      'Your request',
      'Your account',
      'Single sign-on: Plex',
      'Single sign-on: Tautulli',
      'Single sign-on: Seerr',
      'Single sign-on: Petio',
      'Single sign-on: Ombi',
      'Single sign-on: Jellyfin',
      'Single sign-on: Komga',
      'Single sign-on: Silo',
    ]);
    expect(report).toContain('  Auth Backend: plex');
    expect(report).toContain('  Address as the server sees it: 10.0.0.4');
    expect(report).toContain('  Page on HTTPS: Yes');
    expect(report).toContain('  Group: Admin (0)');
    expect(report).toContain('  Sessions: 2');
    expect(report).toContain('  Session ends: 2026-12-09 10:00:00.000000');
    expect(report).toContain(
      'Single sign-on: Ombi\n  Enabled: Yes\n  Cookie in this browser: Yes\n  Address set: Yes\n  API token set: Yes',
    );
    expect(report).toContain('  Admin set: Yes');
    expect(report).toContain('  Installed Plugins: —');
  });

  it('says when the Tautulli cookie is for a path that Organizr never sees (D-222)', () => {
    const launch = structuredClone(LAUNCH) as unknown as {
      settings: { sso: Record<string, Record<string, unknown>> };
    };
    launch.settings.sso.tautulli = { enabled: true, cookie: null, url: 'x' };
    launch.settings.sso.seerr = { enabled: true, cookie: true, url: 'x', api: true };

    const report = debugReport(debugSections(launch as unknown as Launch, true));

    expect(report).toContain(
      'Single sign-on: Tautulli\n  Enabled: Yes\n  Cookie in this browser: Not visible here: Tautulli is under a path\n',
    );
    expect(report).toContain(
      'Single sign-on: Seerr\n  Enabled: Yes\n  Cookie in this browser: Yes\n',
    );
  });

  it('says that a missing Silo cookie is normal after a visit to Silo (D-231)', () => {
    const launch = structuredClone(LAUNCH) as unknown as {
      settings: { sso: Record<string, Record<string, unknown>> };
    };
    launch.settings.sso.silo = { enabled: true, cookie: false, url: 'x' };
    const missing = debugReport(debugSections(launch as unknown as Launch, true));
    launch.settings.sso.silo = { enabled: true, cookie: true, url: 'x' };
    const present = debugReport(debugSections(launch as unknown as Launch, true));

    expect(missing).toContain(
      'Single sign-on: Silo\n  Enabled: Yes\n  Cookie in this browser: No (normal after a visit to Silo, which takes it)\n  Address set: Yes',
    );
    expect(present).toContain(
      'Single sign-on: Silo\n  Enabled: Yes\n  Cookie in this browser: Yes\n',
    );
  });

  it('never shows the address of a service, which may hold a password', () => {
    const report = debugReport(debugSections(LAUNCH, false));

    expect(report).not.toMatch(/hunter2|apikey|ombi\.example\.com/);
  });
});
