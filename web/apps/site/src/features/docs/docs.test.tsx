import { commonResources, createI18n } from '@anime-hub/i18n';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render, screen, within } from '@testing-library/react';
import type { ReactNode } from 'react';
import { I18nextProvider } from 'react-i18next';
import { MemoryRouter } from 'react-router';
import { afterEach, expect, it, vi } from 'vitest';
import site from '../../../locales/ru/site.json';
import { SiteFooter } from './SiteFooter';
import { SourcesScreen } from './SourcesScreen';

async function show(ui: ReactNode, routes: Record<string, unknown> = {}) {
  vi.stubGlobal('fetch', async (input: RequestInfo | URL) => {
    const hit = routes[new URL((input as Request).url).pathname.replace('/api', '')];
    return new Response(JSON.stringify(hit ?? {}), { status: hit ? 200 : 500, headers: { 'content-type': hit ? 'application/json' : 'application/problem+json' } });
  });
  const i18n = await createI18n({ ru: { ...commonResources.ru, site } });
  render(
    <I18nextProvider i18n={i18n}>
      <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}><MemoryRouter>{ui}</MemoryRouter></QueryClientProvider>
    </I18nextProvider>,
  );
}

afterEach(() => vi.unstubAllGlobals());

it('подвал ведёт к документам сайта и не повторяет меню гостя', async () => {
  await show(<SiteFooter />);
  const nav = within(screen.getByRole('contentinfo')).getByRole('navigation', { name: 'Документы сайта' });
  expect(within(nav).getByRole('link', { name: 'Источники данных' })).toHaveAttribute('href', '/sources');
  expect(within(nav).getByRole('link', { name: 'Приватность' })).toHaveAttribute('href', '/privacy');
  expect(within(nav).getAllByRole('link')).toHaveLength(2);
});

it('у вошедшего каталога в меню нет, поэтому ссылка на него — в подвале', async () => {
  await show(<SiteFooter catalog />);
  expect(screen.getByRole('link', { name: 'Каталог' })).toHaveAttribute('href', '/anime');
});

it('источники: ссылка и что берём; новый источник без описания остаётся названием', async () => {
  await show(<SourcesScreen />, {
    '/v1/public/sources': [
      { code: 'mangaupdates', name: 'MangaUpdates', url: 'https://www.mangaupdates.com' },
      { code: 'newone', name: 'Новый источник', url: null },
    ],
    '/v1/public/visit': { counted: true, keep_days: 90, support_url: 'https://t.me/hub?start=support' },
  });
  expect(await screen.findByRole('link', { name: 'MangaUpdates' })).toHaveAttribute('href', 'https://www.mangaupdates.com');
  expect(screen.getByText(/официально вышли на английском/)).toBeInTheDocument();
  expect(screen.getByText('Новый источник')).toBeInTheDocument();
  expect(screen.queryByText(/docs\.sources/)).toBeNull();
  expect(await screen.findByRole('link', { name: 'Написать' })).toHaveAttribute('href', 'https://t.me/hub?start=support');
});

it('список не загрузился — страница говорит об этом', async () => {
  await show(<SourcesScreen />);
  expect(await screen.findByRole('alert')).toHaveTextContent('Не удалось загрузить список источников.');
});
