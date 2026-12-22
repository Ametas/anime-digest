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
  it('раскладка демо: дайджест и лента из паблика, остальные блоки закрыты заглушками «Скоро»', async () => {
    vi.stubGlobal('fetch', async () => new Response(JSON.stringify({ digest: null, posts: [], next: null }), { status: 200, headers: { 'content-type': 'application/json' } }));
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
    for (const name of ['Утренний дайджест', 'Вечерний дайджест', 'Популярное сегодня', 'Рекомендации', 'Случайное']) {
      expect(screen.getAllByRole('heading', { name }).length).toBeGreaterThan(0);
    }
    expect(screen.getAllByRole('heading', { name: 'Лента паблика' }).length).toBeGreaterThan(0);
    expect(screen.getAllByText('Скоро')).toHaveLength(4);
  });
});
