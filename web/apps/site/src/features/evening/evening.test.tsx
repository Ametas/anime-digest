import { commonResources, createI18n } from '@anime-hub/i18n';
import { UiProvider } from '@anime-hub/ui';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { I18nextProvider } from 'react-i18next';
import { MemoryRouter } from 'react-router';
import { afterEach, describe, expect, it, vi } from 'vitest';
import site from '../../../locales/ru/site.json';
import { todayIn } from '../schedule/model';
import { EveningCard } from './index';
import { evening, LIMIT } from './model';

afterEach(() => vi.unstubAllGlobals());

const title = (id: number, extra: object = {}) => ({ id, name: `Тайтл ${id}`, name_orig: `T${id}`, slug: '', kind: 'tv', year: 2026, release_status: 'ongoing', episodes_aired: 8, episodes_total: 12, sources: [], ...extra });
const item = (id: number, episode: number, at: string, extra: object = {}) => ({ title: title(id), kind: 'air_jp', episode, at, precision: 'exact', status: 'watching', progress: episode - 1, ...extra });
const entry = (id: number, progress: number, extra: object = {}) => ({ title: title(id, extra), status: 'watching', progress });

const DAY = '2026-12-23';
const NOW = new Date(`${DAY}T18:00:00Z`);
const rows = (items: object[], watching: object[] = []) => evening(items as never, watching as never, DAY, NOW).map((r) => [r.kind, r.title.id, r.episode, r.behind]);

describe('что посмотреть вечером', () => {
  it('сначала вышедшее, потом ожидаемое, потом недосмотренное', () => {
    const items = [item(1, 5, `${DAY}T20:00:00Z`), item(2, 8, `${DAY}T10:00:00Z`, { progress: 3 })];
    expect(rows(items, [entry(3, 6), entry(4, 8), entry(2, 3)])).toEqual([['out', 2, 8, 5], ['soon', 1, 5, 0], ['left', 3, 7, 2]]);
  });

  it('отмеченная серия не предлагается, озвучка и эфир одного тайтла — одна строка', () => {
    const items = [
      item(1, 5, `${DAY}T10:00:00Z`, { progress: 5 }),
      item(2, 4, `${DAY}T09:00:00Z`), item(2, 4, `${DAY}T09:30:00Z`, { kind: 'dub_ru', precision: 'day' }),
      // одна серия вышла, вторая ещё нет: важнее вышедшая
      item(3, 6, `${DAY}T22:00:00Z`, { progress: 4 }), item(3, 5, `${DAY}T08:00:00Z`),
    ];
    expect(rows(items)).toEqual([['out', 2, 4, 1], ['out', 3, 5, 1]]);
    expect(evening(items as never, [], DAY, NOW)[0]!.dub).toBe(true);
  });

  it('список короткий', () => {
    expect(rows([], Array.from({ length: 9 }, (_, i) => entry(i + 1, 1)))).toHaveLength(LIMIT);
  });
});

/** Рисует карточку на ответах API; возвращает изменяющие запросы. */
async function show(answers: Record<string, unknown>) {
  const writes: string[] = [];
  vi.stubGlobal('fetch', async (input: RequestInfo | URL) => {
    const request = input as Request;
    const path = new URL(request.url).pathname.replace(/^\/api/, '');
    if (request.method !== 'GET') writes.push(`${request.method} ${path} ${await request.text()}`);
    const body = path === '/v1/me' ? { timezone: 'Europe/Moscow' } : request.method === 'POST' ? { created: true, entry: { status: 'planned' } } : answers[path];
    return new Response(JSON.stringify(body ?? {}), { status: body ? 200 : 404, headers: { 'content-type': 'application/json' } });
  });
  const i18n = await createI18n({ ru: { ...commonResources.ru, site } });
  render(
    <I18nextProvider i18n={i18n}>
      <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
        <UiProvider><MemoryRouter><EveningCard /></MemoryRouter></UiProvider>
      </QueryClientProvider>
    </I18nextProvider>,
  );
  return writes;
}
const schedule = (items: object[], approximate = false) => ({ approximate, days: [{ date: todayIn('Europe/Moscow'), items }] });

describe('карточка «Ваш вечер»', () => {
  it('отставшему предлагает отметить следующую серию, а не сегодняшнюю', async () => {
    const writes = await show({
      '/v1/me/schedule': schedule([item(2, 8, '2020-01-01T00:00:00Z', { progress: 3 })], true),
      '/v1/me/diary/entries': { items: [] },
      '/v1/me/diary/entries/2': entry(2, 4),
    });
    const row = (await screen.findByRole('button', { name: 'Тайтл 2' })).closest('li')!;
    expect(within(row).getByText('сегодня вышла серия 8 · не просмотрено 5 серий')).toBeInTheDocument();
    expect(screen.getByRole('note')).toHaveTextContent('Расписание приблизительное');
    await userEvent.click(within(row).getByRole('button', { name: 'Отметить серию 4: Тайтл 2' }));
    await waitFor(() => expect(writes).toEqual(['PATCH /v1/me/diary/entries/2 {"progress":4}']));
  });

  it('когда смотреть нечего — совет из подбора, а без подбора — поиск', async () => {
    const quiet = { '/v1/me/schedule': schedule([]), '/v1/me/diary/entries': { items: [] } };
    const writes = await show({ ...quiet, '/v1/me/recommendations': { items: [{ title: title(7, { score: 8.4 }), tag: null }] } });
    expect(await screen.findByText('Всё, что вы смотрите, досмотрено. Может, начать это?')).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Добавить в дневник: Тайтл 7' }));
    await waitFor(() => expect(writes[0]).toContain('"title_id":7'));
    expect(await screen.findByText('в дневнике: в планах')).toBeInTheDocument();
  });

  it('без подбора ведёт в каталог', async () => {
    await show({ '/v1/me/schedule': schedule([]), '/v1/me/diary/entries': { items: [] } });
    expect(await screen.findByRole('link', { name: 'Открыть каталог' })).toHaveAttribute('href', '/search');
  });

  it('расписание не ответило: недосмотренное показывает, но предупреждает', async () => {
    await show({ '/v1/me/diary/entries': { items: [entry(3, 6)] } });
    expect(await screen.findByText('дальше серия 7 · не просмотрено 2 серии')).toBeInTheDocument();
    expect(screen.getByRole('note')).toHaveTextContent('Не удалось загрузить расписание');
  });
});
