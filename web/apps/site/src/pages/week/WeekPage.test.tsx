import { commonResources, createI18n } from '@anime-hub/i18n';
import { UiProvider } from '@anime-hub/ui';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render, screen, within } from '@testing-library/react';
import { I18nextProvider } from 'react-i18next';
import { MemoryRouter } from 'react-router';
import { afterEach, expect, it, vi } from 'vitest';
import site from '../../../locales/ru/site.json';
import { WeekPage } from '.';

afterEach(() => vi.unstubAllGlobals());

it('гость видит все дни недели: время по Москве, озвучка, ссылка на тайтл и вход вместо дневника', async () => {
  const title = { id: 5, name: 'Фрирен', name_orig: 'Frieren', slug: 'frieren', kind: 'tv', year: 2026, release_status: 'ongoing', episodes_aired: 3, sources: [] };
  const week = {
    title: 'Расписание аниме на неделю', intro: 'Вступление.',
    schedule: {
      from: '2026-12-27', to: '2027-01-02', timezone: 'Europe/Moscow', approximate: false,
      days: [
        { date: '2026-12-27', items: [{ title, kind: 'dub_ru', episode: 3, at: '2026-12-27T15:30:00Z', precision: 'exact' }] },
        { date: '2026-12-28', items: [] },
      ],
    },
  };
  vi.stubGlobal('fetch', async (input: RequestInfo | URL) => {
    const ok = new URL((input as Request).url).pathname === '/api/v1/public/schedule';
    return new Response(JSON.stringify(ok ? week : { status: 401, title: 'x', type: 'x', code: 'unauthorized' }), { status: ok ? 200 : 401, headers: { 'content-type': ok ? 'application/json' : 'application/problem+json' } });
  });
  const i18n = await createI18n({ ru: { ...commonResources.ru, site } });
  render(
    <I18nextProvider i18n={i18n}>
      <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
        <UiProvider><MemoryRouter><WeekPage /></MemoryRouter></UiProvider>
      </QueryClientProvider>
    </I18nextProvider>,
  );
  expect(await screen.findByRole('heading', { level: 1, name: /Расписание аниме/ })).toBeInTheDocument();
  expect(screen.getByRole('heading', { name: 'воскресенье, 27 декабря' })).toBeInTheDocument();
  const slot = within(screen.getByRole('listitem'));
  expect(slot.getByText('18:30')).toBeInTheDocument();
  expect(slot.getByText('озвучка')).toBeInTheDocument();
  expect(slot.getByRole('link', { name: 'Фрирен' })).toHaveAttribute('href', '/anime/5-frieren');
  expect(slot.queryByRole('button')).toBeNull();
  expect(screen.getByText('В этот день серий нет')).toBeInTheDocument();
  expect(screen.getByRole('button', { name: 'Собрать своё расписание' })).toBeInTheDocument();
});
