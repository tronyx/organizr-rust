// The homepage item Silo: its card and the page of its settings. Silo is no server of
// PHP Organizr; this item uses Silo's own API (D-229).

import type { HomepageItemForm } from '../../model';

/** The choices of the refresh time of a list, as for the other media servers. */
const REFRESH_CHOICES = [
  { label: '2.5', value: '2500' },
  { label: '5', value: '5000' },
  { label: '10', value: '10000' },
  { label: '15', value: '15000' },
  { label: '30', value: '30000' },
  { label: '60 [1 Minute]', value: '60000' },
  { label: '300 [5 Minutes]', value: '300000' },
  { label: '600 [10 Minutes]', value: '600000' },
  { label: '900 [15 Minutes]', value: '900000' },
  { label: '1800 [30 Minutes]', value: '1800000' },
  { label: '3600 [1 Hour]', value: '3600000' },
];

export const SILO: HomepageItemForm = {
  id: 'silo',
  name: 'Silo',
  image: 'plugins/images/tabs/silo.png',
  category: 'Media Server',
  enabledKey: 'homepageSiloEnabled',
  license: 'personal',
  page: {
    id: 'homepage-silo',
    title: 'Silo',
    sections: [
      {
        id: 'enable',
        title: 'Enable',
        entries: [
          { key: 'homepageSiloEnabled', kind: 'switch', label: 'Enable' },
          {
            key: 'homepageSiloAuth',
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
            key: 'siloURL',
            adminChanges: [
              { key: 'authBackend', values: ['silo'] },
              { key: 'ssoSilo', values: [true] },
            ],
            kind: 'text',
            label: 'URL',
            help: 'Please make sure to use local IP address and port - You also may use local dns name too.',
            placeholder: 'http(s)://hostname:port',
          },
          {
            key: 'siloToken',
            kind: 'secret',
            label: 'API Key',
            help: 'An API key (sa_...) of an administrator account. In Silo, open Settings › API Keys. Active streams need an administrator.',
          },
          { key: 'siloDisableCertCheck', kind: 'switch', label: 'Disable Certificate Check' },
          { key: 'siloUseCustomCertificate', kind: 'switch', label: 'Use Custom Certificate' },
          {
            kind: 'button',
            label: 'Test Connection',
            help: 'Remember! Please save before using the test button!',
            text: 'Test Connection',
            action: { kind: 'test', path: 'test/silo', method: 'POST' },
          },
        ],
      },
      {
        id: 'active-streams',
        title: 'Active streams',
        entries: [
          { key: 'homepageSiloStreams', kind: 'switch', label: 'Enable' },
          {
            key: 'homepageSiloStreamsAuth',
            kind: 'select',
            label: 'Minimum Authentication',
            source: 'groups',
          },
          { key: 'homepageShowStreamNames', kind: 'switch', label: 'User Information' },
          {
            key: 'homepageShowStreamNamesAuth',
            kind: 'select',
            label: 'Minimum Authentication',
            source: 'groups',
          },
          {
            key: 'homepageStreamRefresh',
            kind: 'select',
            label: 'Refresh Seconds',
            choices: REFRESH_CHOICES,
          },
        ],
      },
      {
        id: 'recent-items',
        title: 'Recent items',
        entries: [
          { key: 'homepageSiloRecent', kind: 'switch', label: 'Enable' },
          {
            key: 'homepageSiloRecentAuth',
            kind: 'select',
            label: 'Minimum Authentication',
            source: 'groups',
          },
          { key: 'homepageRecentLimit', kind: 'number', label: 'Item Limit' },
          {
            key: 'homepageRecentRefresh',
            kind: 'select',
            label: 'Refresh Seconds',
            choices: REFRESH_CHOICES,
          },
        ],
      },
      {
        id: 'options',
        title: 'Options',
        entries: [
          {
            key: 'homepageSiloLink',
            kind: 'text',
            label: 'Silo Homepage Link URL',
            help: 'Available variables: {id}',
          },
          {
            key: 'cacheImageSize',
            kind: 'select',
            label: 'Image Cache Quality',
            choices: [
              { label: 'Low', value: '.5' },
              { label: '1x', value: '1' },
              { label: '2x', value: '2' },
              { label: '3x', value: '3' },
            ],
          },
        ],
      },
    ],
  },
};
