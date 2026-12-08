import { fireEvent, render, screen } from '@testing-library/svelte';
import { afterEach, describe, expect, it } from 'vitest';

import { PAGES } from '../lib/route.svelte';
import { session } from '../lib/session.svelte';
import { stubApi } from '../test-helpers';
import Recover from './Recover.svelte';

async function ask(email: string) {
  await fireEvent.input(screen.getByLabelText('E-mail address'), { target: { value: email } });
  await fireEvent.click(screen.getByRole('button', { name: 'Send the e-mail' }));
}

/** Gives the page the text that an Admin wrote for it (D-237). */
function withCustomText(customForgotPassText: string) {
  session.launch = {
    appearance: {},
    settings: { login: { customForgotPassText }, misc: {} },
  } as unknown as typeof session.launch;
}

describe('Recover', () => {
  afterEach(() => {
    session.launch = null;
  });

  it('sends the address, and then says what happens next', async () => {
    const sent = stubApi({
      'POST users/recover': {
        message: 'If the email exists in our system, a password reset has been sent to the user',
      },
    });
    render(Recover);

    await ask('zoe@example.com');

    const status = await screen.findByRole('status');
    expect(status).toHaveTextContent('If an account has this address');
    // The person must know that the old password still works.
    expect(status).toHaveTextContent('Your old password works until you log in with the new one');
    expect(sent).toEqual([
      { method: 'POST', path: 'users/recover', body: { email: 'zoe@example.com' } },
    ]);
    // The form is done, and the way back stays.
    expect(screen.queryByRole('button', { name: 'Send the e-mail' })).not.toBeInTheDocument();
    expect(screen.getByRole('link', { name: 'Back to the login' })).toHaveAttribute(
      'href',
      PAGES.login,
    );
  });

  it('shows why the server refused, and keeps the form', async () => {
    stubApi({
      'POST users/recover': { status: 422, message: 'Email functionality is not enabled' },
    });
    render(Recover);

    await ask('zoe@example.com');

    expect(await screen.findByRole('alert')).toHaveTextContent(
      'Email functionality is not enabled',
    );
    expect(screen.getByLabelText('E-mail address')).toHaveValue('zoe@example.com');
    expect(screen.getByRole('button', { name: 'Send the e-mail' })).toBeEnabled();
  });

  it('shows its own sentence when the Admin wrote no text', () => {
    withCustomText('');
    render(Recover);

    expect(screen.getByText(/Enter the e-mail address of your account/)).toBeInTheDocument();
  });

  it('shows the text of the Admin in place of its own sentence, with a working link', () => {
    withCustomText('Ask <a href="mailto:admin@example.com">the Admin</a> <b>first</b>.');
    render(Recover);

    expect(screen.queryByText(/Enter the e-mail address of your account/)).toBeNull();
    const link = screen.getByRole('link', { name: 'the Admin' });
    expect(link).toHaveAttribute('href', 'mailto:admin@example.com');
    expect(link).toHaveAttribute('rel', 'noopener noreferrer');
    expect(screen.getByText('first').tagName).toBe('B');
  });

  it('runs nothing of the text of the Admin', () => {
    withCustomText(
      '<img src="x" onerror="window.ran = true"><script>window.ran = true</script>Ask us.',
    );
    render(Recover);

    expect(screen.getByText('Ask us.')).toBeInTheDocument();
    expect(document.body.querySelector('img, script')).toBeNull();
    expect((window as unknown as { ran?: boolean }).ran).toBeUndefined();
  });
});
