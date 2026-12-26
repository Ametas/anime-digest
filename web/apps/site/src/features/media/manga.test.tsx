import { commonResources, createI18n } from '@anime-hub/i18n';
import { UiProvider } from '@anime-hub/ui';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import type { ReactNode } from 'react';
import { I18nextProvider } from 'react-i18next';
import { MemoryRouter, useLocation } from 'react-router';
import { afterEach, describe, expect, it, vi } from 'vitest';
import site from '../../../locales/ru/site.json';
import { DiaryScreen, EntryPanel } from '../diary';
import type { Entry } from '../diary/model';
import { SearchScreen } from '../search';

const berserk = (extra: object = {}, title: object = {}) => ({
  title: { id: 7, name: 'Берсерк', name_orig: 'Berserk', slug: 'berserk', kind: 'manga', year: 1989, release_status: 'ongoing', episodes_aired: 0, episodes_total: null, sources: [], manga: { chapters_total: null, volumes_total: null }, ...title },
  status: 'watching', progress: 386, progress_volumes: 42, updated_at: '2026-01-01T00:00:00Z', completed_now: false, ...extra,
}) as unknown as Entry;
const zero = { planned: 0, watching: 1, completed: 0, on_hold: 0, dropped: 0 };

interface Call { key: string; query: URLSearchParams; body: unknown }

function fakeApi(manga = true) {
  const calls: Call[] = [];
  const fetchImpl = async (input: RequestInfo | URL) => {
    const req = input as Request;
    const url = new URL(req.url);
    const call: Call = { key: `${req.method} ${url.pathname.replace('/api', '')}`, query: url.searchParams, body: req.method === 'GET' ? null : await req.clone().json().catch(() => null) };
    calls.push(call);
    const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } });
    switch (call.key) {
      case 'GET /v1/catalog/sources': return json({ manga, default_source: 'annict', sources: [{ code: 'annict', name: 'Annict', manga: false }, { code: 'shikimori', name: 'Shikimori', manga }] });
      case 'GET /v1/me/diary/list-view': return json({ status: null, sort: 'recent', genre_id: null });
      case 'GET /v1/me/diary/summary': return json({ counts: zero, grouped: zero, grouped_total: 1, total: 1, used: 1, limit: 500, remaining: 499 });
      case 'GET /v1/me/diary/facets': return json({ total: 1, genres: [] });
      case 'GET /v1/me/diary/entries': return json({ items: call.query.get('media') === 'manga' ? [berserk()] : [], next_cursor: null });
      case 'GET /v1/me/diary/groups': return json({ items: [], next_cursor: null });
      case 'PATCH /v1/me/diary/entries/7': return json(berserk(call.body as object));
      case 'POST /v1/me/diary/entries/from-source': return json({ created: true, entry: berserk() }, 201);
      case 'GET /v1/catalog/source-search': return json({
        source: 'shikimori', status: 'ok', retryable: false, page: 1, has_more: false, cached: false, franchises: [],
        items: [{ source: 'shikimori', external_id: '2', display_name: 'Берсерк', names: [], kind: 'manhwa', year: 1989, can_add: true, manga: { chapters_total: 201, volumes_total: 15 } }],
      });
      default: return json({}, 404);
    }
  };
  return { calls, fetchImpl, of: (key: string) => calls.filter((c) => c.key === key) };
}

const Where = () => { const l = useLocation(); return <output aria-label="адрес">{l.pathname + l.search}</output>; };

async function show(api: ReturnType<typeof fakeApi>, node: ReactNode, at = '/') {
  vi.stubGlobal('fetch', api.fetchImpl);
  const i18n = await createI18n({ ru: { ...commonResources.ru, site } });
  return render(
    <I18nextProvider i18n={i18n}>
      <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
        <UiProvider><MemoryRouter initialEntries={[at]}>{node}<Where /></MemoryRouter></UiProvider>
      </QueryClientProvider>
    </I18nextProvider>,
  );
}

afterEach(() => vi.unstubAllGlobals());

describe('раздел «Манга»', () => {
  it('дневник переключается на мангу: свои записи, счётчики и слова, без расписания и франшиз', async () => {
    const api = fakeApi();
    await show(api, <DiaryScreen />);
    await userEvent.click(await screen.findByRole('radio', { name: 'Манга' }));
    expect(screen.getByLabelText('адрес')).toHaveTextContent('/?media=manga');
    expect(await screen.findByRole('button', { name: 'Берсерк' })).toBeInTheDocument();
    expect(screen.getByRole('tab', { name: /Читаю/ })).toBeInTheDocument();
    expect(screen.getByRole('tab', { name: /Прочитано/ })).toBeInTheDocument();
    expect(screen.getByText('386 глав')).toBeInTheDocument();
    expect(await screen.findByText(/1 из 500/)).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Отметить главу 387' })).toBeEnabled();
    expect(screen.queryByRole('button', { name: 'По франшизам' })).not.toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'С уведомлениями' })).not.toBeInTheDocument();
    expect(api.of('GET /v1/me/diary/summary').at(-1)?.query.get('media')).toBe('manga');

    // вид списка манги не затирает запомненный вид списка аниме
    await userEvent.click(screen.getByRole('tab', { name: /Читаю/ }));
    expect(api.of('PUT /v1/me/diary/list-view')).toHaveLength(0);
  });

  it('пока манга выключена, переключателя нет, а ссылка с разделом открывает аниме', async () => {
    const api = fakeApi(false);
    await show(api, <DiaryScreen />, '/diary?media=manga');
    expect(await screen.findByRole('tab', { name: /Смотрю/ })).toBeInTheDocument();
    expect(screen.queryByRole('radio', { name: 'Манга' })).not.toBeInTheDocument();
  });

  it('главы и тома отмечаются отдельно: кнопками и вводом номера', async () => {
    const api = fakeApi();
    await show(api, <EntryPanel entry={berserk()} saving={false} />);
    await userEvent.click(screen.getByRole('button', { name: 'Главой больше: Берсерк' }));
    await userEvent.click(screen.getByRole('button', { name: 'Томом больше: Берсерк' }));
    await userEvent.click(screen.getByRole('button', { name: '386: ввести номер главы' }));
    const field = screen.getByRole('textbox', { name: 'На какой вы главе' });
    await userEvent.clear(field);
    await userEvent.type(field, '390{Enter}');
    expect(api.of('PATCH /v1/me/diary/entries/7').map((c) => c.body)).toEqual([{ progress: 387 }, { progress_volumes: 43 }, { progress: 390 }]);
    expect(screen.queryByRole('textbox')).not.toBeInTheDocument();
    // статусы — словами про чтение
    expect(within(screen.getByRole('radiogroup', { name: 'Статус' })).getByRole('radio', { name: 'Читаю' })).toBeInTheDocument();
  });

  it('у закончившейся манги больше последней главы не отметить', async () => {
    const api = fakeApi();
    await show(api, <EntryPanel entry={berserk({ progress: 200, progress_volumes: 15 }, { release_status: 'released', manga: { chapters_total: 201, volumes_total: 15 } })} saving={false} />);
    expect(screen.getByRole('button', { name: 'Томом больше: Берсерк' })).toBeDisabled();
    await userEvent.click(screen.getByRole('button', { name: '200 / 201: ввести номер главы' }));
    const field = screen.getByRole('textbox', { name: 'На какой вы главе' });
    await userEvent.clear(field);
    await userEvent.type(field, '202');
    expect(field).toHaveAccessibleDescription('Всего их 201');
    expect(screen.getByRole('button', { name: 'Сохранить' })).toBeDisabled();
  });

  it('поиск манги спрашивает только источники, у которых она есть, и добавляет именно мангу', async () => {
    const api = fakeApi();
    await show(api, <SearchScreen />, '/search?media=manga');
    expect(await screen.findByRole('button', { name: 'Shikimori' })).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Annict' })).not.toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'По франшизам' })).not.toBeInTheDocument();
    expect(screen.getByRole('button', { name: /Поднятие уровня/ })).toBeInTheDocument();
    await userEvent.type(screen.getByRole('searchbox', { name: 'Поиск тайтлов' }), 'берсерк{Enter}');
    expect(await screen.findByText(/Манхва · 1989 · 201 гл\./)).toBeInTheDocument();
    expect(api.of('GET /v1/catalog/source-search')[0]?.query.get('media')).toBe('manga');
    await userEvent.click(screen.getByRole('button', { name: 'Добавить в дневник: Берсерк' }));
    expect(api.of('POST /v1/me/diary/entries/from-source')[0]?.body).toMatchObject({ source: 'shikimori', external_id: '2', media: 'manga' });
    // карточка источника: номер с приставкой, чтобы не спутать с аниме под тем же номером
    await userEvent.click(screen.getByRole('button', { name: 'Берсерк' }));
    expect(screen.getByLabelText('адрес')).toHaveTextContent('src=manga%3Ashikimori%3A2');
  });
});
