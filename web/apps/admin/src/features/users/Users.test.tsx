import { screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { renderApp, stubApi } from '../../test-utils';
import { UserLookup } from './UserLookup';

const sub = (over: object = {}) => ({ id: 7, plan_code: 'pro', source: 'admin_grant', status: 'active', auto_renew: false, starts_at: '2026-12-01T00:00:00Z', ends_at: '2027-01-01T00:00:00Z', ...over });
const view = (over: object = {}) => ({
  user_id: 1, telegram_id: 555, username: 'neko', created_at: '2026-01-02T00:00:00Z', language: 'ru', timezone: 'Europe/Moscow', status: 'active',
  plan: { code: 'pro', name: 'Pro' }, subscriptions: [sub()],
  payments: [{ id: 1, amount: 299, currency: 'XTR', status: 'paid', created_at: '2026-12-01T10:00:00Z', refunded_at: null, anomaly: 'amount_mismatch' }],
  ...over,
});

afterEach(() => vi.unstubAllGlobals());

async function find(id: string) {
  await userEvent.type(screen.getByRole('textbox', { name: 'Telegram ID пользователя' }), id);
  await userEvent.click(screen.getByRole('button', { name: 'Найти' }));
}

describe('пользователи', () => {
  it('кнопка поиска закрыта, пока в поле не число; до поиска видна заглушка списка', async () => {
    stubApi(() => undefined);
    await renderApp(<UserLookup />);
    await userEvent.type(screen.getByRole('textbox', { name: 'Telegram ID пользователя' }), 'neko');
    expect(screen.getByRole('button', { name: 'Найти' })).toBeDisabled();
    expect(screen.getByText('Список пользователей')).toBeInTheDocument();
  });

  it('находит по Telegram id: профиль, подписи, платёж с пометкой аномалии', async () => {
    stubApi((c) => (c.path === '/v1/admin/users/555' ? { body: view() } : undefined));
    await renderApp(<UserLookup />);
    await find('555');
    expect(await screen.findByText('@neko')).toBeInTheDocument();
    expect(screen.getByRole('table', { name: 'Подписки' })).toBeInTheDocument();
    const payments = screen.getByRole('table', { name: 'Платежи' });
    expect(within(payments).getByText('amount_mismatch')).toBeInTheDocument();
  });

  it('нет такого пользователя: сообщение, а не ошибка', async () => {
    stubApi(() => undefined);
    await renderApp(<UserLookup />);
    await find('1');
    expect(await screen.findByText('Пользователь не найден')).toBeInTheDocument();
  });

  it('выдача Pro требует причину и отправляет её в API', async () => {
    const calls = stubApi((c) => (c.path === '/v1/admin/users/555' ? { body: view() } : c.path === '/v1/admin/users/555/subscriptions' ? { body: sub({ id: 8 }) } : undefined));
    await renderApp(<UserLookup />);
    await find('555');
    const submit = await screen.findByRole('button', { name: 'Выдать' });
    expect(submit).toBeDisabled();
    await userEvent.type(screen.getByLabelText('Причина (попадёт в аудит)'), 'компенсация');
    await userEvent.click(submit);
    await vi.waitFor(() => expect(calls.some((c) => c.method === 'POST' && c.path === '/v1/admin/users/555/subscriptions')).toBe(true));
    expect(calls.find((c) => c.method === 'POST')?.body).toEqual({ plan_code: 'pro', days: 30, reason: 'компенсация' });
    expect(calls.find((c) => c.method === 'POST')?.headers.get('x-requested-with')).toBe('anime-hub');
  });

  it('отзыв подписки в два шага: первый клик только просит подтверждения', async () => {
    const calls = stubApi((c) => (c.path === '/v1/admin/users/555' ? { body: view() } : c.path === '/v1/admin/subscriptions/7' ? { body: { subscription: sub({ status: 'revoked' }), telegram_cancel_required: true } } : undefined));
    await renderApp(<UserLookup />);
    await find('555');
    await userEvent.click(await screen.findByRole('button', { name: 'Отозвать' }));
    expect(calls.some((c) => c.method === 'DELETE')).toBe(false);
    await userEvent.click(screen.getByRole('button', { name: 'Подтвердить отзыв' }));
    await vi.waitFor(() => expect(calls.some((c) => c.method === 'DELETE' && c.path === '/v1/admin/subscriptions/7')).toBe(true));
  });
});
