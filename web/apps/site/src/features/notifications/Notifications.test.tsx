import { commonResources, createI18n } from '@anime-hub/i18n';
import { UiProvider } from '@anime-hub/ui';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { fireEvent, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { I18nextProvider } from 'react-i18next';
import { MemoryRouter } from 'react-router';
import { afterEach, describe, expect, it, vi } from 'vitest';
import site from '../../../locales/ru/site.json';
import { LocalePanel } from './LocalePanel';
import { NotificationsPanel } from './NotificationsPanel';
import { NotifySummary } from './NotifySummary';
import { SubscriptionsList } from './SubscriptionsList';

interface Call { method: string; path: string; body: unknown }

function stub(routes: Record<string, unknown>) {
  const calls: Call[] = [];
  vi.stubGlobal('fetch', async (input: RequestInfo | URL) => {
    const req = input as Request;
    const path = new URL(req.url).pathname.replace('/api', '');
    const body = req.method === 'GET' || req.method === 'DELETE' ? null : await req.json().catch(() => null);
    calls.push({ method: req.method, path, body });
    const hit = routes[`${req.method} ${path}`];
    if (hit === undefined) return new Response('{}', { status: 404, headers: { 'content-type': 'application/problem+json' } });
    return new Response(JSON.stringify(hit), { status: 200, headers: { 'content-type': 'application/json' } });
  });
  return calls;
}

async function mount(ui: React.ReactElement) {
  const i18n = await createI18n({ ru: { ...commonResources.ru, site } });
  return render(
    <I18nextProvider i18n={i18n}>
      <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
        <UiProvider><MemoryRouter>{ui}</MemoryRouter></UiProvider>
      </QueryClientProvider>
    </I18nextProvider>,
  );
}

afterEach(() => vi.unstubAllGlobals());

const profile = { user_id: 1, language: 'ru', timezone: 'Europe/Moscow', status: 'active', referral_code: 'x', created_at: '2026-01-01T00:00:00Z', settings: { digest_time: '09:00', notifications_enabled: true, quiet_from: null, quiet_to: null } };
const notify = (over: object = {}) => ({ lead_minutes: 15, custom_lead_allowed: false, default_lead_minutes: 15, max_lead_minutes: 180, bot_reachable: 'ok', ...over });

describe('уведомления на сайте', () => {
  it.each([
    ['never_started', /и нажмите «Старт»/],
    ['blocked', /заблокировали бота/],
    ['left', /вышли из чата/],
  ])('если бот не может написать (%s), показывает плашку со ссылкой на бота', async (reach, text) => {
    stub({ 'GET /v1/me': profile, 'GET /v1/me/notify/settings': notify({ bot_reachable: reach }), 'GET /v1/bots': [{ code: 'diary', name: 'Дневник', url: 'https://t.me/diary_bot' }] });
    await mount(<NotificationsPanel onSubs={() => {}} onZone={() => {}} />);
    expect(await screen.findByText(text)).toBeInTheDocument();
    expect(await screen.findByRole('link', { name: 'Открыть бота' })).toHaveAttribute('href', 'https://t.me/diary_bot');
  });

  it('без Telegram предлагает привязать его, а не открыть бота: бот завёл бы второй дневник', async () => {
    stub({ 'GET /v1/me': profile, 'GET /v1/me/notify/settings': notify({ bot_reachable: 'not_linked' }), 'GET /v1/bots': [{ code: 'diary', name: 'Дневник', url: 'https://t.me/diary_bot' }] });
    await mount(<NotificationsPanel onSubs={() => {}} onZone={() => {}} />);
    expect(await screen.findByRole('button', { name: 'Привязать Telegram' })).toBeInTheDocument();
    expect(screen.queryByRole('link', { name: 'Открыть бота' })).toBeNull();
  });

  it('если бот доступен, плашки нет', async () => {
    stub({ 'GET /v1/me': profile, 'GET /v1/me/notify/settings': notify(), 'GET /v1/bots': [] });
    await mount(<NotificationsPanel onSubs={() => {}} onZone={() => {}} />);
    expect(await screen.findByRole('switch', { name: 'Уведомления' })).toBeChecked();
    expect(screen.queryByRole('status')).toBeNull();
  });

  it('выключатель сохраняет настройки целиком, а время уведомления на тарифе Free недоступно', async () => {
    const calls = stub({ 'GET /v1/me': profile, 'GET /v1/me/notify/settings': notify(), 'GET /v1/bots': [], 'PUT /v1/me/settings': profile.settings });
    await mount(<NotificationsPanel onSubs={() => {}} onZone={() => {}} />);
    const user = userEvent.setup();
    await user.click(await screen.findByRole('switch', { name: 'Уведомления' }));
    await vi.waitFor(() => expect(calls.find((c) => c.method === 'PUT')?.body).toEqual({ digest_time: '09:00', notifications_enabled: false, quiet_from: null, quiet_to: null }));
    expect(await screen.findByText('За 15 минут')).toBeInTheDocument();
    expect(screen.queryByRole('combobox')).toBeNull();
    expect(screen.getByText(/можно на Pro/)).toBeInTheDocument();
  });

  const open = (settings: object = {}) => {
    const saved = { ...profile.settings, ...settings };
    return stub({ 'GET /v1/me': { ...profile, settings: saved }, 'GET /v1/me/notify/settings': notify(), 'GET /v1/bots': [], 'PUT /v1/me/settings': saved });
  };
  const sent = (calls: Call[]) => calls.filter((c) => c.method === 'PUT').map((c) => c.body);

  it('тихие часы включаются сразу парой и так же выключаются', async () => {
    const calls = open();
    await mount(<NotificationsPanel onZone={() => {}} />);
    await userEvent.click(await screen.findByRole('switch', { name: 'Тихие часы' }));
    await vi.waitFor(() => expect(sent(calls)).toEqual([{ digest_time: '09:00', notifications_enabled: true, quiet_from: '23:00', quiet_to: '08:00' }]));
  });

  it('выключенные тихие часы сбрасывают обе границы', async () => {
    const calls = open({ quiet_from: '22:00', quiet_to: '07:00' });
    await mount(<NotificationsPanel onZone={() => {}} />);
    expect(await screen.findByLabelText('Тихие часы с')).toHaveValue('22:00');
    await userEvent.click(screen.getByRole('switch', { name: 'Тихие часы' }));
    await vi.waitFor(() => expect(sent(calls)).toEqual([{ digest_time: '09:00', notifications_enabled: true, quiet_from: null, quiet_to: null }]));
  });

  it('время сохраняется само, когда из поля ушли; стёртое возвращается к прежнему', async () => {
    const calls = open();
    await mount(<NotificationsPanel onZone={() => {}} />);
    const field = await screen.findByLabelText('Утренний дайджест');
    fireEvent.change(field, { target: { value: '' } });
    fireEvent.blur(field);
    expect(field).toHaveValue('09:00');
    expect(sent(calls)).toEqual([]);
    fireEvent.change(field, { target: { value: '10:30' } });
    fireEvent.blur(field);
    await vi.waitFor(() => expect(sent(calls)).toEqual([{ digest_time: '10:30', notifications_enabled: true, quiet_from: null, quiet_to: null }]));
  });

  it('настройки закрыли сразу после правки — время всё равно сохраняется', async () => {
    const calls = open();
    const view = await mount(<NotificationsPanel onZone={() => {}} />);
    fireEvent.change(await screen.findByLabelText('Утренний дайджест'), { target: { value: '10:30' } });
    view.unmount();
    await vi.waitFor(() => expect(sent(calls)).toMatchObject([{ digest_time: '10:30' }]));
  });

  it('две правки подряд не затирают друг друга, даже если первая ещё в пути', async () => {
    const calls = open({ quiet_from: '22:00', quiet_to: '07:00' });
    await mount(<NotificationsPanel onZone={() => {}} />);
    const from = await screen.findByLabelText('Тихие часы с');
    const to = screen.getByLabelText('Тихие часы до');
    fireEvent.change(from, { target: { value: '23:30' } });
    fireEvent.blur(from);
    fireEvent.change(to, { target: { value: '06:00' } });
    fireEvent.blur(to);
    await vi.waitFor(() => expect(sent(calls)).toHaveLength(2));
    expect(sent(calls)[1]).toMatchObject({ quiet_from: '23:30', quiet_to: '06:00' });
  });

  it('уведомления выключены — остальное недоступно', async () => {
    open({ notifications_enabled: false });
    await mount(<NotificationsPanel onZone={() => {}} />);
    expect((await screen.findByLabelText('Утренний дайджест')).closest('[inert]')).not.toBeNull();
    expect(screen.getByRole('switch', { name: 'Уведомления' }).closest('[inert]')).toBeNull();
  });

  it('в списке разделов видно, что уведомления не дойдут', async () => {
    stub({ 'GET /v1/me': profile, 'GET /v1/me/notify/settings': notify({ bot_reachable: 'blocked' }) });
    await mount(<NotifySummary />);
    expect(await screen.findByText('Не придут: бот заблокирован')).toBeInTheDocument();
  });
});

describe('подписки на серии', () => {
  it('показывает подписки и снимает выбранную', async () => {
    const calls = stub({
      'GET /v1/me/notify/subscriptions': { items: [{ title: { id: 7, name: 'Фрирен' }, state: 'active', with_dub: false, subscribed_at: '2026-01-01T00:00:00Z' }], used: 1, limit: 3 },
      'DELETE /v1/me/notify/titles/7': {},
    });
    await mount(<SubscriptionsList />);
    expect(await screen.findByRole('button', { name: 'Фрирен' })).toBeInTheDocument();
    expect(screen.getByText('1 из 3')).toBeInTheDocument();
    await userEvent.setup().click(screen.getByRole('button', { name: 'Отписаться: Фрирен' }));
    await vi.waitFor(() => expect(calls.some((c) => c.method === 'DELETE' && c.path === '/v1/me/notify/titles/7')).toBe(true));
  });
});

describe('настройки профиля', () => {
  it('язык сайта выбирается по его собственному названию и сохраняется в профиле', async () => {
    const calls = stub({ 'GET /v1/me': profile, 'PATCH /v1/me': { ...profile, language: 'en' } });
    await mount(<LocalePanel />);
    expect(await screen.findByRole('radio', { name: 'Русский' })).toBeChecked();
    await userEvent.click(screen.getByRole('radio', { name: 'English' }));
    await vi.waitFor(() => expect(calls.find((c) => c.method === 'PATCH')?.body).toEqual({ language: 'en' }));
  });

  it('русская озвучка: выбор отдельно от языка сохраняется в профиле', async () => {
    const calls = stub({ 'GET /v1/me': { ...profile, dubs: 'auto', ru_dubs: true }, 'PATCH /v1/me': { ...profile, dubs: 'none', ru_dubs: false } });
    await mount(<LocalePanel />);
    const field = await screen.findByRole('combobox', { name: 'Русская озвучка' });
    expect(field).toHaveTextContent('Как язык сайта');
    const user = userEvent.setup();
    await user.click(field);
    await user.keyboard('{End}{Enter}');
    await vi.waitFor(() => expect(calls.find((c) => c.method === 'PATCH')?.body).toEqual({ dubs: 'none' }));
  });
});
