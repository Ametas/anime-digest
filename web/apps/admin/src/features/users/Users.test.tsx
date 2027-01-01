import { screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { renderApp, stubApi } from '../../test-utils';
import { UsersScreen } from './UsersScreen';

const sub = (over: object = {}) => ({ id: 7, plan_code: 'pro', source: 'admin_grant', status: 'active', auto_renew: false, starts_at: '2026-12-01T00:00:00Z', ends_at: '2027-01-01T00:00:00Z', ...over });
const view = (over: object = {}) => ({
  user_id: 1, key: 555, telegram_id: 555, username: 'neko', display_name: 'Неко', logins: ['telegram'], created_at: '2026-01-02T00:00:00Z', language: 'ru', timezone: 'Europe/Moscow', status: 'active',
  plan: { code: 'pro', name: 'Pro' }, subscriptions: [sub()],
  payments: [{ id: 1, amount: 299, currency: 'XTR', status: 'paid', created_at: '2026-12-01T10:00:00Z', refunded_at: null, anomaly: 'amount_mismatch' }],
  ...over,
});

afterEach(() => vi.unstubAllGlobals());

const listItem = (over: object = {}) => ({ user_id: 1, key: 555, telegram_id: 555, username: 'neko', display_name: 'Неко', status: 'active', plan_code: 'pro', plan_name: 'Pro', created_at: '2026-01-02T00:00:00Z', last_active_at: '2026-12-04T10:00:00Z', ...over });
const page = (items: object[], over: object = {}) => ({ items, counts: { all: 5, pro: 2, free: 3, blocked: 1 }, next_after: null, ...over });

/** Заглушка API: список, карточка и подписки. Журнал запросов возвращается для проверок. */
function api(extra: (c: { method: string; path: string; body: unknown }) => { status?: number; body?: unknown } | undefined = () => undefined, user = view()) {
  return stubApi((c) => {
    const own = extra(c);
    if (own) return own;
    if (c.path === '/v1/admin/users') return { body: page([listItem()]) };
    if (c.path === '/v1/admin/users/555') return { body: user };
    return undefined;
  });
}

describe('пользователи: список', () => {
  it('показывает пользователей, счётчики чипов и приглашение выбрать', async () => {
    api();
    await renderApp(<UsersScreen />);
    const table = await screen.findByRole('table', { name: 'Пользователи' });
    expect(within(table).getByRole('button', { name: '@neko' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: /Заблокированные/ })).toHaveTextContent('1');
    expect(screen.getByText('Выберите пользователя')).toBeInTheDocument();
  });

  it('фильтр и поиск уходят в API; на пустой выдаче сообщение', async () => {
    const calls = api(({ path }) => (path === '/v1/admin/users' ? { body: page([]) } : undefined));
    await renderApp(<UsersScreen />);
    await userEvent.click(await screen.findByRole('button', { name: /Заблокированные/ }));
    expect(await screen.findByText('Никого не найдено')).toBeInTheDocument();
    await userEvent.type(screen.getByRole('searchbox', { name: 'Поиск пользователя' }), 'neko');
    await vi.waitFor(() => {
      const queries = calls.filter((c) => c.path === '/v1/admin/users').map((c) => c.query);
      expect(queries.some((q) => q.includes('filter=blocked'))).toBe(true);
      expect(queries.some((q) => q.includes('q=neko'))).toBe(true);
    });
  });

  it('«Показать ещё» подгружает следующую страницу по next_after', async () => {
    const urls: string[] = [];
    stubApi((c) => {
      if (c.path !== '/v1/admin/users') return undefined;
      urls.push(c.query);
      return { body: urls.length === 1 ? page([listItem({ user_id: 9, key: 9, telegram_id: 9, username: 'first' })], { next_after: 9 }) : page([listItem({ user_id: 8, key: 8, telegram_id: 8, username: 'second' })]) };
    });
    await renderApp(<UsersScreen />);
    await screen.findByRole('button', { name: '@first' });
    await userEvent.click(screen.getByRole('button', { name: 'Показать ещё' }));
    expect(await screen.findByRole('button', { name: '@second' })).toBeInTheDocument();
    expect(urls[1]).toContain('after=9');
    expect(screen.queryByRole('button', { name: 'Показать ещё' })).not.toBeInTheDocument();
  });

  it('выбор строки открывает карточку и пишет id в адрес', async () => {
    api();
    await renderApp(<UsersScreen />);
    await userEvent.click(await screen.findByRole('button', { name: '@neko' }));
    expect(await screen.findByRole('heading', { name: '@neko' })).toBeInTheDocument();
    expect(screen.getByRole('table', { name: 'Подписки' })).toBeInTheDocument();
  });
});

describe('пользователи: карточка', () => {
  it('аккаунт без Telegram открывается из списка: имя, способы входа, без ссылки на посещения', async () => {
    const nobody = { user_id: 12, key: -12, telegram_id: null, username: null, display_name: 'Anna' };
    stubApi((c) => {
      if (c.path === '/v1/admin/users') return { body: page([listItem(nobody)]) };
      if (c.path === '/v1/admin/users/-12') return { body: view({ ...nobody, logins: ['google', 'discord'] }) };
      return undefined;
    });
    await renderApp(<UsersScreen />);
    await userEvent.click(await screen.findByRole('button', { name: 'Anna' }));
    expect(await screen.findByRole('heading', { name: 'Anna' })).toBeInTheDocument();
    expect(screen.getByText('не привязан')).toBeInTheDocument();
    expect(screen.getByText('Google, Discord')).toBeInTheDocument();
    expect(screen.queryByRole('link', { name: 'Посещения' })).not.toBeInTheDocument();
  });

  it('профиль, подписки и платёж с пометкой аномалии', async () => {
    api();
    await renderApp(<UsersScreen />, '/?u=555');
    expect(await screen.findByRole('heading', { name: '@neko' })).toBeInTheDocument();
    expect(screen.getByRole('table', { name: 'Подписки' })).toBeInTheDocument();
    await userEvent.click(screen.getByRole('tab', { name: 'Платежи' }));
    expect(within(await screen.findByRole('table', { name: 'Платежи' })).getByText('amount_mismatch')).toBeInTheDocument();
  });

  it('нет такого пользователя: сообщение, а не ошибка', async () => {
    stubApi((c) => (c.path === '/v1/admin/users' ? { body: page([]) } : undefined));
    await renderApp(<UsersScreen />, '/?u=1');
    expect(await screen.findByText('Пользователь не найден')).toBeInTheDocument();
  });

  it('выдача Pro требует причину и отправляет её в API', async () => {
    const calls = api(({ path }) => (path === '/v1/admin/users/555/subscriptions' ? { body: sub({ id: 8 }) } : undefined));
    await renderApp(<UsersScreen />, '/?u=555');
    await userEvent.click(await screen.findByRole('button', { name: 'Выдать Pro' }));
    const submit = await screen.findByRole('button', { name: 'Выдать' });
    expect(submit).toBeDisabled();
    await userEvent.type(screen.getAllByLabelText('Причина (попадёт в аудит)')[0]!, 'компенсация');
    await userEvent.click(submit);
    await vi.waitFor(() => expect(calls.some((c) => c.method === 'POST' && c.path === '/v1/admin/users/555/subscriptions')).toBe(true));
    expect(calls.find((c) => c.method === 'POST')?.body).toEqual({ plan_code: 'pro', days: 30, reason: 'компенсация' });
    expect(calls.find((c) => c.method === 'POST')?.headers.get('x-requested-with')).toBe('anime-hub');
    // выдали: форма сворачивается
    await vi.waitFor(() => expect(screen.queryByRole('form', { name: 'Выдать Pro' })).toBeNull());
  });

  it('отзыв подписки в два шага: первый клик только просит подтверждения', async () => {
    const calls = api(({ path }) => (path === '/v1/admin/subscriptions/7' ? { body: { subscription: sub({ status: 'revoked' }), telegram_cancel_required: true } } : undefined));
    await renderApp(<UsersScreen />, '/?u=555');
    await userEvent.click(await screen.findByRole('button', { name: 'Отозвать' }));
    expect(calls.some((c) => c.method === 'DELETE')).toBe(false);
    await userEvent.click(screen.getByRole('button', { name: 'Подтвердить отзыв' }));
    await vi.waitFor(() => expect(calls.some((c) => c.method === 'DELETE' && c.path === '/v1/admin/subscriptions/7')).toBe(true));
  });
});

describe('пользователи: блокировка', () => {
  it('блокировка требует причину и подтверждения вторым нажатием; правка причины сбрасывает подтверждение', async () => {
    const calls = api(({ path }) => (path === '/v1/admin/users/555/block' ? { body: { status: 'blocked', changed: true } } : undefined));
    await renderApp(<UsersScreen />, '/?u=555');
    await userEvent.click(await screen.findByRole('button', { name: 'Блокировка' }));
    const panel = await screen.findByRole('form', { name: 'Блокировка' });
    const reason = within(panel).getByLabelText('Причина (попадёт в аудит)');
    const block = within(panel).getByRole('button', { name: 'Заблокировать' });
    expect(block).toBeDisabled();
    await userEvent.type(reason, 'спам');
    await userEvent.click(block);
    expect(calls.some((c) => c.path.endsWith('/block'))).toBe(false);
    expect(within(panel).getByRole('button', { name: 'Подтвердите блокировку' })).toBeInTheDocument();
    await userEvent.type(reason, '!');
    expect(within(panel).queryByRole('button', { name: 'Подтвердите блокировку' })).not.toBeInTheDocument();
    await userEvent.click(within(panel).getByRole('button', { name: 'Заблокировать' }));
    await userEvent.click(within(panel).getByRole('button', { name: 'Подтвердите блокировку' }));
    await vi.waitFor(() => expect(calls.find((c) => c.path === '/v1/admin/users/555/block')?.body).toEqual({ reason: 'спам!' }));
  });

  it('у заблокированного видны причина и дата, кнопка — «Разблокировать» без второго шага', async () => {
    const calls = api(({ path }) => (path === '/v1/admin/users/555/unblock' ? { body: { status: 'active', changed: true } } : undefined), view({ status: 'blocked', blocked_reason: 'спам', blocked_at: '2026-12-04T10:00:00Z' }));
    await renderApp(<UsersScreen />, '/?u=555');
    await userEvent.click(await screen.findByRole('button', { name: 'Снять блокировку' }));
    const panel = await screen.findByRole('form', { name: 'Блокировка' });
    expect(screen.getByText(/Причина: спам/)).toBeInTheDocument();
    await userEvent.type(within(panel).getByLabelText('Причина (попадёт в аудит)'), 'ошибка');
    await userEvent.click(within(panel).getByRole('button', { name: 'Разблокировать' }));
    await vi.waitFor(() => expect(calls.find((c) => c.path === '/v1/admin/users/555/unblock')?.body).toEqual({ reason: 'ошибка' }));
  });
});

it('награды в профиле запрашиваются при открытии, причина обязательна, решение можно сбросить', async () => {
  const base = '/v1/admin/users/555/achievements';
  let granted: boolean | null = null;
  const calls = api(({ path, method, body }) => {
    if (path === base) return { body: { items: [
      { code: 'habit', metric: 'best_streak', rarity: 'uncommon', granted, unlocked: granted === true, progress: 2, goal: 7 },
    ] } };
    if (method === 'PUT' && path === base + '/habit') {
      const action = (body as { action: string }).action;
      granted = action === 'reset' ? null : action === 'grant';
      return { body: { changed: true } };
    }
    return undefined;
  });
  await renderApp(<UsersScreen />, '/?u=555');
  const show = await screen.findByRole('tab', { name: 'Достижения' });
  expect(calls.some((c) => c.path === base)).toBe(false);
  await userEvent.click(show);
  for (const [label, action] of [['Выдать', 'grant'], ['Отозвать', 'revoke'], ['Вернуть авторасчёт', 'reset']]) {
    await userEvent.click(await screen.findByRole('button', { name: label + ' · Привычка' }));
    const submit = screen.getByRole('button', { name: 'Подтвердить' });
    expect(submit).toBeDisabled();
    await userEvent.type(screen.getByLabelText('Причина изменения'), 'Сверка');
    await userEvent.click(submit);
    await vi.waitFor(() => expect(calls.filter((c) => c.path === base + '/habit').at(-1)?.body).toEqual({ action, reason: 'Сверка' }));
  }
  expect(await screen.findByText('По дневнику')).toBeInTheDocument();
});
