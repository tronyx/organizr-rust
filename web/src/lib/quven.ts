// The Quven item: the answer of the server and the words of the item. PHP Organizr has no
// such item (D-228).

/** A stream, with the fields that the server sends. */
export interface QuvenStream {
  title: string;
  /** `movie` or `episode`, in lower case. */
  kind: string;
  seriesTitle: string | null;
  seasonNumber: number | null;
  episodeNumber: number | null;
  positionSeconds: number;
  durationSeconds: number | null;
  /** From 0 to 100, when the length is known. */
  progress: number | null;
  /** `DirectPlay`, `DirectStream` or `Transcode`; Quven 1.5.19 and later. */
  playbackMethod: string | null;
  isTranscoding: boolean;
  bitrateKbps: number | null;
  viewer: string | null;
  client: string | null;
  device: string | null;
  platform: string | null;
}

/** A part that failed: the text of the failure. */
export interface QuvenPartError {
  error: string;
}

export interface QuvenStreams {
  items: QuvenStream[];
  totalBitrateKbps: number | null;
  refreshAfterSeconds: number | null;
}

export interface QuvenStatistics {
  movies: number;
  shows: number;
  episodes: number;
  files: number;
  storageBytes: number;
}

/** The answer of `GET homepage/quven/data`. A part that is off is `null`. */
export interface QuvenAnswer {
  server: { name: string; version: string };
  /** The address that opens Quven, or empty. */
  link: string;
  streams: QuvenStreams | QuvenPartError | null;
  statistics: QuvenStatistics | QuvenPartError | null;
  /** The number of streams. */
  badge: number;
}

/** Whether a part of the answer is a failure. */
export function isPartError(part: unknown): part is QuvenPartError {
  return typeof part === 'object' && part !== null && 'error' in part;
}

/**
 * The time until the next load, in milliseconds: the time of the setting, but never less
 * than the requested delay, bounded to 5–60 seconds.
 */
export function nextLoadIn(every: number, answer: QuvenAnswer | null): number {
  const streams = answer?.streams;
  const asked =
    streams && !isPartError(streams) && typeof streams.refreshAfterSeconds === 'number'
      ? Math.min(60, Math.max(5, streams.refreshAfterSeconds)) * 1000
      : 0;
  return Math.max(every, Number.isFinite(asked) ? asked : 0);
}

/** A number with two digits: 5 becomes "05". */
function twoDigits(value: number): string {
  return String(value).padStart(2, '0');
}

/**
 * The title of a stream. An episode names its series, its season and its number:
 * "Harbor Lights S02E05 · The Lighthouse".
 */
export function streamTitle(stream: QuvenStream): string {
  if (!stream.seriesTitle) {
    return stream.title;
  }
  const number =
    stream.seasonNumber !== null && stream.episodeNumber !== null
      ? ` S${twoDigits(stream.seasonNumber)}E${twoDigits(stream.episodeNumber)}`
      : '';
  return stream.title
    ? `${stream.seriesTitle}${number} · ${stream.title}`
    : `${stream.seriesTitle}${number}`;
}

/** The icon of the kind of a stream, as no poster shows. */
export function kindIcon(stream: QuvenStream): string {
  return stream.kind === 'episode' || stream.seriesTitle ? 'mdi-television' : 'mdi-movie';
}

/** How a stream plays, in words, or empty when Quven did not say. */
export function methodText(stream: QuvenStream): string {
  const method = stream.playbackMethod?.trim() ?? '';
  if (method) {
    // `DirectPlay` becomes "Direct Play".
    return method.replace(/([a-z])([A-Z])/g, '$1 $2');
  }
  return stream.isTranscoding ? 'Transcode' : '';
}

/** Whether a stream is transcoded. */
export function isTranscoded(stream: QuvenStream): boolean {
  return stream.isTranscoding || stream.playbackMethod?.toLowerCase() === 'transcode';
}

/** A bit rate in words: "800 kbps" or "8.0 Mbps". */
export function bitrateText(kbps: number | null | undefined): string {
  if (typeof kbps !== 'number' || !Number.isFinite(kbps) || kbps <= 0) {
    return '';
  }
  return kbps < 1000 ? `${Math.round(kbps)} kbps` : `${(kbps / 1000).toFixed(1)} Mbps`;
}

/** A number of bytes in words, in steps of 1000: "22.0 TB". */
export function bytesText(bytes: number): string {
  const units = ['B', 'kB', 'MB', 'GB', 'TB', 'PB'];
  let size = Number.isFinite(bytes) && bytes > 0 ? bytes : 0;
  let unit = 0;
  while (size >= 1000 && unit < units.length - 1) {
    size /= 1000;
    unit += 1;
  }
  return unit === 0 ? `${size} B` : `${size.toFixed(1)} ${units[unit]}`;
}

/** A count with separators: 3,120. */
export function countText(count: number): string {
  return (Number.isFinite(count) ? count : 0).toLocaleString('en-US');
}

/** A time of a stream: "42:05" or "1:02:05". */
export function timeText(seconds: number): string {
  const whole = Math.max(0, Math.floor(seconds));
  const hours = Math.floor(whole / 3600);
  const minutes = Math.floor((whole % 3600) / 60);
  const rest = whole % 60;
  return hours > 0
    ? `${hours}:${twoDigits(minutes)}:${twoDigits(rest)}`
    : `${minutes}:${twoDigits(rest)}`;
}

/** The client, the device and the platform of a stream, as far as Quven names them. */
export function deviceText(stream: QuvenStream): string {
  return [stream.client, stream.device, stream.platform]
    .filter((part): part is string => Boolean(part))
    .join(' · ');
}

/** The tiles of the library statistics: their label, their value and their icon. */
export function statisticTiles(
  statistics: QuvenStatistics,
): { label: string; value: string; icon: string }[] {
  return [
    { label: 'Movies', value: countText(statistics.movies), icon: 'mdi-movie' },
    { label: 'Shows', value: countText(statistics.shows), icon: 'mdi-television' },
    { label: 'Episodes', value: countText(statistics.episodes), icon: 'mdi-filmstrip' },
    { label: 'Files', value: countText(statistics.files), icon: 'mdi-file-multiple' },
    { label: 'Storage', value: bytesText(statistics.storageBytes), icon: 'mdi-harddisk' },
  ];
}
