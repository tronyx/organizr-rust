// What the downloader items of the homepage share: the name and the picture of each
// downloader, and the sizes and numbers as PHP Organizr writes them in its queues.

/** The downloaders of the homepage, by the kind of their item. */
export type DownloaderKind =
  | 'sabnzbd'
  | 'nzbget'
  | 'transmission'
  | 'qbittorrent'
  | 'deluge'
  | 'rtorrent'
  | 'utorrent'
  | 'jdownloader'
  | 'shelfmark'
  | 'sonarrqueue'
  | 'radarrqueue';

/** The name and the picture of each downloader, as PHP Organizr shows them. Shelfmark is
 *  an item of this application only. */
export const DOWNLOADERS: Record<DownloaderKind, { name: string; picture: string }> = {
  sabnzbd: { name: 'SABnzbd', picture: 'plugins/images/tabs/sabnzbd.png' },
  nzbget: { name: 'NZBGet', picture: 'plugins/images/tabs/nzbget.png' },
  transmission: { name: 'Transmission', picture: 'plugins/images/tabs/transmission.png' },
  qbittorrent: { name: 'qBittorrent', picture: 'plugins/images/tabs/qBittorrent.png' },
  deluge: { name: 'Deluge', picture: 'plugins/images/tabs/deluge.png' },
  rtorrent: { name: 'rTorrent', picture: 'plugins/images/tabs/rTorrent.png' },
  utorrent: { name: 'uTorrent', picture: 'plugins/images/tabs/utorrent.png' },
  jdownloader: { name: 'JDownloader', picture: 'plugins/images/tabs/jdownloader.png' },
  // An item of this application only (D-227).
  shelfmark: { name: 'Shelfmark', picture: 'plugins/images/tabs/shelfmark.png' },
  sonarrqueue: { name: 'Sonarr', picture: 'plugins/images/tabs/sonarr.png' },
  radarrqueue: { name: 'Radarr', picture: 'plugins/images/tabs/radarr.png' },
};

/** Whether a kind of item is a downloader. */
export function isDownloader(kind: string): kind is DownloaderKind {
  return Object.hasOwn(DOWNLOADERS, kind);
}

/** The key of the context that tells a downloader it stands in the combined item. */
export const COMBINED = Symbol('combined downloaders');

const DECIMAL = ['kB', 'MB', 'GB', 'TB', 'PB', 'EB'];
const BINARY = ['KiB', 'MiB', 'GiB', 'TiB', 'PiB', 'EiB'];

/**
 * A number of bytes as PHP Organizr's `humanFileSize` writes it: in steps of 1000 ("kB",
 * "MB") when `decimal` is true, else in steps of 1024 ("KiB", "MiB"), with one digit
 * after the point. Nothing for a value that is no number, and "?" for -1, which the
 * services send for "not known".
 */
export function sizeText(bytes: unknown, decimal = false): string {
  if (bytes === null || bytes === undefined || bytes === '') {
    return '';
  }
  let size = Number(bytes);
  if (!Number.isFinite(size)) {
    return '';
  }
  if (size === -1) {
    return '?';
  }
  const step = decimal ? 1000 : 1024;
  if (Math.abs(size) < step) {
    return `${size} B`;
  }
  const units = decimal ? DECIMAL : BINARY;
  let unit = -1;
  do {
    size /= step;
    unit += 1;
  } while (Math.abs(size) >= step && unit < units.length - 1);
  return `${size.toFixed(1)} ${units[unit]}`;
}

/** Bytes a second, as `sizeText` writes them, with "/s". No value is 0 B/s, as in PHP. */
export function speedText(bytes: unknown, decimal = false): string {
  const text = sizeText(bytes || 0, decimal);
  return text === '' || text === '?' ? text : `${text}/s`;
}

/** A share from 0 to 1 as a whole percent from 0 to 100, rounded down as in PHP. */
export function percentOfShare(share: unknown): number {
  const number = Number(share);
  return Number.isFinite(number) ? Math.floor(Math.min(Math.max(number, 0), 1) * 100) : 0;
}

/** A percent from 0 to 100, also as text ("45.3%"), as a whole percent, rounded down. */
export function wholePercent(percent: unknown): number {
  const number = typeof percent === 'string' ? Number.parseFloat(percent) : Number(percent);
  return Number.isFinite(number) ? Math.floor(Math.min(Math.max(number, 0), 100)) : 0;
}
