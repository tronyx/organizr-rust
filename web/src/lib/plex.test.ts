import { describe, expect, it } from 'vitest';

import { type PlexItem, streamLines, streamsSummary } from './plex';

function item(
  sessionType: string,
  decision: string,
  bandwidth = 0,
  bandwidthType = 'wan',
): PlexItem {
  return {
    type: 'movie',
    title: 'A Film',
    secondaryTitle: '',
    summary: '',
    uid: '1',
    imageURL: '',
    nowPlayingImageURL: '',
    watched: 0,
    state: 'play',
    sessionType,
    bandwidth,
    bandwidthType,
    user: '',
    address: null,
    userStream: {
      stream: decision,
      videoResolution: '1080p',
      videoDecision: decision,
      audioDecision: decision,
      sourceVideoCodec: 'hevc',
      videoCodec: 'h264',
      sourceAudioCodec: 'eac3',
      audioCodec: 'aac',
    },
  };
}

describe('the lines of a stream', () => {
  it('say Direct Play for a stream that plays directly', () => {
    expect(streamLines(item('Direct Playing', 'Direct Play'))).toEqual({
      stream: 'Direct Play',
      video: 'Direct Play',
      audio: 'Direct Play',
    });
  });

  it('say Remux for a Silo stream in another container (D-229)', () => {
    expect(streamLines(item('Direct Playing', 'Remux'))).toEqual({
      stream: 'Remux',
      video: 'Remux',
      audio: 'Remux',
    });
  });

  it('name the codecs of a stream that is encoded again', () => {
    expect(streamLines(item('Transcoding', 'Transcode'))).toEqual({
      stream: 'Transcode',
      video: 'Transcode (hevc → h264 1080p)',
      audio: 'Transcode (eac3 → aac)',
    });
  });
});

describe('the summary of the streams', () => {
  it('splits the bandwidth of Silo into WAN and LAN, as for Plex (D-229)', () => {
    const items = [
      item('Direct Playing', 'Remux', 4000, 'lan'),
      item('Transcoding', 'Transcode', 2000),
    ];
    expect(streamsSummary(items, 'silo')).toBe(
      'Streams: 1 Direct Play(s) & 1 Transcode(s) | Bandwidth: 6.0 Mbps | WAN: 2.0 Mbps | LAN: 4.0 Mbps',
    );
  });

  it('counts live TV that has no method yet on its own, and names no codecs (D-254)', () => {
    const starting = { ...item('Starting', 'Direct Play'), bandwidthType: null, live: true };
    expect(streamsSummary([starting], 'silo')).toBe('Streams: 1 Waiting | Bandwidth: 0.0 Mbps');
    expect(streamLines(starting)).toEqual({ stream: 'Starting', video: null, audio: null });
  });

  it('leaves out the audio of a channel without audio (D-254)', () => {
    const silent = { ...item('Transcoding', 'Transcode'), live: true };
    silent.userStream = { ...silent.userStream, audioDecision: '' };
    expect(streamLines(silent).audio).toBeNull();
  });

  it('counts the live TV of Silo, which goes to no known network (D-254)', () => {
    const live = {
      ...item('Direct Playing', 'Direct Play', 3000),
      bandwidthType: null,
      live: true,
    };
    expect(streamsSummary([live], 'silo')).toBe('Streams: 1 Direct Play(s) | Bandwidth: 3.0 Mbps');
  });
});
