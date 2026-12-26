import { commonResources, createI18n } from '@anime-hub/i18n';
import { UiProvider } from '@anime-hub/ui';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { I18nextProvider } from 'react-i18next';
import { MemoryRouter } from 'react-router';
import { afterEach, describe, expect, it, vi } from 'vitest';
import site from '../../../locales/ru/site.json';
import { FriendProfile, ProfileScreen } from './ProfileScreen';

const title = (id: number, name: string) => ({ id, name, kind: 'tv', year: 2024, poster_url: null });

const own = {
  is_self: true, access: 'history', name: 'Аня', member_since: '2025-03-01T00:00:00Z', pro: true,
  stats: { titles: 12, completed: 5, watching: 3, episodes: 140, rated: 4, average_rating: 8.5 },
  watching: [{ title: title(1, 'Фрирен'), progress: 7 }],
  favorites: [{ title: title(2, 'Монстр'), rating: 10 }],
  genres: [{ name: 'Драма', percent: 100 }, { name: 'Экшен', percent: 40 }],
  activity: [{ at: '2026-12-14T10:00:00Z', kind: 'progress', data: { to: 7 }, title: title(1, 'Фрирен') }],
  achievements: { unlocked: 1, total: 10, items: [{ code: 'loyal_dog', title: 'Верный пёс', condition: 'Условие', metric: null, goal: 2, rarity: 'epic', artwork: 'PHN2Zz48L3N2Zz4=', unlocked_at: '2026-12-14T10:00:00Z' }] },
};

const closedFriend = { is_self: false, access: 'none', name: 'Боря', member_since: '2025-05-01T00:00:00Z', mutual_friends: 2, watching: [], favorites: [], genres: [], activity: [] };

const reader = {
  ...own, stats: { titles: 3, completed: 1, watching: 1, episodes: 386, rated: 1, average_rating: 10 },
  watching: [{ title: { ...title(7, 'Берсерк'), manga: { chapters_total: 400, volumes_total: null } }, progress: 386 }], favorites: [], genres: [],
  activity: [{ at: '2026-12-14T10:00:00Z', kind: 'progress', data: { to: 386 }, title: { ...title(7, 'Берсерк'), manga: {} } }],
};

function stub(routes: Record<string, { status: number; body: unknown }>) {
  const calls: { method: string; path: string; body: unknown }[] = [];
  vi.stubGlobal('fetch', async (input: RequestInfo | URL) => {
    const req = input as Request;
    calls.push({ method: req.method, path: new URL(req.url).pathname.replace('/api', ''), body: req.method === 'PUT' ? await req.clone().json().catch(() => null) : null });
    const url = new URL(req.url);
    const hit = routes[`${req.method} ${url.pathname.replace('/api', '')}${url.searchParams.get('media') === 'manga' ? '?media=manga' : ''}`] ?? { status: 404, body: {} };
    return new Response(JSON.stringify(hit.body), { status: hit.status, headers: { 'content-type': hit.status < 400 ? 'application/json' : 'application/problem+json' } });
  });
  return calls;
}

async function mount(ui: React.ReactElement) {
  const i18n = await createI18n({ ru: { ...commonResources.ru, site } });
  return render(
    <I18nextProvider i18n={i18n}>
      <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
        <UiProvider><MemoryRouter>{ui}</MemoryRouter></UiProvider>
      </QueryClientProvider>
    </I18nextProvider>,
  );
}

afterEach(() => vi.unstubAllGlobals());

describe('профиль', () => {
  it('свой профиль: имя, тариф, итоги, строки тайтлов и жанры', async () => {
    stub({ 'GET /v1/me/profile': { status: 200, body: own } });
    await mount(<ProfileScreen />);
    expect(await screen.findByRole('heading', { name: 'Аня' })).toBeInTheDocument();
    expect(screen.getByText('PRO')).toBeInTheDocument();
    expect(screen.getByText('8,5')).toBeInTheDocument();
    expect(screen.getAllByRole('button', { name: 'Фрирен' })).toHaveLength(2); // «смотрит» и недавнее
    expect(screen.getByRole('button', { name: 'Монстр' })).toBeInTheDocument();
    expect(screen.getByRole('list', { name: 'Жанры' })).toHaveTextContent('Драма');
    expect(screen.getAllByText('7 серий')).toHaveLength(2);
  });

  it('раздел «Манга»: главы вместо серий, достижения те же', async () => {
    stub({ 'GET /v1/me/profile': { status: 200, body: own }, 'GET /v1/me/profile?media=manga': { status: 200, body: reader }, 'GET /v1/catalog/sources': { status: 200, body: { manga: true, default_source: 'shikimori', sources: [] } } });
    await mount(<ProfileScreen slots={{ achievements: (shelf) => <p>наград: {shelf.unlocked}</p> }} />);
    await userEvent.click(await screen.findByRole('radio', { name: 'Манга' }));
    expect(await screen.findByText('Глав')).toBeInTheDocument();
    expect(screen.getByText('Читает')).toBeInTheDocument();
    expect(screen.getByRole('heading', { name: 'Сейчас читает' })).toBeInTheDocument();
    expect(screen.getByText('глава 386 из 400')).toBeInTheDocument();
    expect(screen.getByText('386 глав')).toBeInTheDocument();
    expect(screen.getByText('наград: 1')).toBeInTheDocument();
  });

  it('профиль друга с закрытым дневником: имя и общие друзья, без итогов', async () => {
    stub({ 'GET /v1/me/friends/5/profile': { status: 200, body: closedFriend } });
    await mount(<FriendProfile linkId={5} />);
    expect(await screen.findByRole('heading', { name: 'Боря' })).toBeInTheDocument();
    expect(screen.getByText('2 общих друга')).toBeInTheDocument();
    expect(screen.getByText(/ещё не открыл|пока не открыл/)).toBeInTheDocument();
    expect(screen.queryByLabelText('Итоги дневника')).not.toBeInTheDocument();
    expect(screen.queryByText('PRO')).not.toBeInTheDocument();
  });

  it('пропавшая связь у друга: блока нет, страницу объясняет дневник', async () => {
    stub({});
    const { container } = await mount(<FriendProfile linkId={9} />);
    await vi.waitFor(() => expect(screen.queryByLabelText('Загружаю профиль…')).not.toBeInTheDocument());
    expect(container.querySelector('h2')).toBeNull();
  });

  it('шторка настроек: выключатель блока уходит в API частичным телом, скрытый от друзей блок помечен', async () => {
    const settings = { show_stats: true, show_watching: true, show_favorites: false, show_genres: true, show_activity: true, show_mutual: true };
    const calls = stub({
      'GET /v1/me/profile': { status: 200, body: own },
      'GET /v1/me/profile/settings': { status: 200, body: settings },
      'PUT /v1/me/profile/settings': { status: 200, body: { ...settings, show_genres: false } },
    });
    await mount(<ProfileScreen />);
    expect(await screen.findByRole('heading', { name: 'Аня' })).toBeInTheDocument();
    expect(await screen.findByText('скрыто от друзей')).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Что видят друзья' }));
    const dialog = await screen.findByRole('dialog', { name: 'Что видят друзья' });
    const genres = await within(dialog).findByRole('switch', { name: 'Жанры' });
    expect(genres).toBeChecked();
    expect(within(dialog).getByRole('switch', { name: 'Любимое' })).not.toBeChecked();
    await userEvent.click(genres);
    await waitFor(() => expect(calls.find((c) => c.method === 'PUT')?.body).toEqual({ show_genres: false }));
  });

  it('слоты достижений: панель стоит выше жанров в боковой колонке, закреплённые — в шапке', async () => {
    stub({ 'GET /v1/me/profile': { status: 200, body: own }, 'GET /v1/me/profile/settings': { status: 200, body: { show_stats: true, show_watching: true, show_favorites: true, show_genres: true, show_activity: true, show_mutual: true } } });
    await mount(<ProfileScreen slots={{ achievements: (shelf) => <section aria-label="Достижения-слот">полка: {shelf.unlocked}</section>, pinned: (shelf) => <span>Закреплено: {shelf.items[0]?.code}</span> }} />);
    const panel = await screen.findByLabelText('Достижения-слот');
    const genres = screen.getByRole('list', { name: 'Жанры' });
    expect(panel.compareDocumentPosition(genres) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(within(screen.getByLabelText('Профиль')).getByText('Закреплено: loyal_dog')).toBeInTheDocument();
    expect(panel).toHaveTextContent('полка: 1');
  });

  it('без слотов ничего лишнего не рисуется', async () => {
    stub({ 'GET /v1/me/profile': { status: 200, body: { ...own, genres: [] } }, 'GET /v1/me/profile/settings': { status: 200, body: {} } });
    await mount(<ProfileScreen />);
    await screen.findByRole('heading', { name: 'Аня' });
    expect(screen.queryByLabelText('Достижения-слот')).not.toBeInTheDocument();
  });
});
