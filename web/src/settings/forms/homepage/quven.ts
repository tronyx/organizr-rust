// The homepage item Quven: its card and the page of its settings. PHP Organizr has no such
// item (D-228).

import type { HomepageItemForm } from '../../model';

export const QUVEN: HomepageItemForm = {
  id: 'quven',
  name: 'Quven',
  image: 'plugins/images/tabs/quven.png',
  category: 'Media Server',
  enabledKey: 'homepageQuvenEnabled',
  page: {
    id: 'homepage-quven',
    title: 'Quven',
    sections: [
      {
        id: 'enable',
        title: 'Enable',
        entries: [
          { key: 'homepageQuvenEnabled', kind: 'switch', label: 'Enable' },
          {
            key: 'homepageQuvenAuth',
            kind: 'select',
            label: 'Minimum Authentication',
            source: 'groups',
          },
        ],
      },
      {
        id: 'connection',
        title: 'Connection',
        entries: [
          {
            key: 'quvenURL',
            kind: 'text',
            label: 'URL',
            help: 'Please make sure to use local IP address and port - You also may use local dns name too. Quven listens on port 5181.',
            placeholder: 'http(s)://hostname:5181',
          },
          {
            key: 'quvenToken',
            kind: 'secret',
            label: 'Integration Key',
            help: 'Make a key in Quven under Settings, Integration keys. It starts with qvn_ and can only read.',
          },
          {
            key: 'quvenDisableCertCheck',
            kind: 'switch',
            label: 'Disable Certificate Check',
          },
          {
            key: 'quvenUseCustomCertificate',
            kind: 'switch',
            label: 'Use Custom Certificate',
          },
          {
            kind: 'button',
            label: 'Test Connection',
            help: 'Remember! Please save before using the test button!',
            text: 'Test Connection',
            action: { kind: 'test', path: 'test/quven', method: 'POST' },
          },
        ],
      },
      {
        id: 'options',
        title: 'Options',
        entries: [
          {
            key: 'homepageQuvenStreams',
            kind: 'switch',
            label: 'Now Playing',
            help: 'Shows what plays now, with the viewer, the device, the progress and how it plays',
          },
          {
            key: 'homepageQuvenStatistics',
            kind: 'switch',
            label: 'Library Statistics',
            help: 'Shows the number of films, series, episodes and files, and the storage they use',
          },
          {
            key: 'homepageQuvenRefresh',
            kind: 'select',
            label: 'Refresh Seconds',
            help: 'Quven allows 120 requests a minute for a key, so the item never refreshes faster than Quven asks',
            choices: [
              { label: '5', value: '5000' },
              { label: '10', value: '10000' },
              { label: '15', value: '15000' },
              { label: '30', value: '30000' },
              { label: '60 [1 Minute]', value: '60000' },
              { label: '300 [5 Minutes]', value: '300000' },
              { label: '600 [10 Minutes]', value: '600000' },
            ],
          },
        ],
      },
    ],
  },
};
