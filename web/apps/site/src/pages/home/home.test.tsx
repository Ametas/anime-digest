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
  it('«Продолжить» и «Сегодня выходит» из API, дайджесты и лента закрыты заглушками', async () => {
    const json = (body: unknown) => new Response(JSON.stringify(body), { status: 200, headers: { 'content-type': 'application/json' } });
    vi.stubGlobal('fetch', async (input: RequestInfo | URL) => {
      const path = new URL((input as Request).url).pathname.replace('/api', '');
      if (path === '/v1/me') return json({ id: 1, timezone: 'UTC' });
      if (path === '/v1/me/schedule') return json({ approximate: false, days: [], from: '2026-12-04', to: '2026-12-04', timezone: 'UTC' });
      if (path === '/v1/me/diary/entries') return json({ items: [], next_cursor: null });
      return new Response('{}', { status: 404, headers: { 'content-type': 'application/problem+json' } });
    });
    const i18n = await createI18n({ ru: { ...commonResources.ru, site } });
    render(
      <I18nextProvider i18n={i18n}>
        <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
          <UiProvider><MemoryRouter><HomePage /></MemoryRouter></UiProvider>
        </QueryClientProvider>
      </I18nextProvider>,
    );
    expect(await screen.findByRole('region', { name: 'Продолжить' })).toBeInTheDocument();
    expect(await screen.findByRole('region', { name: 'Сегодня выходит' })).toBeInTheDocument();
    expect(screen.getByRole('heading', { name: 'Дайджесты' })).toBeInTheDocument();
    expect(screen.getByRole('heading', { name: 'Лента паблика' })).toBeInTheDocument();
    expect(screen.getAllByText('Скоро')).toHaveLength(2);
  });
});
