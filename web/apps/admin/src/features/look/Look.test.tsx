import { screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { renderApp, stubApi } from '../../test-utils';
import { AppearanceForm } from './AppearanceForm';

afterEach(() => vi.unstubAllGlobals());

const state = { holiday: 'auto', season: 'auto', fx: true, updated_at: '2026-12-01T00:00:00Z' };

describe('оформление сайта', () => {
  it('сохраняет все три значения целиком, кнопка закрыта до изменений', async () => {
    const calls = stubApi((c) => (c.path === '/v1/admin/site/appearance' ? { body: c.method === 'PUT' ? { ...(c.body as object), updated_at: '2026-12-05T00:00:00Z' } : state } : undefined));
    await renderApp(<AppearanceForm />);
    const save = await screen.findByRole('button', { name: 'Сохранить' });
    expect(save).toBeDisabled();
    await userEvent.click(screen.getByRole('combobox', { name: 'Праздник' }));
    await userEvent.click(await screen.findByRole('option', { name: 'Хэллоуин' }));
    await userEvent.click(screen.getByRole('combobox', { name: 'Сезон для всех' }));
    await userEvent.click(await screen.findByRole('option', { name: 'Осень' }));
    await userEvent.click(screen.getByRole('switch', { name: 'Сезонные эффекты' }));
    await userEvent.click(save);
    await vi.waitFor(() => expect(calls.some((c) => c.method === 'PUT')).toBe(true));
    expect(calls.find((c) => c.method === 'PUT')?.body).toEqual({ holiday: 'halloween', season: 'autumn', fx: false });
  });

  it('сбой загрузки показывает сообщение, а не пустую форму', async () => {
    stubApi(() => ({ status: 500, body: { title: 'boom', code: 'internal' } }));
    await renderApp(<AppearanceForm />);
    expect(await screen.findByRole('alert')).toHaveTextContent('Не удалось загрузить оформление.');
  });
});
