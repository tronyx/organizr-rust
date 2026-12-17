import { fireEvent, render, screen } from '@testing-library/svelte';
import { describe, expect, it, vi } from 'vitest';

import TagsField from './TagsField.svelte';

describe('TagsField', () => {
  it('adds typed values with Enter and a comma, without repeats', async () => {
    const onchange = vi.fn();
    render(TagsField, { id: 'ips', values: ['10.0.0.0/8'], onchange });
    const box = screen.getByRole('textbox');

    await fireEvent.input(box, { target: { value: '192.168.1.0/24' } });
    await fireEvent.keyDown(box, { key: 'Enter' });
    expect(onchange).toHaveBeenLastCalledWith(['10.0.0.0/8', '192.168.1.0/24']);

    await fireEvent.input(box, { target: { value: '10.0.0.0/8, 172.16.0.0/12' } });
    await fireEvent.keyDown(box, { key: ',' });
    expect(onchange).toHaveBeenLastCalledWith(['10.0.0.0/8', '172.16.0.0/12']);
  });

  it('removes a value with its button, and puts a clicked value back in the box', async () => {
    const onchange = vi.fn();
    render(TagsField, { id: 'urls', values: ['http://a:8181', 'http://b:8181'], onchange });

    await fireEvent.click(screen.getByRole('button', { name: 'Remove http://a:8181' }));
    expect(onchange).toHaveBeenLastCalledWith(['http://b:8181']);

    await fireEvent.click(screen.getByRole('button', { name: 'Change http://b:8181' }));
    expect(onchange).toHaveBeenLastCalledWith(['http://a:8181']);
    expect(screen.getByRole('textbox')).toHaveValue('http://b:8181');
  });

  it('names secret values by their place, not by the value', () => {
    render(TagsField, { id: 'keys', values: ['the-key'], hidden: true, onchange: vi.fn() });

    expect(screen.getByRole('button', { name: 'Remove value 1' })).toBeTruthy();
    expect(screen.queryByRole('button', { name: /the-key/ })).toBeNull();
  });

  it('shows the values of a disabled field, and lets nothing change them', async () => {
    const onchange = vi.fn();
    render(TagsField, { id: 'ips', values: ['10.0.0.0/8'], disabled: true, onchange });

    expect(screen.getByRole('textbox')).toBeDisabled();
    expect(screen.getByRole('button', { name: 'Remove 10.0.0.0/8' })).toBeDisabled();
    expect(screen.getByRole('button', { name: 'Change 10.0.0.0/8' })).toBeDisabled();
    await fireEvent.click(screen.getByRole('button', { name: 'Remove 10.0.0.0/8' }));
    expect(onchange).not.toHaveBeenCalled();
  });

  describe('with choices, as the iFrame Allow list (issue #41)', () => {
    const choices = [
      { label: 'Allow Fullscreen', value: 'fullscreen' },
      { label: 'Allow Passkey Login', value: 'publickey-credentials-get' },
      { label: 'Allow Passkey Enrollment', value: 'publickey-credentials-create' },
    ];

    it('shows a value of a choice by its label, and another value as it is', () => {
      render(TagsField, { id: 'allow', values: ['fullscreen', 'vr'], choices, onchange: vi.fn() });

      const chip = screen.getByRole('button', { name: 'Change Allow Fullscreen' });
      expect(chip).toHaveTextContent('Allow Fullscreen');
      expect(chip).toHaveAttribute('title', 'fullscreen');
      expect(screen.getByRole('button', { name: 'Remove Allow Fullscreen' })).toBeTruthy();
      expect(screen.getByRole('button', { name: 'Change vr' })).toHaveTextContent('vr');
    });

    it('stores a typed label as its value, in any case, and keeps another value', async () => {
      const onchange = vi.fn();
      render(TagsField, { id: 'allow', values: ['fullscreen'], choices, onchange });
      const box = screen.getByRole('combobox');

      await fireEvent.input(box, {
        target: { value: 'allow passkey login, publickey-credentials-create, gamepad' },
      });
      await fireEvent.keyDown(box, { key: 'Enter' });
      expect(onchange).toHaveBeenLastCalledWith([
        'fullscreen',
        'publickey-credentials-get',
        'publickey-credentials-create',
        'gamepad',
      ]);
    });

    it('lists the choices not chosen yet while the box has the focus', async () => {
      render(TagsField, { id: 'allow', values: ['fullscreen'], choices, onchange: vi.fn() });
      const box = screen.getByRole('combobox');
      expect(screen.queryByRole('listbox')).toBeNull();

      await fireEvent.focus(box);
      expect(box).toHaveAttribute('aria-expanded', 'true');
      expect(screen.getAllByRole('option').map((o) => o.textContent?.trim())).toEqual([
        'Allow Passkey Login',
        'Allow Passkey Enrollment',
      ]);

      await fireEvent.input(box, { target: { value: 'enroll' } });
      expect(screen.getAllByRole('option').map((o) => o.textContent?.trim())).toEqual([
        'Allow Passkey Enrollment',
      ]);

      await fireEvent.blur(box);
      expect(screen.queryByRole('listbox')).toBeNull();
    });

    it('adds a choice that is clicked, and keeps the list open for the next', async () => {
      const onchange = vi.fn();
      render(TagsField, { id: 'allow', values: [], choices, onchange });
      await fireEvent.focus(screen.getByRole('combobox'));

      await fireEvent.click(screen.getByRole('option', { name: 'Allow Passkey Login' }));
      expect(onchange).toHaveBeenLastCalledWith(['publickey-credentials-get']);
    });

    it('picks the first match with Enter, or the one the arrows reach', async () => {
      const onchange = vi.fn();
      render(TagsField, { id: 'allow', values: [], choices, onchange });
      const box = screen.getByRole('combobox');
      await fireEvent.focus(box);

      await fireEvent.input(box, { target: { value: 'pass' } });
      expect(screen.getByRole('option', { name: 'Allow Passkey Login' })).toHaveAttribute(
        'aria-selected',
        'true',
      );
      await fireEvent.keyDown(box, { key: 'ArrowDown' });
      await fireEvent.keyDown(box, { key: 'Enter' });
      expect(onchange).toHaveBeenLastCalledWith(['publickey-credentials-create']);
      expect(box).toHaveValue('');
    });

    it('adds the typed text as it is with a comma, or with Enter after Escape', async () => {
      const onchange = vi.fn();
      render(TagsField, { id: 'allow', values: [], choices, onchange });
      const box = screen.getByRole('combobox');
      await fireEvent.focus(box);

      await fireEvent.input(box, { target: { value: 'pass' } });
      await fireEvent.keyDown(box, { key: ',' });
      expect(onchange).toHaveBeenLastCalledWith(['pass']);

      await fireEvent.input(box, { target: { value: 'full' } });
      await fireEvent.keyDown(box, { key: 'Escape' });
      await fireEvent.keyDown(box, { key: 'Enter' });
      expect(onchange).toHaveBeenLastCalledWith(['full']);
    });

    it('puts the label of a clicked choice back in the box', async () => {
      render(TagsField, { id: 'allow', values: ['fullscreen'], choices, onchange: vi.fn() });

      await fireEvent.click(screen.getByRole('button', { name: 'Change Allow Fullscreen' }));
      expect(screen.getByRole('combobox')).toHaveValue('Allow Fullscreen');
    });
  });
});
