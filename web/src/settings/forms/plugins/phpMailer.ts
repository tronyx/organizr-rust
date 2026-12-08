// The settings of the mail plugin, PHP Mailer in PHP and E-mail here (D-223).

import type { FormPage } from '../../model';

export const PHP_MAILER_PLUGIN: FormPage = {
  id: 'plugin-php-mailer',
  title: 'E-mail',
  sections: [
    {
      id: 'host',
      title: 'Host',
      entries: [
        { key: 'PHPMAILER-smtpHost', kind: 'text', label: 'SMTP Host', adminChanges: true },
        { key: 'PHPMAILER-smtpHostPort', kind: 'text', label: 'SMTP Port', adminChanges: true },
      ],
    },
    {
      id: 'authentication',
      title: 'Authentication',
      entries: [
        { key: 'PHPMAILER-smtpHostUsername', kind: 'text', label: 'Username', adminChanges: true },
        {
          key: 'PHPMAILER-smtpHostPassword',
          kind: 'secret',
          label: 'Password',
          adminChanges: true,
        },
        {
          key: 'PHPMAILER-smtpHostAuth',
          kind: 'switch',
          label: 'Authentication',
          adminChanges: true,
        },
        {
          key: 'PHPMAILER-smtpHostType',
          kind: 'select',
          label: 'Authentication Type',
          choices: [
            { label: 'tls', value: 'tls' },
            { label: 'ssl', value: 'ssl' },
            { label: 'off', value: 'n/a' },
          ],
          adminChanges: true,
        },
        {
          key: 'PHPMAILER-verifyCert',
          kind: 'switch',
          label: 'Verify Certificate',
          adminChanges: true,
        },
      ],
    },
    {
      id: 'sender',
      title: 'Sender',
      entries: [
        {
          key: 'PHPMAILER-smtpHostSenderName',
          kind: 'text',
          label: 'Sender Name',
          adminChanges: true,
        },
        {
          key: 'PHPMAILER-smtpHostSenderEmail',
          kind: 'text',
          label: 'Sender Email',
          placeholder: 'i.e. same as username',
          adminChanges: true,
        },
      ],
    },
    {
      id: 'test-and-options',
      title: 'Test and options',
      entries: [
        {
          kind: 'button',
          label: 'Send Test',
          text: 'Send',
          action: { kind: 'test', path: 'plugins/php-mailer/email/test', method: 'GET' },
        },
        {
          key: 'PHPMAILER-domain',
          kind: 'text',
          label: 'Domain Link Override',
          placeholder: 'https://domain.com/',
        },
        {
          key: 'PHPMAILER-template',
          kind: 'select',
          label: 'Theme',
          choices: [
            { label: 'dark', value: 'dark' },
            { label: 'default', value: 'default' },
            { label: 'gray', value: 'gray' },
            { label: 'light', value: 'light' },
            { label: 'plehex', value: 'plehex' },
          ],
        },
        { key: 'PHPMAILER-logo', kind: 'text', label: 'WAN Logo URL', placeholder: 'Full URL' },
        {
          key: 'PHPMAILER-emailTemplateRegisterUserEnabled',
          kind: 'switch',
          label: 'Send Welcome E-Mail',
        },
      ],
    },
    {
      id: 'templates',
      title: 'Templates',
      entries: [
        { kind: 'heading', text: 'Edit Template' },
        {
          key: 'PHPMAILER-emailTemplateRegisterUserSubject',
          kind: 'text',
          label: 'Subject',
          fold: 'New Registration',
        },
        {
          key: 'PHPMAILER-emailTemplateRegisterUser',
          kind: 'textbox',
          label: 'Body',
          wide: true,
          fold: 'New Registration',
        },
        {
          key: 'PHPMAILER-emailTemplateResetSubject',
          kind: 'text',
          label: 'Subject',
          fold: 'Reset Password',
          adminChanges: true,
        },
        {
          key: 'PHPMAILER-emailTemplateReset',
          kind: 'textbox',
          label: 'Body',
          wide: true,
          fold: 'Reset Password',
          adminChanges: true,
        },
        {
          key: 'PHPMAILER-emailTemplateInviteUserSubject',
          kind: 'text',
          label: 'Subject',
          fold: 'Invite User',
        },
        {
          key: 'PHPMAILER-emailTemplateInviteUser',
          kind: 'textbox',
          label: 'Body',
          wide: true,
          fold: 'Invite User',
        },
      ],
    },
  ],
};
