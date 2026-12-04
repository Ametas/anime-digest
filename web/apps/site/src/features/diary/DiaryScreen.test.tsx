import { commonResources, createI18n } from '@anime-hub/i18n';
import { UiProvider } from '@anime-hub/ui';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { I18nextProvider } from 'react-i18next';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import site from '../../../locales/ru/site.json';
import { DiaryScreen } from './DiaryScreen';

const title = (id: number, name: string, aired: number, total: number | null) => ({
  id, name, name_orig: name, release_status: total ? 'released' : 'ongoing', episodes_aired: aired, episodes_total: total, sources: [],
});
const entry = (id: number, name: string, progress: number, total: number | null, status = 'watching') => ({
  title: title(id, name, total ?? 5, total), status, progress, updated_at: '2026-01-01T00:00:00Z', completed_now: false,
});
const zero = { planned: 0, watching: 0, completed: 0, on_hold: 0, dropped: 0 };

interface Call { method: string; path: string; query: URLSearchParams; body: unknown }

/** Мини-API: отвечает на запросы дневника и записывает вызовы. */
function fakeApi(opts: { pages?: unknown[]; view?: object } = {}) {
  const calls: Call[] = [];
  const pages = opts.pages ?? [{ items: [{ entry: entry(1, 'Бездомный бог', 3, 12) }, { franchise: { id: 5, name: 'Монстр', entries_count: 4, completed_count: 1, updated_at: '2026-01-01T00:00:00Z' } }], next_cursor: null }];
  let view: object = opts.view ?? { status: null, sort: 'recent', genre_id: null };
  const fetchImpl = async (input: RequestInfo | URL) => {
    const req = input as Request;
    const url = new URL(req.url);
    const call: Call = { method: req.method, path: url.pathname.replace('/api', ''), query: url.searchParams, body: req.method === 'GET' ? null : await req.clone().json().catch(() => null) };
    calls.push(call);
    const ok = (body: unknown) => new Response(JSON.stringify(body), { status: 200, headers: { 'content-type': 'application/json' } });
    switch (`${req.method} ${call.path}`) {
      case 'GET /v1/me/diary/list-view': return ok(view);
      case 'PUT /v1/me/diary/list-view': view = call.body as object; return ok(view);
      case 'GET /v1/me/diary/summary':
        return ok({ counts: zero, total: 9, grouped: { ...zero, watching: 4, completed: 2 }, grouped_total: 6, used: 9, limit: 50, remaining: 41 });
      case 'GET /v1/me/diary/facets': return ok({ total: 6, genres: [{ id: 3, name: 'Комедия', count: 2 }] });
      case 'GET /v1/me/diary/groups': return ok(pages[Math.min(call.query.has('cursor') ? 1 : 0, pages.length - 1)]);
      case 'PATCH /v1/me/diary/entries/1': return ok(entry(1, 'Бездомный бог', (call.body as { progress: number }).progress, 12));
      default: return new Response('{}', { status: 404, headers: { 'content-type': 'application/problem+json' } });
    }
  };
  return { calls, fetchImpl };
}

async function renderScreen(api: ReturnType<typeof fakeApi>) {
  vi.stubGlobal('fetch', api.fetchImpl);
  const i18n = await createI18n({ ru: { ...commonResources.ru, site } });
  return render(
    <I18nextProvider i18n={i18n}>
      <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
        <UiProvider><DiaryScreen /></UiProvider>
      </QueryClientProvider>
    </I18nextProvider>,
  );
}

beforeEach(() => window.history.replaceState(null, '', '/diary'));
afterEach(() => vi.unstubAllGlobals());

describe('экран дневника', () => {
  it('показывает вкладки со счётчиками API, записи и франшизы', async () => {
    await renderScreen(fakeApi());
    expect(await screen.findByText('Бездомный бог')).toBeInTheDocument();
    expect(screen.getByText('Монстр')).toBeInTheDocument();
    expect(screen.getByText('завершено 1 из 4')).toBeInTheDocument();
    expect(screen.getByRole('tab', { name: /Смотрю/ })).toHaveTextContent('4');
    expect(screen.getByRole('tab', { name: /Все/ })).toHaveTextContent('6');
    expect(screen.getByText('Записей на тарифе: 9 из 50')).toBeInTheDocument();
  });

  it('смена вкладки сохраняется в API и перезапрашивает список с этим статусом', async () => {
    const api = fakeApi();
    await renderScreen(api);
    await userEvent.click(await screen.findByRole('tab', { name: /Просмотрено/ }));
    await vi.waitFor(() => expect(api.calls.some((c) => c.method === 'PUT' && (c.body as { status: string }).status === 'completed')).toBe(true));
    await vi.waitFor(() => expect(api.calls.some((c) => c.path === '/v1/me/diary/groups' && c.query.get('status') === 'completed')).toBe(true));
  });

  it('вид списка открывается таким, каким его оставили (вкладка из API)', async () => {
    await renderScreen(fakeApi({ view: { status: 'watching', sort: 'name', genre_id: null } }));
    expect(await screen.findByRole('tab', { name: /Смотрю/ })).toHaveAttribute('aria-selected', 'true');
  });

  it('«+» отправляет абсолютное значение серии; на пределе кнопка недоступна', async () => {
    const api = fakeApi();
    await renderScreen(api);
    await userEvent.click(await screen.findByRole('button', { name: 'Серией больше: Бездомный бог' }));
    await vi.waitFor(() => expect(api.calls.find((c) => c.method === 'PATCH')?.body).toEqual({ progress: 4 }));
  });

  it('предел серий — общее число, дальше «+» заблокирован', async () => {
    const api = fakeApi({ pages: [{ items: [{ entry: entry(1, 'Бездомный бог', 12, 12) }], next_cursor: null }] });
    await renderScreen(api);
    expect(await screen.findByRole('button', { name: 'Серией больше: Бездомный бог' })).toBeDisabled();
  });

  it('«Показать ещё» ведёт по курсору', async () => {
    const api = fakeApi({
      pages: [
        { items: [{ entry: entry(1, 'Первая', 1, 12) }], next_cursor: 'c2' },
        { items: [{ entry: entry(2, 'Вторая', 1, 12) }], next_cursor: null },
      ],
    });
    await renderScreen(api);
    await userEvent.click(await screen.findByRole('button', { name: 'Показать ещё' }));
    expect(await screen.findByText('Вторая')).toBeInTheDocument();
    expect(api.calls.some((c) => c.query.get('cursor') === 'c2')).toBe(true);
    expect(screen.queryByRole('button', { name: 'Показать ещё' })).toBeNull();
  });

  it('пустой список — понятное сообщение', async () => {
    await renderScreen(fakeApi({ pages: [{ items: [], next_cursor: null }] }));
    expect(await screen.findByText('Здесь пока пусто.')).toBeInTheDocument();
  });

  it('жанр из фасетов; выбор сохраняется целиком', async () => {
    const api = fakeApi();
    await renderScreen(api);
    const genre = await screen.findByRole('combobox', { name: 'Жанр' });
    await within(genre).findByRole('option', { name: 'Комедия (2)' });
    await userEvent.selectOptions(genre, 'Комедия (2)');
    await vi.waitFor(() => expect(api.calls.find((c) => c.method === 'PUT')?.body).toMatchObject({ genre_id: 3, sort: 'recent', status: null }));
  });
});
