import { commonResources, createI18n } from '@anime-hub/i18n';
import { UiProvider } from '@anime-hub/ui';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { I18nextProvider } from 'react-i18next';
import { MemoryRouter } from 'react-router';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';
import site from '../../../locales/ru/site.json';
import { IdentifyScreen } from './IdentifyScreen';

vi.mock('./crop', () => ({ cropFrame: vi.fn(async () => new Blob(['cropped'], { type: 'image/jpeg' })) }));

const brief = { id: 5, name: 'Коллекционер страха', name_orig: 'Kyoufu Collector', release_status: 'released', episodes_aired: 12, episodes_total: 12, kind: 'tv', year: 2025, score: 7.1, sources: [] };
const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status, headers: { 'content-type': status === 200 ? 'application/json' : 'application/problem+json' } });
const found = { status: 'found', cropped: false, items: [{ confidence: 'sure', similarity: 0.988, episode: '10', at_seconds: 514, name: 'Kyoufu Collector', title: brief }] };
const nothing = { status: 'not_found', cropped: false, items: [] };

function fakeApi(answers: unknown[], opts: { enabled?: boolean } = {}) {
  const queue = [...answers];
  const posts: { query: string; type: string | null; size: number }[] = [];
  vi.stubGlobal('fetch', async (input: RequestInfo | URL) => {
    const req = input as Request;
    const url = new URL(req.url);
    const path = url.pathname.replace('/api', '');
    if (path === '/v1/me/identify' && req.method === 'GET') return opts.enabled === false ? json({}, 404) : json({ per_day: 20, left: 17, max_bytes: 10485760 });
    if (path === '/v1/me/identify' && req.method === 'POST') {
      posts.push({ query: url.search, type: req.headers.get('content-type'), size: (await req.clone().arrayBuffer()).byteLength });
      const next = queue.shift();
      return typeof next === 'number' ? json({}, next) : json(next);
    }
    return json({}, 404);
  });
  return posts;
}

async function renderScreen() {
  const i18n = await createI18n({ ru: { ...commonResources.ru, site } });
  return render(
    <I18nextProvider i18n={i18n}>
      <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
        <UiProvider><MemoryRouter><IdentifyScreen /></MemoryRouter></UiProvider>
      </QueryClientProvider>
    </I18nextProvider>,
  );
}

const frame = () => new File([new Uint8Array(32)], 'frame.png', { type: 'image/png' });

beforeAll(() => {
  URL.createObjectURL = vi.fn(() => 'blob:frame');
  URL.revokeObjectURL = vi.fn();
});
afterEach(() => vi.unstubAllGlobals());

describe('«Что за аниме»', () => {
  it('выбранный кадр уходит файлом, ответ показывает тайтл, серию, время и уверенность', async () => {
    const posts = fakeApi([found]);
    await renderScreen();
    expect(await screen.findByText('Осталось поисков сегодня: 17 из 20.')).toBeInTheDocument();
    await userEvent.upload(screen.getByLabelText('Выберите кадр из аниме'), frame());
    expect(await screen.findByRole('button', { name: 'Коллекционер страха' })).toBeInTheDocument();
    expect(screen.getByText('Уверенно')).toBeInTheDocument();
    expect(screen.getByText('Серия 10 · 8:34 · совпадение 99 %')).toBeInTheDocument();
    expect(posts).toHaveLength(1);
    expect(posts[0]).toMatchObject({ query: '?cropped=false', type: 'image/png', size: 32 });
    expect(screen.queryByRole('button', { name: /Попробовать без подписей/ })).toBeNull();
  });

  it('если не нашлось, предлагает вторую попытку без подписей: уходит обрезанный кадр с пометкой', async () => {
    const posts = fakeApi([nothing, { ...found, cropped: true }]);
    await renderScreen();
    await userEvent.upload(screen.getByLabelText('Выберите кадр из аниме'), frame());
    expect(await screen.findByText('Ничего не нашлось')).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Попробовать без подписей и кнопок плеера' }));
    expect(await screen.findByRole('button', { name: 'Коллекционер страха' })).toBeInTheDocument();
    expect(posts.map((p) => p.query)).toEqual(['?cropped=false', '?cropped=true']);
    expect(posts[1]?.type).toBe('image/jpeg');
    // повторной обрезки уже обрезанного кадра не предлагаем
    expect(screen.queryByRole('button', { name: /Попробовать без подписей/ })).toBeNull();
  });

  it('тайтла нет в каталоге: показываем название сервиса и ссылку на поиск', async () => {
    fakeApi([{ status: 'found', cropped: false, items: [{ confidence: 'maybe', similarity: 0.85, episode: null, at_seconds: null, name: 'Some Show', title: null }] }]);
    await renderScreen();
    await userEvent.upload(screen.getByLabelText('Выберите кадр из аниме'), frame());
    expect(await screen.findByText('Some Show')).toBeInTheDocument();
    expect(screen.getByRole('link', { name: 'Найти в поиске' })).toHaveAttribute('href', '/search');
    expect(screen.getByText('Возможно')).toBeInTheDocument();
  });

  it('очередь сервиса и сбой отвечают понятными текстами', async () => {
    fakeApi([429, 503]);
    await renderScreen();
    await userEvent.upload(screen.getByLabelText('Выберите кадр из аниме'), frame());
    expect(await screen.findByRole('alert')).toHaveTextContent('Сервис поиска сейчас занят');
    await userEvent.upload(screen.getByLabelText('Выберите кадр из аниме'), frame());
    await waitFor(() => expect(screen.getByRole('alert')).toHaveTextContent('Сервис поиска не отвечает'));
  });
});
