// The homepage item Shelfmark: its card and the page of its settings. PHP Organizr has no
// such item (D-227).

import type { HomepageItemForm } from '../../model';

export const SHELFMARK: HomepageItemForm = {
  id: 'shelfmark',
  name: 'Shelfmark',
  image: 'plugins/images/tabs/shelfmark.png',
  category: 'Downloader',
  enabledKey: 'homepageShelfmarkEnabled',
  page: {
    id: 'homepage-shelfmark',
    title: 'Shelfmark',
    sections: [
      {
        id: 'enable',
        title: 'Enable',
        entries: [
          { key: 'homepageShelfmarkEnabled', kind: 'switch', label: 'Enable' },
          {
            key: 'homepageShelfmarkAuth',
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
            key: 'shelfmarkURL',
            kind: 'text',
            label: 'URL',
            help: 'Please make sure to use local IP address and port - You also may use local dns name too.',
            placeholder: 'http(s)://hostname:port',
          },
          {
            key: 'shelfmarkToken',
            kind: 'secret',
            label: 'API Key',
            help: "Shelfmark's admin key (SHELFMARK_API_KEY). It gives full control of Shelfmark; Organizr only reads with it. Leave it empty when Shelfmark runs without authentication.",
          },
          {
            key: 'shelfmarkDisableCertCheck',
            kind: 'switch',
            label: 'Disable Certificate Check',
          },
          {
            key: 'shelfmarkUseCustomCertificate',
            kind: 'switch',
            label: 'Use Custom Certificate',
          },
          {
            kind: 'button',
            label: 'Test Connection',
            help: 'Remember! Please save before using the test button!',
            text: 'Test Connection',
            action: { kind: 'test', path: 'test/shelfmark', method: 'POST' },
          },
        ],
      },
      {
        id: 'options',
        title: 'Options',
        entries: [
          {
            key: 'homepageShelfmarkRefresh',
            kind: 'select',
            label: 'Refresh Seconds',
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
          {
            key: 'homepageShelfmarkShowType',
            kind: 'switch',
            label: 'Show Type',
            help: 'Shows whether a request is for an e-book or an audiobook',
          },
          {
            key: 'homepageShelfmarkCombine',
            kind: 'switch',
            label: 'Add to Combined Downloader',
          },
        ],
      },
    ],
  },
};
