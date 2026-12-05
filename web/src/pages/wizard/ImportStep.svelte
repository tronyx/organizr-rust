<script lang="ts">
  // The move from PHP Organizr in the set-up wizard (D-211): the backup that PHP made is
  // uploaded, the server reports what an import does, and imports it on request. At the
  // end the person downloads the key file and logs in with the old account.
  import { api, apiUrl, failureText, uploadWith } from '../../lib/api';
  import { type ImportReport, isOpenConnection } from '../../lib/wizard';
  import ImportReportView from './ImportReportView.svelte';

  let {
    setupCode,
    onback,
    ondone,
  }: {
    setupCode: string;
    /** Back to the choice between a new install and a move. */
    onback: () => void;
    /** The import is done and the person goes to the login. */
    ondone: () => void;
  } = $props();

  let file = $state<File | null>(null);
  let report = $state<ImportReport | null>(null);
  let finished = $state<ImportReport | null>(null);
  let busy = $state(false);
  let error = $state<string | null>(null);
  const open = isOpenConnection();

  function picked(event: Event) {
    const input = event.currentTarget as HTMLInputElement;
    file = input.files?.[0] ?? null;
  }

  async function send(event: SubmitEvent) {
    event.preventDefault();
    if (!file) {
      return;
    }
    busy = true;
    error = null;
    report = null;
    try {
      report = (
        await uploadWith<ImportReport>('wizard/import/upload', file, 'backup', {
          'X-Setup-Code': setupCode,
        })
      ).data;
    } catch (failure) {
      const text = failureText(failure);
      error = text.includes('status 413')
        ? 'The upload was refused as too large. A reverse proxy in front of Organizr often has a smaller upload limit than the 500 MB of the wizard: raise it, or use the import of the command line.'
        : text;
    } finally {
      busy = false;
    }
  }

  // The backup of PHP holds only its folder `data`: pictures in `plugins/images` of the old
  // install are missing. Each can be uploaded here, and the import then copies it.
  async function sendPicture(path: string, event: Event) {
    const input = event.currentTarget as HTMLInputElement;
    const picture = input.files?.[0];
    if (!picture) {
      return;
    }
    busy = true;
    error = null;
    try {
      report = (
        await uploadWith<ImportReport>(
          'wizard/import/picture',
          picture,
          'picture',
          { 'X-Setup-Code': setupCode },
          { path },
        )
      ).data;
    } catch (failure) {
      error = failureText(failure);
    } finally {
      busy = false;
      input.value = '';
    }
  }

  async function runImport() {
    busy = true;
    error = null;
    try {
      finished = (await api<ImportReport>('POST', 'wizard/import', { setupCode })).data;
    } catch (failure) {
      error = failureText(failure);
    } finally {
      busy = false;
    }
  }
</script>

{#if finished}
  <section class="mx-auto max-w-3xl space-y-6" aria-labelledby="import-done">
    <div class="org-wizard-panel space-y-3">
      <h2 id="import-done" class="org-wizard-heading">The import is complete</h2>
      <p>Your old install is here. Two things are left:</p>
      <ol class="list-decimal space-y-3 pl-6">
        <li>
          {#if finished.keyToken}
            <p>
              <strong>Download your secret key.</strong> It unlocks the passwords and tokens that the
              import stored. Keep it in a safe place, apart from your backups: without it they cannot
              be read again.
            </p>
            <a
              class="btn btn-secondary mt-2"
              href={apiUrl(`wizard/secret-key?token=${encodeURIComponent(finished.keyToken)}`)}
              download="secret.key"
            >
              Download secret.key
            </a>
            <p class="label mt-1 whitespace-normal">The download works until the first login.</p>
          {:else}
            <p>
              <strong>Keep your secret key.</strong> This server reads it from
              <code>ORGANIZR_SECRET_KEY</code>: keep a copy of that value in a safe place, apart
              from your backups.
            </p>
          {/if}
        </li>
        <li>
          <p>
            <strong>Log in with your old user name and password.</strong> Every user logs in again with
            the same password.
          </p>
          <button type="button" class="btn btn-primary mt-2" onclick={ondone}>Log in</button>
        </li>
      </ol>
    </div>
    <ImportReportView report={finished} />
  </section>
{:else if report}
  <section class="mx-auto max-w-3xl space-y-6" aria-labelledby="import-check">
    <div class="org-wizard-panel space-y-2">
      <h2 id="import-check" class="org-wizard-heading">What the import does</h2>
      <p>
        Nothing is written yet. Read the report, above all the breaking changes, then select Import.
      </p>
    </div>
    {#if report.missingPictures?.length}
      <div class="org-wizard-panel space-y-3" role="group" aria-labelledby="import-pictures">
        <h3 id="import-pictures" class="org-wizard-heading">Pictures missing from the backup</h3>
        <p class="whitespace-normal">
          The backup of PHP Organizr holds only its folder <code>data</code>. These pictures were in
          <code>plugins/images</code> of the old install. Copy each one from there and choose it here,
          or skip it and choose another picture after the import.
        </p>
        <ul class="space-y-2">
          {#each report.missingPictures as path (path)}
            <li class="space-y-1">
              <label class="label whitespace-normal break-all" for={`missing-${path}`}>
                {path}
              </label>
              <input
                id={`missing-${path}`}
                type="file"
                class="file-input file-input-sm w-full"
                accept=".gif,.png,.jpg,.jpeg,.webp,.svg,image/*"
                aria-label={`Picture for ${path}`}
                disabled={busy}
                onchange={(event) => sendPicture(path, event)}
              />
            </li>
          {/each}
        </ul>
      </div>
    {/if}
    <ImportReportView {report} />
    {#if error}
      <div role="alert" class="alert alert-error"><span>{error}</span></div>
    {/if}
    <div class="flex flex-wrap gap-2">
      <button type="button" class="btn btn-primary" disabled={busy} onclick={runImport}>
        {#if busy}<span class="loading loading-spinner loading-sm"></span>{/if}
        Import
      </button>
      <button type="button" class="btn" disabled={busy} onclick={() => (report = null)}>
        Choose another backup
      </button>
    </div>
  </section>
{:else}
  <form class="mx-auto max-w-3xl space-y-6" onsubmit={send}>
    <fieldset class="fieldset org-wizard-panel space-y-2">
      <legend class="org-wizard-heading">Move from PHP Organizr</legend>
      <ol class="list-decimal space-y-1 pl-6">
        <li>
          In your old Organizr, open <strong>Settings › System Settings › Backup</strong> and make a backup.
        </li>
        <li>Download that backup: a zip file.</li>
        <li>Choose it here, and select Check backup.</li>
      </ol>
      <p class="label whitespace-normal">
        The old install must have used SQLite, the default of PHP Organizr. Nothing is imported
        before you have read the report.
      </p>
      {#if open}
        <p role="note" class="alert alert-warning whitespace-normal">
          This page is not on HTTPS. The backup holds the password hashes of your users: upload it
          only on a network you trust.
        </p>
      {/if}
      <label class="label" for="php-backup">Backup of PHP Organizr</label>
      <input
        id="php-backup"
        type="file"
        class="file-input w-full"
        accept=".zip,application/zip"
        onchange={picked}
      />
    </fieldset>
    {#if error}
      <div role="alert" class="alert alert-error"><span>{error}</span></div>
    {/if}
    <div class="flex flex-wrap gap-2">
      <button class="btn btn-primary" disabled={busy || !file}>
        {#if busy}<span class="loading loading-spinner loading-sm"></span>{/if}
        Check backup
      </button>
      <button type="button" class="btn" disabled={busy} onclick={onback}>Back</button>
    </div>
  </form>
{/if}
