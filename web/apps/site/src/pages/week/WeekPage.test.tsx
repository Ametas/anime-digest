import { commonResources, createI18n } from '@anime-hub/i18n';
import { UiProvider } from '@anime-hub/ui';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { I18nextProvider } from 'react-i18next';
import { MemoryRouter } from 'react-router';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import site from '../../../locales/ru/site.json';
import { WeekPage } from '.';

// среда; по Москве уже четверг
beforeEach(() => vi.useFakeTimers({ toFake: ['Date'], now: new Date('2026-12-30T21:30:00Z') }));
afterEach(() => { vi.unstubAllGlobals(); vi.useRealTimers(); });

const day = (date: string, items: object[] = []) => ({ date, items });
const title = { id: 5, name: 'Фрирен', name_orig: 'Frieren', slug: 'frieren', kind: 'tv', year: 2026, release_status: 'ongoing', episodes_aired: 3, sources: [] };

it('гость видит тот же календарь: неделя по дням, сегодня выбрано, стрелки листают до края, карточка ведёт на тайтл', async () => {
  const asked: (string | null)[] = [];
  vi.stubGlobal('fetch', async (input: RequestInfo | URL) => {
    const url = new URL((input as Request).url);
    const from = url.searchParams.get('from');
    if (url.pathname !== '/api/v1/public/schedule') return new Response('{}', { status: 401, headers: { 'content-type': 'application/problem+json' } });
    asked.push(from);
    const first = from === '2026-12-28';
    const days = first
      ? [day('2026-12-28'), day('2026-12-29'), day('2026-12-30'), day('2026-12-31', [{ title, kind: 'dub_ru', episode: 3, at: '2026-12-31T15:30:00Z', precision: 'exact' }]), day('2027-01-01'), day('2027-01-02'), day('2027-01-03')]
      : [day('2027-01-04')];
    return new Response(JSON.stringify({ first: '2026-12-28', last: '2027-01-04', schedule: { from, to: from, timezone: 'Europe/Moscow', approximate: false, days } }), { status: 200, headers: { 'content-type': 'application/json' } });
  });
  const i18n = await createI18n({ ru: { ...commonResources.ru, site } });
  render(
    <I18nextProvider i18n={i18n}>
      <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
        <UiProvider><MemoryRouter><WeekPage /></MemoryRouter></UiProvider>
      </QueryClientProvider>
    </I18nextProvider>,
  );
  expect(screen.getByRole('heading', { level: 1, name: 'Расписание' })).toBeInTheDocument();
  expect(screen.getByText('время московское')).toBeInTheDocument();
  const card = await screen.findByRole('link', { name: 'Фрирен' });
  expect(card).toHaveAttribute('href', '/anime/5-frieren');
  expect(screen.getAllByRole('tab')).toHaveLength(7);
  expect(screen.getByRole('tab', { selected: true })).toHaveTextContent('31');
  const slot = within(card.closest('li')!);
  expect(slot.getByText('18:30')).toBeInTheDocument();
  expect(slot.queryByRole('button')).toBeNull();
  // своих тайтлов у гостя нет, выбирать «Моё / Всё» не из чего
  expect(screen.queryByText('Моё')).toBeNull();

  expect(screen.getByRole('button', { name: 'Предыдущая неделя' })).toBeDisabled();
  await userEvent.click(screen.getByRole('button', { name: 'Следующая неделя' }));
  await vi.waitFor(() => expect(screen.getByRole('button', { name: 'Следующая неделя' })).toBeDisabled());
  expect(asked).toEqual(['2026-12-28', '2027-01-04']);
});
