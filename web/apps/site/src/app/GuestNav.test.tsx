import { commonResources, createI18n } from '@anime-hub/i18n';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { I18nextProvider } from 'react-i18next';
import { MemoryRouter } from 'react-router';
import { afterEach, expect, it, vi } from 'vitest';
import site from '../../locales/ru/site.json';
import { GuestNav } from './GuestNav';

afterEach(() => vi.unstubAllGlobals());

async function show(manga: boolean, asked: string[] = []) {
  vi.stubGlobal('fetch', async (input: RequestInfo | URL) => { asked.push(new URL((input as Request).url).pathname); return new Response(manga ? '{"seasons":[],"genres":[],"fresh":[]}' : '{"status":404}', { status: manga ? 200 : 404, headers: { 'content-type': manga ? 'application/json' : 'application/problem+json' } }); });
  const i18n = await createI18n({ ru: { ...commonResources.ru, site } });
  render(
    <I18nextProvider i18n={i18n}>
      <QueryClientProvider client={new QueryClient()}><MemoryRouter initialEntries={['/anime/schedule']}><GuestNav /></MemoryRouter></QueryClientProvider>
    </I18nextProvider>,
  );
  return within(screen.getByRole('navigation', { name: 'Открытые разделы' }));
}

it('меню гостя: аниме, манга и расписание; открытый раздел отмечен', async () => {
  const nav = await show(true);
  expect(await nav.findByRole('link', { name: 'Манга' })).toHaveAttribute('href', '/manga');
  expect(nav.getByRole('link', { name: 'Аниме' })).not.toHaveAttribute('aria-current');
  expect(nav.getByRole('link', { name: 'Расписание' })).toHaveAttribute('aria-current', 'page');
});

it('выключенной манги в меню нет', async () => {
  const nav = await show(false);
  // пока неизвестно — на месте, чтобы меню не раздвигалось
  expect(nav.getAllByRole('link').map((x) => x.textContent)).toEqual(['Аниме', 'Манга', 'Расписание']);
  await vi.waitFor(() => expect(nav.getAllByRole('link').map((x) => x.textContent)).toEqual(['Аниме', 'Расписание']));
});

it('данные раздела грузятся уже при наведении на ссылку', async () => {
  const asked: string[] = [];
  const nav = await show(false, asked);
  await userEvent.hover(nav.getByRole('link', { name: 'Расписание' }));
  await vi.waitFor(() => expect(asked).toContain('/api/v1/public/schedule'));
  expect(asked).not.toContain('/api/v1/public/shelf');
  await userEvent.hover(nav.getByRole('link', { name: 'Аниме' }));
  await vi.waitFor(() => expect(asked).toContain('/api/v1/public/shelf'));
});
