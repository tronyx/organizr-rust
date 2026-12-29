// The items of Plex, Emby, Jellyfin and Silo on the homepage. The server builds the
// items of the four media servers in one form.

/** A media server that the homepage shows. Silo is no server of PHP Organizr (D-229). */
export type MediaService = 'plex' | 'emby' | 'jellyfin' | 'silo';

/** The names of the media servers, as titles show them. */
export const SERVICE_NAMES: Record<MediaService, string> = {
  plex: 'Plex',
  emby: 'Emby',
  jellyfin: 'Jellyfin',
  silo: 'Silo',
};

/**
 * The icon of the link that opens an item in the server: a glyph of the icon font of
 * Organizr 2.1.5000, or a logo for a server that the font has no glyph of. Jellyfin
 * keeps the fish of PHP Organizr; Silo shows its own logo (D-229).
 */
export const SERVICE_ICONS: Record<MediaService, { glyph: string } | { image: string }> = {
  plex: { glyph: 'plex' },
  emby: { glyph: 'emby' },
  jellyfin: { glyph: 'fish' },
  silo: { image: 'plugins/images/tabs/silo.png' },
};

/**
 * One item of a media server, as the routes under `homepage/plex/`, `homepage/emby/`
 * `homepage/jellyfin/` and `homepage/silo/` describe it.
 */
export interface PlexItem {
  /** `tv`, `movie`, `music`, `clip` or `video`. */
  type: string;
  title: string;
  secondaryTitle: string;
  summary: string;
  uid: string;
  /** The key that the `metadata` route of the server takes. Some items have none. */
  metadataKey?: string;
  /** The address of the poster. */
  imageURL: string;
  /** The address of the wide picture. */
  nowPlayingImageURL: string;
  nowPlayingTitle?: string;
  /** Emby and Jellyfin send the year of a film as a number, and nothing for an album. */
  nowPlayingBottom?: string | number | null;
  /** Whether this is live TV, which has no length; its picture is the logo of the channel. */
  live?: boolean;
  /** How much was watched, in percent. */
  watched: number;
  /** `play` or `pause`, or `wait` for live TV that starts or has lost its source. */
  state: string;
  /** `Transcoding` or `Direct Playing`, or for live TV `Starting`, `Reconnecting` or `Live`. */
  sessionType: string;
  /** The bandwidth of a stream in kbps, and whether it goes to the `lan` or the `wan`. */
  bandwidth?: string | number | null;
  bandwidthType?: string | null;
  /** Who plays. Empty for a caller who does not see the names. */
  user: string;
  /** The address of the item in the web interface of the server, when there is one. */
  address: string | null;
  /** Whether the address opens in the Organizr tab of `tabName`, as PHP's "Tab Name". */
  openTab?: boolean;
  /** The Organizr tab of the server: its name, or its id. */
  tabName?: string;
  /** Plex sends the resolution as a text. Emby and Jellyfin send the width in pixels. */
  userStream?: {
    platform?: string;
    product?: string;
    device?: string;
    videoResolution?: string | number;
    /** `directplay`, `copy` or `transcode`. */
    stream?: string;
    videoDecision?: string;
    sourceVideoCodec?: string;
    videoCodec?: string;
    audioDecision?: string;
    sourceAudioCodec?: string;
    audioCodec?: string;
  };
  /** The address of the player, and the picture of the user. */
  userAddress?: string | null;
  userThumb?: string | null;
  /** The address that asks the server for the wide picture anew. */
  nowPlayingOriginalImage?: string | null;
  metadata?: {
    summary?: string;
    rating?: string;
    year?: string | number;
    studio?: string;
    tagline?: string;
    genres?: string[] | '';
    actors?: { name: string; role: string }[] | '';
  };
}

/** The answer of the routes that list items. */
export interface PlexAnswer {
  content?: PlexItem[];
}

/**
 * The address of a picture of an item, or nothing when the server names the picture
 * that stands for "no picture", or a picture of Emby or Jellyfin without a type.
 */
export function pictureAddress(address: string | undefined): string | null {
  if (!address || address.startsWith('plugins/images/homepage/') || address.includes('&type=&')) {
    return null;
  }
  return address;
}

/** The picture that PHP Organizr shows for a poster it does not have: "Poster coming soon". */
export const NO_POSTER = 'plugins/images/homepage/no-list.png';

/** The address of a poster, or the picture for a poster that is missing. */
export function posterAddress(address: string | undefined): string {
  return pictureAddress(address) ?? NO_POSTER;
}

/** Shows the picture for a missing poster instead of a poster that does not load. */
export function showNoPoster(event: Event): void {
  const image = event.currentTarget as HTMLImageElement;
  if (!image.src.endsWith(NO_POSTER)) {
    image.src = NO_POSTER;
  }
}

/** The address of an item in the web interface of its server, when it is a web address. */
export function linkOf(item: PlexItem): string | null {
  const address = (item.address ?? '').trim();
  return /^https?:\/\//.test(address) ? address : null;
}

/** The second line under the title of an item, when it says more than the title. */
export function subtitleOf(item: PlexItem): string {
  return item.secondaryTitle && item.secondaryTitle !== item.title ? item.secondaryTitle : '';
}

/** How a stream reaches its player, in a few words: "1080 · Direct Playing · Chrome". */
export function streamText(item: PlexItem): string {
  const stream = item.userStream;
  // A number is the width of the picture, which says little, so it is left out.
  const resolution =
    typeof stream?.videoResolution === 'string' && stream.videoResolution !== ''
      ? /^\d+$/.test(stream.videoResolution)
        ? `${stream.videoResolution}p`
        : stream.videoResolution
      : '';
  return [resolution, item.sessionType, stream?.platform || stream?.product || '']
    .filter((part) => part !== '')
    .join(' · ');
}

/** The icon of the kind of an item on its stream card, as PHP Organizr draws it. */
export function streamIcon(item: PlexItem): string {
  return (
    {
      music: 'icon-music-tone-alt',
      movie: 'icon-film',
      tv: 'icon-screen-desktop',
      video: 'icon-screen-film',
    }[item.type] ?? ''
  );
}

/**
 * The summary of the streams of a server, as the info badge of PHP Organizr says it:
 * "Streams: 2 Direct Play(s) | Bandwidth: 12.4 Mbps | WAN: 12.4 Mbps". PHP shows the WAN
 * and the LAN parts for Plex only; Silo shows them too.
 */
export function streamsSummary(items: PlexItem[], service: MediaService): string {
  let direct = 0;
  let transcode = 0;
  let waiting = 0;
  const bandwidth = { wan: 0, lan: 0 };
  // Silo does not say where live TV goes (D-254).
  let elsewhere = 0;
  for (const item of items) {
    if (item.sessionType === 'Direct Playing') {
      direct += 1;
    } else if (item.live && item.sessionType !== 'Transcoding') {
      waiting += 1;
    } else {
      transcode += 1;
    }
    const kind = item.bandwidthType;
    if (kind === 'wan' || kind === 'lan') {
      bandwidth[kind] += Number(item.bandwidth) || 0;
    } else if (item.live) {
      elsewhere += Number(item.bandwidth) || 0;
    }
  }
  const mbps = (kbps: number) => `${(kbps / 1000).toFixed(1)} Mbps`;
  const counts = [
    direct > 0 ? `${direct} Direct Play(s)` : '',
    transcode > 0 ? `${transcode} Transcode(s)` : '',
    waiting > 0 ? `${waiting} Waiting` : '',
  ].filter((part) => part !== '');
  const parts = [`Streams: ${counts.join(' & ')}`];
  // Silo, like Plex, says whether a stream is local (D-229).
  if (service === 'plex' || service === 'silo') {
    parts.push(`Bandwidth: ${mbps(bandwidth.wan + bandwidth.lan + elsewhere)}`);
    if (bandwidth.wan !== 0) {
      parts.push(`WAN: ${mbps(bandwidth.wan)}`);
    }
    if (bandwidth.lan !== 0) {
      parts.push(`LAN: ${mbps(bandwidth.lan)}`);
    }
  } else {
    parts.push(`Bandwidth: ${mbps(bandwidth.wan)}`);
  }
  return parts.join(' | ');
}

/** How a stream plays, as the lines Stream, Video and Audio of the pop-up of PHP Organizr. */
export function streamLines(item: PlexItem): {
  stream: string;
  video: string | null;
  audio: string | null;
} {
  const stream = item.userStream ?? {};
  if (item.live && item.sessionType !== 'Direct Playing' && item.sessionType !== 'Transcoding') {
    return { stream: item.sessionType, video: null, audio: null };
  }
  // A channel can have no audio.
  const silent = item.live === true && !stream.audioDecision;
  const hasVideo = stream.videoResolution !== undefined && stream.videoResolution !== '';
  if (item.sessionType === 'Direct Playing') {
    // Silo names a remux, which encodes nothing again (D-229).
    const how = stream.videoDecision === 'Remux' ? 'Remux' : 'Direct Play';
    return { stream: how, video: hasVideo ? how : null, audio: silent ? null : how };
  }
  return {
    stream: stream.stream ?? '',
    video: hasVideo
      ? `${stream.videoDecision ?? ''} (${stream.sourceVideoCodec ?? ''} → ${stream.videoCodec ?? ''} ${String(stream.videoResolution)})`
      : null,
    audio: silent
      ? null
      : `${stream.audioDecision ?? ''} (${stream.sourceAudioCodec ?? ''} → ${stream.audioCodec ?? ''})`,
  };
}
