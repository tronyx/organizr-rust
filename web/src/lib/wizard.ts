// What the steps of the set-up wizard share (D-211): the answers of its routes, the
// set-up code that outlives the restart for a new database, and the wait for that restart.

import { api } from './api';

/** The answer of `GET wizard/database`. */
export interface DatabaseState {
  engine: 'sqlite' | 'postgresql';
  /** Whether `ORGANIZR_DATABASE_URL` chose the database, so the wizard cannot. */
  fromEnvironment: boolean;
  /** Whether the wizard chose a database earlier. */
  chosenInWizard: boolean;
  setUp: boolean;
}

/** The report of an import, as `wizard/import/upload` and `wizard/import` answer it. */
export interface ImportReport {
  dryRun: boolean;
  counts: Record<string, number>;
  sessions: number;
  breaking: string[];
  repairs: string[];
  skipped: string[];
  legacySettings: string[];
  retiredSettings: string[];
  tablesNotImported: { table: string; rows: number }[];
  phpFiles: string[];
  /** Pictures in `plugins/images` of the old install that the backup does not hold. */
  missingPictures?: string[];
  notes: string[];
  text: string;
  /** After an import: the token for the download of the key file, or null. */
  keyToken?: string | null;
}

/** The names of the counts of a report, in the order of the report of the server. */
export const COUNT_NAMES: [string, string][] = [
  ['groups', 'groups'],
  ['users', 'users'],
  ['categories', 'categories'],
  ['tabs', 'tabs'],
  ['bookmarkCategories', 'bookmark categories'],
  ['bookmarks', 'bookmarks'],
  ['invites', 'invites'],
  ['chatMessages', 'chat messages'],
  ['settings', 'settings that differ from the default'],
  ['pictures', 'uploaded pictures'],
  ['otherFiles', 'other files'],
];

const CODE_KEY = 'organizr.setupCode';

/** The set-up code that this tab of the browser was given, kept across the restart. */
export function rememberedCode(): string {
  try {
    return sessionStorage.getItem(CODE_KEY) ?? '';
  } catch {
    return '';
  }
}

export function rememberCode(code: string): void {
  try {
    if (code) {
      sessionStorage.setItem(CODE_KEY, code);
    } else {
      sessionStorage.removeItem(CODE_KEY);
    }
  } catch {
    // Without storage, the code is typed again after a restart.
  }
}

/** The state of the database, or null while the server does not answer. */
export async function databaseState(): Promise<DatabaseState | null> {
  try {
    return (await api<DatabaseState>('GET', 'wizard/database')).data;
  } catch {
    return null;
  }
}

/**
 * Waits until the server answers on `engine` after its restart, asking every `every`
 * milliseconds for at most `limit` milliseconds. Gives whether it did.
 */
export async function waitForEngine(
  engine: DatabaseState['engine'],
  limit = 90_000,
  every = 2_000,
): Promise<boolean> {
  const until = Date.now() + limit;
  // The server answers on the old database until it stops.
  await new Promise((done) => setTimeout(done, every));
  while (Date.now() < until) {
    const state = await databaseState();
    if (state?.engine === engine) {
      return true;
    }
    await new Promise((done) => setTimeout(done, every));
  }
  return false;
}

/** Whether the page came over plain HTTP from another computer: the upload is then open. */
export function isOpenConnection(location: Location = window.location): boolean {
  if (location.protocol === 'https:') {
    return false;
  }
  return !['localhost', '127.0.0.1', '[::1]'].includes(location.hostname);
}
