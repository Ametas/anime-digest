import { commonResources, createI18n } from '@anime-hub/i18n';
import { UiProvider } from '@anime-hub/ui';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { I18nextProvider } from 'react-i18next';
import { afterEach, describe, expect, it, vi } from 'vitest';
import site from '../../../locales/ru/site.json';
import { TariffScreen } from './TariffScreen';

const entitlements = {
  plan: { code: 'free', name: 'Free', ends_at: null },
  features: [
    { key: 'diary.max_entries', kind: 'limit', enabled: true, limit: 50, used: 9, remaining: 41, period: 'none' },
    { key: 'diary.import', kind: 'flag', enabled: false, period: 'none' },
    { key: 'diary.new_thing', kind: 'flag', enabled: true, period: 'none', description: 'Новая штука' },
    { key: 'friends.shares_day', kind: 'limit', enabled: true, limit: null, period: 'day' },
  ],
};
const plans = [
  { code: 'pro', name: 'Pro', rank: 2, price_stars: 150, period_days: 30, features: [{ key: 'diary.max_entries', kind: 'limit', enabled: true, limit: null, period: 'none' }] },
  { code: 'free', name: 'Free', rank: 1, price_stars: 0, period_days: null, features: [{ key: 'diary.max_entries', kind: 'limit', enabled: true, limit: 50, period: 'none' }] },
];

function stub(status = 200) {
  vi.stubGlobal('fetch', async (input: RequestInfo | URL) => {
    const path = new URL((input as Request).url).pathname.replace('/api', '');
    const body = path === '/v1/me/entitlements' ? entitlements : plans;
    return new Response(JSON.stringify(status === 200 ? body : { type: 'x', title: 'x', status, code: 'internal', detail: 'x' }), { status, headers: { 'content-type': status === 200 ? 'application/json' : 'application/problem+json' } });
  });
}

async function renderScreen() {
  const i18n = await createI18n({ ru: { ...commonResources.ru, site } });
  return render(
    <I18nextProvider i18n={i18n}>
      <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
        <UiProvider><TariffScreen /></UiProvider>
      </QueryClientProvider>
    </I18nextProvider>,
  );
}

afterEach(() => vi.unstubAllGlobals());

describe('страница тарифа', () => {
  it('шапка: название тарифа огромным, срок из API; оплата — в боте', async () => {
    stub();
    await renderScreen();
    const hero = (await screen.findByText('ВАШ ТАРИФ')).closest('section')!;
    expect(within(hero).getByText('Free')).toBeInTheDocument();
    expect(within(hero).getByText('Бессрочный тариф: срока окончания нет.')).toBeInTheDocument();
    expect(within(hero).getByText('Оплата и продление — в боте Telegram.')).toBeInTheDocument();
  });

  it('мои лимиты: счётчики с остатком, выключенные фичи — «только в Pro», фича без перевода по описанию из API', async () => {
    stub();
    await renderScreen();
    const mine = (await screen.findByRole('heading', { name: 'Мои лимиты' })).closest('section')!;
    expect(within(mine).getByText('Записей в дневнике').parentElement).toHaveTextContent('9 из 50');
    expect(within(mine).getByText('Отправок тайтла другу').parentElement).toHaveTextContent('Без лимита');
    expect(within(mine).getByText('Импорт списков').parentElement).toHaveTextContent('только в Pro');
    expect(within(mine).getByText('Новая штука').parentElement).toHaveTextContent('Включено');
  });

  it('сравнение таблицей: цена и срок из API, свой тариф выделен, платёжных кнопок нет', async () => {
    stub();
    await renderScreen();
    const table = await screen.findByRole('table', { name: 'Сравнение тарифов' });
    expect(within(table).getByRole('columnheader', { name: 'Free' })).toBeInTheDocument();
    expect(within(table).getByText('150 звёзд · 30 дней')).toBeInTheDocument();
    expect(within(table).getAllByText('Без лимита').length).toBeGreaterThan(0);
    expect(screen.queryByRole('button', { name: /^Оплатить/ })).toBeNull();
  });

  it('вопросы раскрываются', async () => {
    stub();
    await renderScreen();
    await userEvent.click(await screen.findByRole('button', { name: 'Как оплатить?' }));
    expect(await screen.findByText(/Telegram Stars прямо в боте/)).toBeInTheDocument();
  });

  it('ошибка API — сообщение, а не пустая страница', async () => {
    stub(500);
    await renderScreen();
    expect((await screen.findAllByRole('alert')).length).toBeGreaterThan(0);
  });
});
