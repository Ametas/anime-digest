import { commonResources, createI18n } from '@anime-hub/i18n';
import { UiProvider } from '@anime-hub/ui';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render, screen, within } from '@testing-library/react';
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
  it('мой тариф: лимиты с остатком, выключенные фичи и фича без перевода по описанию из API', async () => {
    stub();
    await renderScreen();
    const mine = (await screen.findByRole('heading', { name: 'Мой тариф' })).closest('section')!;
    expect(within(mine).getByText('Записей в дневнике').nextElementSibling).toHaveTextContent('9 из 50');
    expect(within(mine).getByText('Импорт списков').nextElementSibling).toHaveTextContent('Нет');
    expect(within(mine).getByText('Новая штука').nextElementSibling).toHaveTextContent('Включено');
    expect(within(mine).getByText('Отправок тайтла другу').nextElementSibling).toHaveTextContent('Без лимита');
  });

  it('сравнение: цена и срок из API, свой тариф отмечен, платёжных кнопок нет', async () => {
    stub();
    await renderScreen();
    expect(await screen.findByText('150 звёзд', { exact: false })).toBeInTheDocument();
    expect(screen.getByText('30 дней', { exact: false })).toBeInTheDocument();
    expect(screen.getByText('Ваш тариф')).toBeInTheDocument();
    expect(screen.queryByRole('button')).toBeNull();
    expect(screen.getByText('Оплата и продление — в боте Telegram.')).toBeInTheDocument();
  });

  it('ошибка API — сообщение, а не пустая страница', async () => {
    stub(500);
    await renderScreen();
    expect((await screen.findAllByRole('alert')).length).toBeGreaterThan(0);
  });
});
