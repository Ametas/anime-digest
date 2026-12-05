import { commonResources, createI18n } from '@anime-hub/i18n';
import { UiProvider } from '@anime-hub/ui';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { I18nextProvider } from 'react-i18next';
import { MemoryRouter } from 'react-router';
import { afterEach, describe, expect, it, vi } from 'vitest';
import site from '../../../locales/ru/site.json';
import { TitleSheetHost } from './TitleSheetHost';

const title = { id: 1, name: 'Данданн', name_orig: 'Dandadan', release_status: 'ongoing', episodes_aired: 9, episodes_total: 12, kind: 'tv', year: 2024, franchise_id: 7, sources: [{ code: 'shikimori', name: 'Shikimori' }, { code: 'kitsu', name: 'Kitsu' }] };
const entry = { title, status: 'watching', progress: 6, rating: null, updated_at: '2026-01-01T00:00:00Z', completed_now: false };
const franchise = {
  approximate: false, entries: [entry], hidden: 0, id: 7, main_only: false, name: 'Данданн', titles_total: 2,
  titles: [{ id: 1, name: 'Данданн', kind: 'tv', year: 2024, status: 'watching', progress: 6 }, { id: 2, name: 'Данданн: фильм', kind: 'movie', year: 2026 }],
};

interface Call { method: string; path: string; body: unknown }

function fakeApi() {
  const calls: Call[] = [];
  vi.stubGlobal('fetch', async (input: RequestInfo | URL) => {
    const req = input as Request;
    const path = new URL(req.url).pathname.replace('/api', '');
    calls.push({ method: req.method, path, body: req.method === 'GET' ? null : await req.clone().json().catch(() => null) });
    const ok = (body: unknown) => new Response(JSON.stringify(body), { status: 200, headers: { 'content-type': 'application/json' } });
    switch (`${req.method} ${path}`) {
      case 'GET /v1/me/diary/entries/1': return ok(entry);
      case 'GET /v1/me/diary/franchises/7': return ok(franchise);
      case 'GET /v1/catalog/titles/5': return ok({ dub_subscribed: false, dub_subscription_available: false, title: { id: 5, name: 'Новинка', name_orig: 'Shinkou', genres: ['Экшен', 'Комедия'], description: 'Короткое описание.', episodes_aired: 0, episodes_total: 12, kind: 'tv', year: 2026, links: [], release_status: 'anons', sources: [] } });
      case 'PATCH /v1/me/diary/entries/1': return ok(entry);
      case 'GET /v1/me/diary/entries/2': return new Response('{}', { status: 404, headers: { 'content-type': 'application/problem+json' } });
      case 'GET /v1/catalog/titles/2': return ok({ dub_subscribed: false, dub_subscription_available: false, title: { id: 2, name: 'Данданн: фильм', name_orig: 'Dandadan Movie', genres: [], episodes_aired: 1, episodes_total: 1, kind: 'movie', year: 2026, links: [], release_status: 'anons', sources: [] } });
      case 'DELETE /v1/me/diary/entries/1': return new Response(null, { status: 204 });
      case 'POST /v1/me/diary/entries': return ok(entry);
      case 'POST /v1/me/diary/franchises/7/add-all': return ok({ added: 1, existing: 1, limit_reached: false, skipped: 0, source: 'shikimori' });
      default: return new Response('{}', { status: 404, headers: { 'content-type': 'application/problem+json' } });
    }
  });
  return calls;
}

async function renderAt(url: string) {
  const i18n = await createI18n({ ru: { ...commonResources.ru, site } });
  return render(
    <I18nextProvider i18n={i18n}>
      <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
        <UiProvider><MemoryRouter initialEntries={[url]}><TitleSheetHost /></MemoryRouter></UiProvider>
      </QueryClientProvider>
    </I18nextProvider>,
  );
}

afterEach(() => vi.unstubAllGlobals());

describe('шторка карточки тайтла', () => {
  it('показывает статус, прогресс, источники и состав франшизы', async () => {
    fakeApi();
    await renderAt('/?title=1');
    const dialog = await screen.findByRole('dialog', { name: 'Данданн' });
    expect(within(dialog).getByRole('radio', { name: 'Смотрю' })).toBeChecked();
    expect(await within(dialog).findByText('6 / 12')).toBeInTheDocument();
    expect(within(dialog).getByText('Shikimori · Kitsu')).toBeInTheDocument();
    expect(await within(dialog).findByText('Данданн: фильм')).toBeInTheDocument();
    expect(within(dialog).getByRole('button', { name: 'Добавить в дневник: Данданн: фильм' })).toBeInTheDocument();
  });

  it('статус, серия и оценка уходят в API абсолютными значениями', async () => {
    const calls = fakeApi();
    await renderAt('/?title=1');
    const dialog = await screen.findByRole('dialog');
    await userEvent.click(await within(dialog).findByRole('radio', { name: 'Просмотрено' }));
    await userEvent.click(within(dialog).getByRole('button', { name: 'Серией больше: Данданн' }));
    await userEvent.click(within(dialog).getByRole('radio', { name: '9' }));
    await vi.waitFor(() => {
      const bodies = calls.filter((c) => c.method === 'PATCH').map((c) => c.body);
      expect(bodies).toEqual([{ status: 'completed' }, { progress: 7 }, { rating: 9 }]);
    });
  });

  it('«Убрать из дневника» удаляет запись и закрывает шторку', async () => {
    const calls = fakeApi();
    await renderAt('/?title=1');
    await userEvent.click(await screen.findByRole('button', { name: 'Убрать из дневника' }));
    await vi.waitFor(() => expect(calls.some((c) => c.method === 'DELETE')).toBe(true));
    await vi.waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
  });

  it('франшиза: состав и «Добавить весь состав»', async () => {
    const calls = fakeApi();
    await renderAt('/?franchise=7');
    const dialog = await screen.findByRole('dialog', { name: 'Данданн' });
    expect(await within(dialog).findByText('В дневнике 1 из 2')).toBeInTheDocument();
    await userEvent.click(within(dialog).getByRole('button', { name: 'Добавить весь состав' }));
    await vi.waitFor(() => expect(calls.some((c) => c.path === '/v1/me/diary/franchises/7/add-all')).toBe(true));
  });

  it('тайтл вне дневника: карточка каталога и «В дневник»', async () => {
    const calls = fakeApi();
    await renderAt('/?title=5');
    const dialog = await screen.findByRole('dialog');
    expect(await within(dialog).findByText('Короткое описание.')).toBeInTheDocument();
    expect(within(dialog).getByText('Экшен · Комедия')).toBeInTheDocument();
    await userEvent.click(within(dialog).getByRole('button', { name: 'В дневник' }));
    await vi.waitFor(() => expect(calls.find((c) => c.method === 'POST')?.body).toMatchObject({ title_id: 5, status: 'planned' }));
  });

  it('без параметров в адресе шторки нет', async () => {
    fakeApi();
    await renderAt('/');
    expect(screen.queryByRole('dialog')).toBeNull();
  });

  it('быстрый выбор серии: «С нуля» и конкретная серия уходят в API абсолютным числом', async () => {
    const calls = fakeApi();
    await renderAt('/?title=1');
    const dialog = await screen.findByRole('dialog');
    await userEvent.click(await within(dialog).findByRole('button', { name: 'Серия 9: Данданн' }));
    await userEvent.click(within(dialog).getByRole('button', { name: 'С нуля' }));
    await userEvent.click(within(dialog).getByRole('button', { name: 'Все серии' }));
    await vi.waitFor(() => expect(calls.filter((c) => c.method === 'PATCH').map((c) => c.body)).toEqual([{ progress: 9 }, { progress: 0 }, { progress: 12 }]));
  });

  it('стрелки по франшизе: у первого тайтла «назад» выключена, «вперёд» открывает соседа', async () => {
    const calls = fakeApi();
    await renderAt('/?title=1');
    const dialog = await screen.findByRole('dialog');
    expect(await within(dialog).findByText('1 / 2')).toBeInTheDocument();
    expect(within(dialog).getByRole('button', { name: 'Это первый тайтл франшизы' })).toBeDisabled();
    await userEvent.click(within(dialog).getByRole('button', { name: 'Следующий тайтл франшизы: Данданн: фильм' }));
    await vi.waitFor(() => expect(calls.some((c) => c.path === '/v1/me/diary/entries/2')).toBe(true));
  });
});
