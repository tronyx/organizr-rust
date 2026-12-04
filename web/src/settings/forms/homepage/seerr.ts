// The homepage item Seerr: its card and the page of its settings.

import type { HomepageItemForm } from '../../model';

export const SEERR: HomepageItemForm = {
  id: 'seerr',
  name: 'Seerr',
  image: 'plugins/images/tabs/seerr.png',
  category: 'Requests',
  enabledKey: 'homepageSeerrEnabled',
  license: 'personal',
  page: {
    id: 'homepage-seerr',
    title: 'Seerr',
    sections: [
      {
        id: 'enable',
        title: 'Enable',
        entries: [
          { key: 'homepageSeerrEnabled', kind: 'switch', label: 'Enable' },
          {
            key: 'homepageSeerrAuth',
            kind: 'select',
            label: 'Minimum Authentication',
            source: 'groups',
          },
          {
            kind: 'notice',
            tone: 'info',
            title: 'Attention',
            body: 'Since Organizr supports multiple Request Providers, You must now select which service you want to submit requests through',
            wide: true,
          },
          {
            key: 'defaultRequestService',
            kind: 'select',
            label: 'Default Request Service',
            choices: [
              { label: 'Ombi', value: 'ombi' },
              { label: 'Seerr', value: 'seerr' },
            ],
          },
        ],
      },
      {
        id: 'connection',
        title: 'Connection',
        entries: [
          {
            key: 'seerrURL',
            adminChanges: { key: 'ssoSeerr', values: [true] },
            kind: 'text',
            label: 'URL',
            help: 'Please make sure to use local IP address and port - You also may use local dns name too.',
            placeholder: 'http(s)://hostname:port',
          },
          { key: 'seerrToken', kind: 'secret', label: 'API Key/Token' },
          {
            key: 'seerrFallbackUser',
            kind: 'text',
            label: 'Seerr Fallback User',
            help: 'Organizr will request an Seerr User Token based off of this user credentials',
          },
          {
            key: 'seerrFallbackPassword',
            kind: 'secret',
            label: 'Seerr Fallback Password',
          },
          { key: 'seerrDisableCertCheck', kind: 'switch', label: 'Disable Certificate Check' },
          { key: 'seerrUseCustomCertificate', kind: 'switch', label: 'Use Custom Certificate' },
          {
            kind: 'button',
            label: 'Test Connection',
            help: 'Remember! Please save before using the test button!',
            text: 'Test Connection',
            action: { kind: 'test', path: 'test/seerr', method: 'POST' },
          },
        ],
      },
      {
        id: 'default-filter',
        title: 'Default filter',
        entries: [
          {
            key: 'seerrDefaultFilterAvailable',
            kind: 'switch',
            label: 'Show Available',
            help: 'Show All Available Seerr Requests',
          },
          {
            key: 'seerrDefaultFilterUnavailable',
            kind: 'switch',
            label: 'Show Unavailable',
            help: 'Show All Unavailable Seerr Requests',
          },
          {
            key: 'seerrDefaultFilterApproved',
            kind: 'switch',
            label: 'Show Approved',
            help: 'Show All Approved Seerr Requests',
          },
          {
            key: 'seerrDefaultFilterUnapproved',
            kind: 'switch',
            label: 'Show Unapproved',
            help: 'Show All Unapproved Seerr Requests',
          },
          {
            key: 'seerrDefaultFilterDenied',
            kind: 'switch',
            label: 'Show Denied',
            help: 'Show All Denied Seerr Requests',
          },
        ],
      },
      {
        id: 'options',
        title: 'Options',
        entries: [
          {
            key: 'homepageSeerrRequestAuth',
            kind: 'select',
            label: 'Minimum Group to Request',
            source: 'groups',
          },
          {
            key: 'seerrTvDefault',
            kind: 'select',
            label: 'TV Show Default Request',
            choices: [
              { label: 'All Seasons', value: 'all' },
              { label: 'First Season Only', value: 'first' },
              { label: 'Last Season Only', value: 'last' },
              { label: 'Let User Select', value: 'user' },
            ],
          },
          { key: 'seerrLimitUser', kind: 'switch', label: 'Limit to User' },
          { key: 'seerrLimit', kind: 'number', label: 'Item Limit' },
          { key: 'seerrPrefer4K', kind: 'switch', label: 'Prefer 4K Server' },
          {
            key: 'seerrRefresh',
            kind: 'select',
            label: 'Refresh Seconds',
            choices: [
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
            ],
          },
        ],
      },
    ],
  },
};
