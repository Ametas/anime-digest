import { commonResources, createI18n } from '@anime-hub/i18n';
import { UiProvider } from '@anime-hub/ui';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { I18nextProvider } from 'react-i18next';
import { MemoryRouter } from 'react-router';
import { afterEach, describe, expect, it, vi } from 'vitest';
import site from '../../../locales/ru/site.json';
import { MediaSwitch } from '../media';
import { startInTelegram } from '../telegram';
import { FriendDiary } from './FriendDiary';
import { FriendsScreen } from './FriendsScreen';
import { ShareTitle } from './ShareTitle';
import { TitleFriends } from './TitleFriends';

interface Call { method: string; path: string; body: unknown; query: URLSearchParams }

/** Подменяет API друзей: ответы по пути и методу, журнал вызовов. */
function stub(routes: Record<string, unknown>) {
  const calls: Call[] = [];
  vi.stubGlobal('fetch', async (input: RequestInfo | URL) => {
    const req = input as Request;
    const url = new URL(req.url);
    const path = url.pathname.replace('/api', '');
    const body = req.method === 'GET' || req.method === 'DELETE' ? null : await req.json().catch(() => null);
    calls.push({ method: req.method, path, body, query: url.searchParams });
    const media = url.searchParams.get('media');
    const hit = routes[`${req.method} ${path}${media ? `?media=${media}` : ''}`];
    if (hit === undefined) return new Response('{}', { status: 404, headers: { 'content-type': 'application/problem+json' } });
    return new Response(JSON.stringify(hit), { status: 200, headers: { 'content-type': 'application/json' } });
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

const friend = { link_id: 5, name: 'Аня', since: '2026-01-01T00:00:00Z', i_show: 'list', i_show_custom: false, they_show: 'ratings', accept_shares: true };
const anime = (id: number, name: string, total: number) => ({ id, name, kind: 'tv', episodes_total: total, sources: [] });
const base = {
  'GET /v1/me/friends': { items: [friend], used: 1, limit: 10 },
  'GET /v1/me/friends/settings': { accept_shares: true, default_level: 'list', alias: null },
  'GET /v1/me/friends/invites': [],
  'GET /v1/me/friends/blocks': [],
  'GET /v1/me/friends/now': { items: [] },
  'GET /v1/me/friends/feed': { items: [], next_cursor: null },
  'GET /v1/bots': [{ code: 'diary', name: 'Дневник', url: 'https://t.me/diary_bot' }],
};

describe('блок «У друзей» в шторке тайтла', () => {
  it('показывает друзей со статусом, серией и оценкой, если она открыта', async () => {
    stub({ 'GET /v1/me/friends/by-title/7': { items: [
      { link_id: 1, name: 'Аня', access: 'ratings', status: 'watching', progress: 3, rating: 9 },
      { link_id: 2, name: 'Боря', access: 'list', status: 'planned', progress: 0 },
    ] } });
    await mount(<TitleFriends titleId={7} />);
    expect(await screen.findByRole('heading', { name: 'У друзей (2)' })).toBeInTheDocument();
    const anya = screen.getByText('Аня').closest('li')!;
    expect(within(anya).getByText('Смотрю')).toBeInTheDocument();
    expect(within(anya).getByLabelText('Оценка друга: 9')).toBeInTheDocument();
    expect(within(screen.getByText('Боря').closest('li')!).queryByLabelText(/Оценка друга/)).toBeNull();
  });

  it('у манги — главы, тома и «Читаю»', async () => {
    stub({ 'GET /v1/me/friends/by-title/7': { items: [{ link_id: 1, name: 'Аня', access: 'list', status: 'watching', progress: 386, progress_volumes: 42 }] } });
    await mount(<TitleFriends titleId={7} />);
    expect(await screen.findByText('Читаю')).toBeInTheDocument();
    expect(screen.getByText('386 глав · 42 тома')).toBeInTheDocument();
  });

  it('без друзей с этим тайтлом ничего не рисует', async () => {
    const calls = stub({ 'GET /v1/me/friends/by-title/7': { items: [] } });
    await mount(<TitleFriends titleId={7} />);
    await vi.waitFor(() => expect(calls).toHaveLength(1));
    await new Promise((resolve) => setTimeout(resolve, 30));
    expect(screen.queryByRole('heading')).toBeNull();
  });
});

describe('дневник друга', () => {
  it('переключается на мангу: свои записи, счётчики и слова', async () => {
    const page = (name: string, extra: object, watching: number) => ({
      access: 'list', next_cursor: null, counts: { planned: 0, watching, completed: 0, on_hold: 0, dropped: 0 },
      items: [{ title: { id: 7, name, kind: 'tv', sources: [] }, status: 'watching', updated_at: '2026-01-01T00:00:00Z', ...extra }],
    });
    const calls = stub({
      'GET /v1/me/friends/5': friend,
      'GET /v1/catalog/sources': { manga: true, default_source: 'shikimori', sources: [] },
      'GET /v1/me/friends/5/diary': page('Аниме два', { progress: 2 }, 1),
      'GET /v1/me/friends/5/diary?media=manga': page('Берсерк', { progress: 386, progress_volumes: 0 }, 3),
    });
    await mount(<><MediaSwitch /><FriendDiary linkId={5} /></>);
    expect(await screen.findByRole('button', { name: 'Аниме два' })).toBeInTheDocument();
    expect(screen.getByText('2 серии')).toBeInTheDocument();
    await userEvent.click(await screen.findByRole('radio', { name: 'Манга' }));
    expect(await screen.findByRole('button', { name: 'Берсерк' })).toBeInTheDocument();
    expect(screen.getByText('386 глав')).toBeInTheDocument();
    expect(screen.getByRole('radio', { name: 'Читаю · 3' })).toBeInTheDocument();
    expect(calls.at(-1)?.query.get('media')).toBe('manga');
  });
});

describe('посоветовать другу', () => {
  it('друзья загружаются по нажатию, отправленное видно на кнопке', async () => {
    const calls = stub({ ...base, 'POST /v1/me/friends/5/shares': { share_id: 1, created: true } });
    await mount(<ShareTitle titleId={7} />);
    expect(calls).toHaveLength(0);
    await userEvent.click(screen.getByRole('button', { name: 'Посоветовать другу' }));
    await userEvent.click(await screen.findByRole('button', { name: 'Посоветовать: Аня' }));
    expect(await screen.findByRole('button', { name: 'Отправлено: Аня' })).toBeDisabled();
    expect(calls.find((c) => c.method === 'POST')?.body).toEqual({ title_id: 7 });
  });

  it('без друзей ведёт к приглашению, отказ API объясняется словами', async () => {
    stub({ ...base, 'GET /v1/me/friends': { items: [], used: 0, limit: 10 } });
    const { unmount } = await mount(<ShareTitle titleId={7} />);
    await userEvent.click(screen.getByRole('button', { name: 'Посоветовать другу' }));
    expect(await screen.findByRole('link', { name: 'Пригласить друга' })).toHaveAttribute('href', '/friends');
    unmount();
    stub(base); // отправка отвечает 404
    await mount(<ShareTitle titleId={7} />);
    await userEvent.click(screen.getByRole('button', { name: 'Посоветовать другу' }));
    await userEvent.click(await screen.findByRole('button', { name: 'Посоветовать: Аня' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('Не получилось');
  });

  it('присланное берут в дневник или убирают', async () => {
    const share = (id: number, name: string) => ({ id, from_name: 'Аня', created_at: '2026-01-01T00:00:00Z', title: { id, name, kind: 'manga', sources: [], manga: {} } });
    const calls = stub({ ...base, 'GET /v1/me/friends/shares': [share(3, 'Берсерк'), share(4, 'Бродяга')], 'POST /v1/me/friends/shares/3/accept': { title_id: 3, added: true }, 'POST /v1/me/friends/shares/4/decline': {} });
    await mount(<FriendsScreen />);
    expect(await screen.findByRole('heading', { name: 'Вам советуют' })).toBeInTheDocument();
    expect(screen.getAllByText(/^Аня · /)).toHaveLength(2);
    const loaded = () => calls.filter((c) => c.method === 'GET' && c.path === '/v1/me/friends/shares').length;
    await userEvent.click(screen.getByRole('button', { name: 'Добавить в дневник: Берсерк' }));
    await vi.waitFor(() => expect(loaded()).toBe(2));
    await userEvent.click(screen.getByRole('button', { name: 'Убрать рекомендацию: Бродяга' }));
    await vi.waitFor(() => expect(loaded()).toBe(3));
    expect(calls.filter((c) => c.method === 'POST').map((c) => c.path)).toEqual(['/v1/me/friends/shares/3/accept', '/v1/me/friends/shares/4/decline']);
  });
});

describe('экран друзей', () => {
  it('карточка ведёт в дневник друга и показывает, что он смотрит и когда был активен', async () => {
    const today = new Date();
    stub({ ...base, 'GET /v1/me/friends/now': { items: [{ link_id: 5, last_active: today.toISOString(), watching: [{ title: anime(7, 'Фрирен', 28), progress: 14 }] }] } });
    await mount(<FriendsScreen />);
    expect(await screen.findByRole('link', { name: 'Аня' })).toHaveAttribute('href', '/friends/5');
    expect(screen.getByText('1 из 10')).toBeInTheDocument();
    const covers = await screen.findByRole('list', { name: 'Смотрит сейчас: Аня' });
    expect(within(covers).getByText('Фрирен')).toBeInTheDocument();
    expect(within(covers).getByRole('progressbar')).toBeInTheDocument();
    expect(screen.getByText(/^сегодня в \d\d:\d\d$/)).toBeInTheDocument();
  });

  it('закрытый дневник: карточка есть, а времени и обложек нет', async () => {
    stub({ ...base, 'GET /v1/me/friends': { items: [{ ...friend, they_show: 'none' }], used: 1, limit: 10 } });
    await mount(<FriendsScreen />);
    expect(await screen.findByText('Дневник пока закрыт.')).toBeInTheDocument();
    expect(screen.getByText(/^в друзьях: январь 2026/)).toBeInTheDocument();
  });

  it('лента: дни, слова события, «+» берёт тайтл в планы, а то, что уже в дневнике, отмечено', async () => {
    const event = (id: number, name: string, kind: string, data: object) => ({ kind, data, at: new Date().toISOString(), title: anime(id, name, 12) });
    const feed = { next_cursor: null, items: [
      { link_id: 5, name: 'Аня', in_diary: false, event: event(7, 'Фрирен', 'progress', { to: 19 }) },
      { link_id: 6, name: 'Боря', in_diary: true, event: event(8, 'Монстр', 'rating', { to: 10 }) },
    ] };
    const calls = stub({ ...base, 'GET /v1/me/friends/feed': feed, 'POST /v1/me/diary/entries': { created: true, entry: {} } });
    await mount(<FriendsScreen />);
    expect(await screen.findByText('сегодня')).toBeInTheDocument();
    expect(screen.getByText('19 серий')).toBeInTheDocument();
    expect(screen.getByText('оценка 10')).toBeInTheDocument();
    expect(screen.getByRole('img', { name: 'Уже в дневнике: Монстр' })).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'В планы: Фрирен' }));
    expect(await screen.findByRole('img', { name: 'Уже в дневнике: Фрирен' })).toBeInTheDocument();
    expect(calls.find((c) => c.method === 'POST')?.body).toEqual({ status: 'planned', title_id: 7 });
  });

  it('без друзей зовёт пригласить; «У меня есть код» открывает шторку сразу на вводе кода', async () => {
    stub({ ...base, 'GET /v1/me/friends': { items: [], used: 0, limit: 10 } });
    await mount(<FriendsScreen />);
    expect(await screen.findByText('Смотреть вместе интереснее')).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'У меня есть код' }));
    expect(await screen.findByLabelText('Код или ссылка от друга')).toBeInTheDocument();
  });

  it('«Как меня видят»: уровень на кнопке, смена уровня уходит в API и не трогает ленту', async () => {
    const calls = stub({ ...base, 'PUT /v1/me/friends/settings': { accept_shares: true, default_level: 'history', alias: null } });
    await mount(<FriendsScreen />);
    await userEvent.click(await screen.findByRole('button', { name: 'Вы показываете: список' }));
    const loads = (path: string) => calls.filter((c) => c.method === 'GET' && c.path === path).length;
    const level = await screen.findByRole('radio', { name: 'Всё, включая ленту' });
    const [before, settings] = [loads('/v1/me/friends/feed'), loads('/v1/me/friends/settings')];
    await userEvent.click(level);
    await vi.waitFor(() => expect(loads('/v1/me/friends/settings')).toBeGreaterThan(settings));
    expect(calls.find((c) => c.method === 'PUT')?.body).toEqual({ default_level: 'history', accept_shares: true });
    expect(loads('/v1/me/friends/feed')).toBe(before);
  });

  it('уровень для одного друга меняется в меню на его карточке', async () => {
    const calls = stub({ ...base, 'PUT /v1/me/friends/5/prefs': friend });
    await mount(<FriendsScreen />);
    await userEvent.click(await screen.findByRole('button', { name: 'Настройки друга: Аня' }));
    expect(await screen.findByRole('radio', { name: 'Как всем: список' })).toBeChecked();
    expect(screen.getByText('Вам открыто: список и оценки')).toBeInTheDocument();
    await userEvent.click(screen.getByRole('radio', { name: 'Ничего' }));
    await vi.waitFor(() => expect(calls.find((c) => c.method === 'PUT')?.body).toEqual({ level: 'none' }));
  });

  it('приглашение по коду: сначала видно, кто зовёт, затем осознанное принятие; ссылка с кодом очищается', async () => {
    const calls = stub({
      ...base,
      'POST /v1/me/friends/invites/preview': { inviter_name: 'Вера' },
      'POST /v1/me/friends/invites/accept': { link_id: 9, created: true },
    });
    await mount(<FriendsScreen />);
    const user = userEvent.setup();
    await user.click(await screen.findByRole('button', { name: 'Пригласить друга' }));
    await user.click(await screen.findByRole('radio', { name: 'Мне прислали' }));
    await user.type(await screen.findByLabelText('Код или ссылка от друга'), 'https://t.me/diary_bot?start=inv_abc123');
    await user.click(screen.getByRole('button', { name: 'Проверить' }));
    expect(await screen.findByText('Вас приглашает Вера.')).toBeInTheDocument();
    expect(calls.find((c) => c.path.endsWith('/preview'))?.body).toEqual({ code: 'abc123' });
    expect(calls.some((c) => c.path.endsWith('/accept'))).toBe(false);
    await user.click(screen.getByRole('button', { name: 'Добавить в друзья' }));
    expect(await screen.findByText('Готово: вы друзья.')).toBeInTheDocument();
    expect(calls.find((c) => c.path.endsWith('/accept'))?.body).toEqual({ code: 'abc123' });
  });

  it('приглашение из ссылки в миниапп: сразу видно, кто зовёт, но друга добавляет только нажатие', async () => {
    const calls = stub({
      ...base,
      'POST /v1/auth/telegram/miniapp': {},
      'POST /v1/me/friends/invites/preview': { inviter_name: 'Вера' },
    });
    vi.stubGlobal('TelegramWebviewProxy', { postEvent: () => {} });
    window.history.replaceState(null, '', `/#tgWebAppData=${encodeURIComponent('start_param=friends_invite_inv-abcdefgh234567ab')}`);
    await startInTelegram();
    await mount(<FriendsScreen />);
    expect(await screen.findByText('Вас приглашает Вера.')).toBeInTheDocument();
    expect(calls.find((c) => c.path.endsWith('/preview'))?.body).toEqual({ code: 'abcdefgh234567ab' });
    expect(calls.some((c) => c.path.endsWith('/accept'))).toBe(false);
  });

  it('удаление из друзей требует подтверждения', async () => {
    const calls = stub({ ...base, 'DELETE /v1/me/friends/5': {} });
    await mount(<FriendsScreen />);
    const user = userEvent.setup();
    await user.click(await screen.findByRole('button', { name: 'Настройки друга: Аня' }));
    await user.click(await screen.findByRole('button', { name: 'Убрать из друзей' }));
    expect(calls.some((c) => c.method === 'DELETE')).toBe(false);
    await user.click(screen.getByRole('button', { name: 'Да' }));
    await vi.waitFor(() => expect(calls.some((c) => c.method === 'DELETE' && c.path === '/v1/me/friends/5')).toBe(true));
  });
});
