import { commonResources, createI18n } from '@anime-hub/i18n';
import { UiProvider } from '@anime-hub/ui';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { I18nextProvider } from 'react-i18next';
import { MemoryRouter } from 'react-router';
import { afterEach, describe, expect, it, vi } from 'vitest';
import site from '../../../locales/ru/site.json';
import { TitleSheetHost } from '../diary/TitleSheetHost';

const hit = (id: string, name: string, extra: object = {}) => ({
  source: 'shikimori', external_id: id, display_name: name, names: [{ name: `${name} (orig)`, kind: 'orig' }], kind: 'tv', year: 2023, episodes_total: 12,
  can_add: true, dub_subscription_available: false, side_story: false, ...extra,
});

interface Call { method: string; path: string; body: unknown }

function fakeApi(card: object = {}, franchise: object = {}) {
  const calls: Call[] = [];
  vi.stubGlobal('fetch', async (input: RequestInfo | URL) => {
    const req = input as Request;
    const path = new URL(req.url).pathname.replace('/api', '');
    calls.push({ method: req.method, path, body: req.method === 'GET' ? null : await req.clone().json().catch(() => null) });
    const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status, headers: { 'content-type': status < 400 ? 'application/json' : 'application/problem+json' } });
    switch (`${req.method} ${path}`) {
      case 'GET /v1/catalog/sources': return json({ default_source: 'shikimori', sources: [{ code: 'shikimori', name: 'Shikimori', capabilities: { franchises: true } }] });
      case 'GET /v1/catalog/source-titles/shikimori/5':
        return json({ ...hit('5', 'Монстр'), source_name: 'Shikimori', genres: ['Триллер', 'Драма'], description: 'Хирург спасает мальчика.', title_id: null, ...card });
      case 'GET /v1/catalog/source-franchise':
        return json({ source: 'shikimori', status: 'ok', retryable: false, page: 1, has_more: false, name: 'Монстр', total: 2, in_diary: 1, side_total: 0, kinds: [], main_only: false, items: [hit('5', 'Монстр: сезон 1', { in_diary: 'watching' }), hit('6', 'Монстр: сезон 2')], ...franchise });
      case 'POST /v1/me/diary/entries/from-source': return json({ created: true, entry: {} }, 201);
      case 'POST /v1/me/diary/franchises/from-source': return json({ added: 1, existing: 1, limit_reached: false, skipped: 0, source: 'shikimori' });
      default: return json({ type: 'x', title: 'nf', status: 404, code: 'not_found', detail: 'x' }, 404);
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

describe('шторки результатов поиска', () => {
  it('карточка тайтла источника: описание, жанры, «Добавить» и «Состав франшизы»', async () => {
    const calls = fakeApi();
    await renderAt('/?src=shikimori:5');
    const dialog = await screen.findByRole('dialog');
    expect(await within(dialog).findByText('Хирург спасает мальчика.')).toBeInTheDocument();
    expect(within(dialog).getByText('Триллер · Драма')).toBeInTheDocument();
    expect(within(dialog).getByRole('button', { name: 'Состав франшизы' })).toBeInTheDocument();
    await userEvent.click(within(dialog).getByRole('button', { name: 'Добавить' }));
    await vi.waitFor(() => expect(calls.find((c) => c.path === '/v1/me/diary/entries/from-source')?.body).toMatchObject({ source: 'shikimori', external_id: '5', status: 'planned' }));
  });

  it('тайтл источника, который уже есть в каталоге, открывается обычной карточкой каталога', async () => {
    const calls = fakeApi({ title_id: 42 });
    await renderAt('/?src=shikimori:5');
    await vi.waitFor(() => expect(calls.some((c) => c.path === '/v1/me/diary/entries/42')).toBe(true));
  });

  it('состав франшизы у источника: тайтлы по порядку, «Добавить всю франшизу»', async () => {
    const calls = fakeApi();
    await renderAt('/?sfr=shikimori:5');
    const dialog = await screen.findByRole('dialog');
    expect(await within(dialog).findByText('Тайтлов: 2, в дневнике: 1')).toBeInTheDocument();
    expect(within(dialog).getByRole('button', { name: 'Монстр: сезон 1' })).toBeInTheDocument();
    expect(within(dialog).getByRole('button', { name: 'Добавить в дневник: Монстр: сезон 2' })).toBeInTheDocument();
    await userEvent.click(within(dialog).getByRole('button', { name: 'Добавить всю франшизу' }));
    await vi.waitFor(() => expect(calls.find((c) => c.path === '/v1/me/diary/franchises/from-source')?.body).toEqual({ source: 'shikimori', external_id: '5' }));
    expect(await within(dialog).findByText('Добавлено: 1, уже было: 1')).toBeInTheDocument();
    expect(within(dialog).getByRole('link', { name: 'Перейти в дневник' })).toHaveAttribute('href', '/diary');
  });

  it('источник упёрся в лимит — не пустая франшиза, а отсчёт и повтор', async () => {
    const calls = fakeApi({}, { status: 'rate_limited', retryable: true, retry_after_secs: 30, items: [], name: null, total: 0, in_diary: 0 });
    await renderAt('/?sfr=shikimori:5');
    const dialog = await screen.findByRole('dialog');
    expect(await within(dialog).findByText(/Слишком много запросов/)).toBeInTheDocument();
    expect(within(dialog).getByText(/Повтор через 30 с/)).toBeInTheDocument();
    expect(within(dialog).queryByText(/Тайтлов: 0/)).toBeNull();
    await userEvent.click(within(dialog).getByRole('button', { name: 'Повторить' }));
    await vi.waitFor(() => expect(calls.filter((c) => c.path === '/v1/catalog/source-franchise').length).toBeGreaterThan(1));
  });

  it('источник не знает состава — понятное сообщение', async () => {
    fakeApi({}, { status: 'empty', items: [], name: null, total: 0, in_diary: 0 });
    await renderAt('/?sfr=shikimori:5');
    expect(await screen.findByText('У источника нет состава этой франшизы.')).toBeInTheDocument();
  });
});
