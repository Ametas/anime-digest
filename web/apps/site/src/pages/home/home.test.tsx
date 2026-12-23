import { commonResources, createI18n } from '@anime-hub/i18n';
import { UiProvider } from '@anime-hub/ui';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render, screen } from '@testing-library/react';
import { I18nextProvider } from 'react-i18next';
import { MemoryRouter } from 'react-router';
import { afterEach, describe, expect, it, vi } from 'vitest';
import site from '../../../locales/ru/site.json';
import { HomePage } from './index';

afterEach(() => vi.unstubAllGlobals());

describe('главная', () => {
  it('раскладка демо: слева дайджест, вечер и лента, справа популярное, советы и случайное', async () => {
    const day = new Intl.DateTimeFormat('en-CA', { timeZone: 'Europe/Moscow' }).format(new Date());
    const answers: Record<string, object> = {
      '/v1/me': { timezone: 'Europe/Moscow' },
      '/v1/site/channel': { digest: null, posts: [], next: null },
      '/v1/me/schedule': { approximate: false, days: [{ date: day, items: [] }] },
    };
    vi.stubGlobal('fetch', async (input: RequestInfo | URL) => {
      const path = new URL((input as Request).url).pathname.replace(/^\/api/, '');
      return new Response(JSON.stringify(answers[path] ?? { items: [] }), { status: 200, headers: { 'content-type': 'application/json' } });
    });
    const i18n = await createI18n({ ru: { ...commonResources.ru, site } });
    render(
      <I18nextProvider i18n={i18n}>
        <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
          <UiProvider><MemoryRouter><HomePage /></MemoryRouter></UiProvider>
        </QueryClientProvider>
      </I18nextProvider>,
    );
    expect(screen.getByRole('heading', { level: 1, name: 'Главная' })).toBeInTheDocument();
    expect(await screen.findByText('В паблике пока нет постов')).toBeInTheDocument();
    for (const name of ['Утренний дайджест', 'Ваш вечер', 'Лента паблика', 'Популярное сегодня', 'Для вас', 'Случайное']) {
      expect(screen.getByRole('heading', { name })).toBeInTheDocument();
    }
    // пусто — это не «скоро»: каждый блок говорит, чего не хватает
    expect(await screen.findByText('Каталог ещё собирается, загляните позже.')).toBeInTheDocument();
    expect(await screen.findByText('Оцените несколько тайтлов в дневнике, и советы появятся здесь.')).toBeInTheDocument();
    expect(screen.queryByText('Скоро')).toBeNull();
  });
});
