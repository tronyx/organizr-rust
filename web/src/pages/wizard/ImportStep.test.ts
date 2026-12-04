import { fireEvent, render, screen } from '@testing-library/svelte';
import { describe, expect, it, vi } from 'vitest';

import { stubApi } from '../../test-helpers';
import ImportStep from './ImportStep.svelte';

const CODE = 'K7QM-2XWD-9RTB';

function report(more: Record<string, unknown> = {}) {
  return {
    dryRun: true,
    counts: { groups: 6, users: 14, tabs: 23, pictures: 0 },
    sessions: 31,
    breaking: ['Service addresses that are only a path work only on the Allowed Hosts.'],
    repairs: ['The tab "plex" is now called "plex (2)".'],
    skipped: [],
    legacySettings: [],
    retiredSettings: [],
    tablesNotImported: [{ table: 'options', rows: 3 }],
    phpFiles: [],
    notes: [],
    text: 'Dry run: nothing was written.',
    ...more,
  };
}

async function chooseFile() {
  const file = new File(['zip'], 'backup.zip', { type: 'application/zip' });
  await fireEvent.change(screen.getByLabelText('Backup of PHP Organizr'), {
    target: { files: [file] },
  });
}

describe('ImportStep', () => {
  it('uploads the backup with the code in a header and shows the report', async () => {
    stubApi({ 'POST wizard/import/upload': { data: report() } });
    render(ImportStep, { setupCode: CODE, onback: vi.fn(), ondone: vi.fn() });
    await chooseFile();

    await fireEvent.click(screen.getByRole('button', { name: 'Check backup' }));

    expect(
      await screen.findByRole('heading', { name: 'What the import does' }),
    ).toBeInTheDocument();
    expect(screen.getByText('users')).toBeInTheDocument();
    expect(screen.getByText(/Breaking changes for this install/)).toBeInTheDocument();
    expect(screen.getByText(/plex \(2\)/)).toBeInTheDocument();
    expect(screen.getByText(/The table options \(3 rows\)/)).toBeInTheDocument();
    const call = vi.mocked(fetch).mock.calls[0];
    const init = call?.[1] as RequestInit;
    expect((init.headers as Record<string, string>)['X-Setup-Code']).toBe(CODE);
    expect(init.body).toBeInstanceOf(FormData);
    expect((init.body as FormData).get('backup')).toBeInstanceOf(File);
  });

  it('uploads a picture that the backup is missing and shows the new report', async () => {
    const path = 'plugins/images/groups/editors.png';
    stubApi({
      'POST wizard/import/upload': { data: report({ missingPictures: [path] }) },
      'POST wizard/import/picture': { data: report({ missingPictures: [] }) },
    });
    render(ImportStep, { setupCode: CODE, onback: vi.fn(), ondone: vi.fn() });
    await chooseFile();
    await fireEvent.click(screen.getByRole('button', { name: 'Check backup' }));
    expect(
      await screen.findByRole('heading', { name: 'Pictures missing from the backup' }),
    ).toBeInTheDocument();

    const picture = new File(['png'], 'editors.png', { type: 'image/png' });
    await fireEvent.change(screen.getByLabelText(`Picture for ${path}`), {
      target: { files: [picture] },
    });

    await vi.waitFor(() =>
      expect(
        screen.queryByRole('heading', { name: 'Pictures missing from the backup' }),
      ).not.toBeInTheDocument(),
    );
    const call = vi.mocked(fetch).mock.calls[1];
    expect(String(call?.[0])).toContain('wizard/import/picture');
    const init = call?.[1] as RequestInit;
    expect((init.headers as Record<string, string>)['X-Setup-Code']).toBe(CODE);
    expect((init.body as FormData).get('path')).toBe(path);
    expect((init.body as FormData).get('picture')).toBeInstanceOf(File);
  });

  it('says why a backup cannot be used', async () => {
    stubApi({
      'POST wizard/import/upload': {
        status: 422,
        message: 'this backup holds no SQLite database',
        data: false,
      },
    });
    render(ImportStep, { setupCode: CODE, onback: vi.fn(), ondone: vi.fn() });
    await chooseFile();
    await fireEvent.click(screen.getByRole('button', { name: 'Check backup' }));

    expect(await screen.findByRole('alert')).toHaveTextContent('no SQLite database');
  });

  it('imports, offers the key file, and goes to the login', async () => {
    const sent = stubApi({
      'POST wizard/import/upload': { data: report() },
      'POST wizard/import': { data: report({ dryRun: false, keyToken: 'abc123' }) },
    });
    const ondone = vi.fn();
    render(ImportStep, { setupCode: CODE, onback: vi.fn(), ondone });
    await chooseFile();
    await fireEvent.click(screen.getByRole('button', { name: 'Check backup' }));
    await fireEvent.click(await screen.findByRole('button', { name: 'Import' }));

    expect(
      await screen.findByRole('heading', { name: 'The import is complete' }),
    ).toBeInTheDocument();
    expect(sent.find((request) => request.path === 'wizard/import')?.body).toEqual({
      setupCode: CODE,
    });
    const download = screen.getByRole('link', { name: 'Download secret.key' });
    expect(download.getAttribute('href')).toContain('api/v2/wizard/secret-key?token=abc123');
    await fireEvent.click(screen.getByRole('button', { name: 'Log in' }));
    expect(ondone).toHaveBeenCalledOnce();
  });

  it('names the variable when the server keeps no key file', async () => {
    stubApi({
      'POST wizard/import/upload': { data: report() },
      'POST wizard/import': { data: report({ dryRun: false, keyToken: null }) },
    });
    render(ImportStep, { setupCode: CODE, onback: vi.fn(), ondone: vi.fn() });
    await chooseFile();
    await fireEvent.click(screen.getByRole('button', { name: 'Check backup' }));
    await fireEvent.click(await screen.findByRole('button', { name: 'Import' }));

    expect(await screen.findByText('ORGANIZR_SECRET_KEY')).toBeInTheDocument();
    expect(screen.queryByRole('link', { name: 'Download secret.key' })).toBeNull();
  });
});
