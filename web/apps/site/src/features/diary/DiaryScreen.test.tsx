import { commonResources, createI18n } from '@anime-hub/i18n';
import { UiProvider } from '@anime-hub/ui';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { I18nextProvider } from 'react-i18next';
import { MemoryRouter, useLocation } from 'react-router';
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
function fakeApi(opts: { pages?: unknown[]; view?: object; grouped?: boolean; watching?: unknown } = {}) {
  const calls: Call[] = [];
  const pages = opts.pages ?? [{ items: [{ entry: entry(1, 'Бездомный бог', 3, 12) }, { franchise: { id: 5, name: 'Монстр', entries_count: 4, completed_count: 1, updated_at: '2026-01-01T00:00:00Z' } }], next_cursor: null }];
  let view: object = opts.view ?? { status: null, sort: 'recent', genre_id: null };
  let settings: object = { group_franchises: opts.grouped ?? true, main_story_only: false, list_public: false, notify_new_episodes: true, preferred_source: null, updated_at: '2026-01-01T00:00:00Z' };
  const watching = opts.watching === undefined ? entry(1, 'Бездомный бог', 3, 12) : opts.watching;
  const fetchImpl = async (input: RequestInfo | URL) => {
    const req = input as Request;
    const url = new URL(req.url);
    const call: Call = { method: req.method, path: url.pathname.replace('/api', ''), query: url.searchParams, body: req.method === 'GET' ? null : await req.clone().json().catch(() => null) };
    calls.push(call);
    const ok = (body: unknown) => new Response(JSON.stringify(body), { status: 200, headers: { 'content-type': 'application/json' } });
    switch (`${req.method} ${call.path}`) {
      case 'GET /v1/me': return ok({ user_id: 1, timezone: 'UTC' });
      case 'GET /v1/me/schedule': return ok({ approximate: false, days: [], from: call.query.get('from'), to: call.query.get('to'), timezone: 'UTC' });
      case 'GET /v1/me/entitlements': return ok({ features: [], plan: { code: 'free', name: 'Free' } });
      case 'GET /v1/me/diary/list-view': return ok(view);
      case 'PUT /v1/me/diary/list-view': view = call.body as object; return ok(view);
      case 'GET /v1/me/diary/summary':
        return ok({ counts: zero, total: 9, grouped: { ...zero, watching: 4, completed: 2 }, grouped_total: 6, used: 9, limit: 50, remaining: 41 });
      case 'GET /v1/me/diary/franchises': return ok({ items: [{ id: 5, name: 'Монстр', entries_count: 4, matching_count: 1 }, { id: 6, name: 'Фрирен', entries_count: 2, matching_count: 0 }] });
      case 'GET /v1/me/diary/franchises/5': return ok({ id: 5, name: 'Монстр', titles: [], entries: [entry(11, 'Монстр: сезон 1', 5, 12), entry(12, 'Монстр: сезон 2', 0, 12, 'planned')], titles_total: 2, main_only: false, approximate: false, hidden: 0 });
      case 'GET /v1/me/diary/facets': return ok({ total: 6, genres: [{ id: 3, name: 'Комедия', count: 2 }] });
      case 'GET /v1/me/diary/settings': return ok(settings);
      case 'PUT /v1/me/diary/settings': {
        // как у API: `additionalProperties: false`, `list_public` и `notify_new_episodes` обязательны
        const allowed = ['group_franchises', 'main_story_only', 'list_public', 'notify_new_episodes', 'preferred_source'];
        const body = call.body as Record<string, unknown>;
        if (Object.keys(body).some((k) => !allowed.includes(k)) || typeof body.list_public !== 'boolean' || typeof body.notify_new_episodes !== 'boolean') return new Response('{}', { status: 400, headers: { 'content-type': 'application/problem+json' } });
        settings = { ...settings, ...body };
        return ok(settings);
      }
      case 'GET /v1/me/diary/entries':
        if (call.query.get('limit') === '1') return ok({ items: watching ? [watching] : [], next_cursor: null });
        return ok({ items: (pages[0] as { items: { entry?: unknown }[] }).items.flatMap((i) => (i.entry ? [i.entry] : [])), next_cursor: null });
      case 'GET /v1/me/diary/groups': return ok(pages[Math.min(call.query.has('cursor') ? 1 : 0, pages.length - 1)]);
      case 'PATCH /v1/me/diary/entries/1': return ok(entry(1, 'Бездомный бог', (call.body as { progress: number }).progress, 12));
      default: return new Response('{}', { status: 404, headers: { 'content-type': 'application/problem+json' } });
    }
  };
  return { calls, fetchImpl };
}

/** Показывает адрес: по нему видно, какая шторка открыта (`?title=`). */
function Where() {
  return <output aria-label="адрес">{useLocation().search}</output>;
}

async function renderScreen(api: ReturnType<typeof fakeApi>) {
  vi.stubGlobal('fetch', api.fetchImpl);
  const i18n = await createI18n({ ru: { ...commonResources.ru, site } });
  return render(
    <I18nextProvider i18n={i18n}>
      <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
        <UiProvider><MemoryRouter><DiaryScreen /><Where /></MemoryRouter></UiProvider>
      </QueryClientProvider>
    </I18nextProvider>,
  );
}

/** Кнопки шагов в списке (без блока «Продолжить», где тот же тайтл). */
async function listButtons(name: string) {
  const all = await screen.findAllByRole('button', { name });
  const slab = screen.queryByRole('region', { name: 'Продолжить' });
  return all.filter((b) => !slab?.contains(b));
}

beforeEach(() => window.history.replaceState(null, '', '/diary'));
afterEach(() => vi.unstubAllGlobals());

describe('экран дневника', () => {
  it('показывает вкладки со счётчиками API, записи и франшизы', async () => {
    await renderScreen(fakeApi());
    expect((await screen.findAllByText('Бездомный бог')).length).toBeGreaterThan(0);
    expect(screen.getAllByText('Монстр').length).toBeGreaterThan(0);
    expect(screen.getByText('завершено 1 из 4')).toBeInTheDocument();
    expect(screen.getByRole('tab', { name: /Смотрю/ })).toHaveTextContent('4');
    expect(screen.getByRole('tab', { name: /Все/ })).toHaveTextContent('6');
    expect(await screen.findByText('9 из 50')).toBeInTheDocument();
    expect(screen.getByRole('link', { name: 'Снять лимиты — Pro' })).toHaveAttribute('href', '/pro');
  });

  it('на обложках видна своя оценка, у франшизы — средняя по оценённым', async () => {
    const pages = [{ items: [{ entry: { ...entry(1, 'Бездомный бог', 3, 12), rating: 9 } }, { franchise: { id: 5, name: 'Монстр', entries_count: 4, completed_count: 1, avg_rating: 8.5, updated_at: '2026-01-01T00:00:00Z' } }, { entry: entry(2, 'Без оценки', 1, 12) }], next_cursor: null }];
    await renderScreen(fakeApi({ pages }));
    expect(await screen.findByLabelText('Ваша оценка: 9')).toHaveTextContent('★ 9');
    expect(screen.getByLabelText('Средняя оценка по франшизе: 8,5')).toHaveTextContent('★ 8,5');
    expect(screen.queryAllByLabelText(/оценка/i)).toHaveLength(2);
  });

  it('у тайтла, который посоветовал маскот, стоит его подпись', async () => {
    const pages = [{ items: [{ entry: { ...entry(1, 'Бездомный бог', 3, 12), advised_by: 'aya' } }, { entry: { ...entry(2, 'Монстр', 1, 74), advised_by: 'kai' } }, { entry: entry(3, 'Нашлось само', 1, 12) }], next_cursor: null }];
    await renderScreen(fakeApi({ pages }));
    expect(await screen.findByText('Посоветовала Ая')).toBeInTheDocument();
    expect(screen.getByText('Посоветовал Кай')).toBeInTheDocument();
    expect(screen.getAllByText(/^Посоветова/)).toHaveLength(2);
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
    await screen.findByText('Бездомный бог', { selector: 'h3, h3 *, [class*="name"]' }).catch(() => null);
    const [plus] = await listButtons('Серией больше: Бездомный бог');
    await userEvent.click(plus!);
    await vi.waitFor(() => expect(api.calls.find((c) => c.method === 'PATCH')?.body).toEqual({ progress: 4 }));
  });

  it('показывает серию сразу на карточке и в «Продолжить», при отказе API возвращает прежнюю', async () => {
    const api = fakeApi();
    const inner = api.fetchImpl;
    let reject!: () => void;
    const pending = new Promise<Response>((resolve) => {
      reject = () => resolve(new Response('{}', { status: 409, headers: { 'content-type': 'application/problem+json' } }));
    });
    api.fetchImpl = (input) => (input as Request).method === 'PATCH' ? pending : inner(input);
    await renderScreen(api);
    const [plus] = await listButtons('Серией больше: Бездомный бог');
    await userEvent.click(plus!);
    expect(await screen.findByText('4 из 12')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Отметить серию 5' })).toBeEnabled();
    expect(plus).toBeEnabled();
    reject();
    expect(await screen.findByText('3 из 12')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Отметить серию 4' })).toBeEnabled();
    expect(plus).toBeEnabled();
  });

  it('выстраивает быстрые шаги одного тайтла в очередь и обновляет список один раз', async () => {
    const api = fakeApi();
    const inner = api.fetchImpl;
    let release!: () => void;
    const wait = new Promise<void>((resolve) => { release = resolve; });
    api.fetchImpl = async (input) => {
      const response = await inner(input);
      if ((input as Request).method === 'PATCH') await wait;
      return response;
    };
    await renderScreen(api);
    const [plus] = await listButtons('Серией больше: Бездомный бог');
    const before = api.calls.length;
    await userEvent.dblClick(plus!);
    await userEvent.click(await screen.findByRole('button', { name: 'Отметить серию 6' }));
    expect(await screen.findByText('6 из 12')).toBeInTheDocument();
    const updates = () => api.calls.filter((c) => c.method === 'PATCH').map((c) => c.body);
    expect(updates()).toEqual([{ progress: 4 }]);
    release();
    const reloads = () => api.calls.slice(before).filter((c) => c.path.endsWith('/groups'));
    await vi.waitFor(() => expect(reloads()).toHaveLength(1));
    expect(updates()).toEqual([{ progress: 4 }, { progress: 5 }, { progress: 6 }]);
  });

  it('предел серий — общее число, дальше «+» заблокирован', async () => {
    const api = fakeApi({ pages: [{ items: [{ entry: entry(1, 'Бездомный бог', 12, 12) }], next_cursor: null }] });
    await renderScreen(api);
    const [plus] = await listButtons('Серией больше: Бездомный бог');
    expect(plus).toBeDisabled();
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
    expect(await screen.findByText('Здесь пока пусто')).toBeInTheDocument();
    expect(screen.getByText(/Добавьте тайтл через поиск/)).toBeInTheDocument();
  });

  it('«Продолжить»: последняя запись «Смотрю» со следующей серией', async () => {
    await renderScreen(fakeApi());
    const slab = await screen.findByRole('region', { name: 'Продолжить' });
    expect(await within(slab).findByText('Серия 4 из 12')).toBeInTheDocument();
  });

  it('без записей «Смотрю» вместо блока — подсказка', async () => {
    await renderScreen(fakeApi({ watching: null }));
    expect(await screen.findByText('Сейчас ничего не смотрите')).toBeInTheDocument();
  });

  it('выключенная группировка уходит в API и ведёт список через плоские записи', async () => {
    const api = fakeApi();
    await renderScreen(api);
    await userEvent.click(await screen.findByRole('button', { name: 'По франшизам' }));
    await vi.waitFor(() => expect(api.calls.find((c) => c.method === 'PUT' && c.path === '/v1/me/diary/settings')?.body).toMatchObject({ group_franchises: false, list_public: false, notify_new_episodes: true }));
    await vi.waitFor(() => expect(api.calls.some((c) => c.path === '/v1/me/diary/entries' && c.query.get('limit') === '20')).toBe(true));
    expect(screen.queryByRole('button', { name: 'Монстр' })).toBeNull();
  });

  it('вид «Список» запоминается на устройстве', async () => {
    await renderScreen(fakeApi());
    await userEvent.click(await screen.findByRole('radio', { name: 'Список' }));
    expect(window.localStorage.getItem('diary-mode')).toBe('list');
  });

  it('в режиме «Список» оценка записи и средняя по франшизе стоят рядом с названием', async () => {
    window.localStorage.setItem('diary-mode', 'list');
    const pages = [{ items: [{ entry: { ...entry(1, 'Бездомный бог', 3, 12), rating: 9 } }, { franchise: { id: 5, name: 'Монстр', entries_count: 4, completed_count: 1, avg_rating: 8.5, updated_at: '2026-01-01T00:00:00Z' } }], next_cursor: null }];
    await renderScreen(fakeApi({ pages }));
    expect(await screen.findByLabelText('Ваша оценка: 9')).toHaveTextContent('★ 9');
    expect(screen.getByLabelText('Средняя оценка по франшизе: 8,5')).toBeInTheDocument();
    window.localStorage.removeItem('diary-mode');
  });

  it('жанр из фасетов; выбор сохраняется целиком', async () => {
    const api = fakeApi();
    await renderScreen(api);
    await userEvent.click(await screen.findByRole('combobox', { name: 'Жанр' }));
    await userEvent.click(await screen.findByRole('option', { name: 'Комедия (2)' }));
    await vi.waitFor(() => expect(api.calls.find((c) => c.method === 'PUT')?.body).toMatchObject({ genre_id: 3, sort: 'recent', status: null }));
  });

  it('«С уведомлениями»: фильтр сохраняется в виде списка и уходит параметром в запросы списка', async () => {
    const api = fakeApi();
    await renderScreen(api);
    const chip = await screen.findByRole('button', { name: 'С уведомлениями' });
    expect(chip).toHaveAttribute('aria-pressed', 'false');
    expect(api.calls.filter((c) => c.path === '/v1/me/diary/groups').every((c) => !c.query.has('tracked'))).toBe(true);
    await userEvent.click(chip);
    await vi.waitFor(() => expect(api.calls.find((c) => c.method === 'PUT' && c.path === '/v1/me/diary/list-view')?.body).toMatchObject({ tracked: true, sort: 'recent', status: null }));
    await vi.waitFor(() => expect(api.calls.some((c) => c.path === '/v1/me/diary/groups' && c.query.get('tracked') === 'true')).toBe(true));
    expect(await screen.findByRole('button', { name: 'С уведомлениями', pressed: true })).toBeInTheDocument();
  });

  it('франшиза: нажатие отмечает её и раскрывает под ней слайдер тайтлов, повторное сворачивает', async () => {
    const api = fakeApi();
    await renderScreen(api);
    const card = await screen.findByRole('button', { name: 'Монстр' });
    expect(card).toHaveAttribute('aria-expanded', 'false');
    expect(screen.queryByRole('button', { name: /Фрирен \d/ })).toBeNull(); // ряда чипов больше нет
    await userEvent.click(card);
    const strip = await screen.findByRole('region', { name: 'Тайтлы франшизы Монстр' });
    expect(card).toHaveAttribute('aria-expanded', 'true');
    expect(within(strip).getByRole('group', { name: 'Тайтлы франшизы' })).toBeInTheDocument();
    expect(within(strip).getByText('Монстр: сезон 1')).toBeInTheDocument();
    expect(within(strip).getByText('Монстр: сезон 2')).toBeInTheDocument();
    expect(api.calls.some((c) => c.path === '/v1/me/diary/franchises/5')).toBe(true);
    await userEvent.click(card);
    await vi.waitFor(() => expect(screen.queryByRole('region', { name: 'Тайтлы франшизы Монстр' })).toBeNull());
    expect(card).toHaveAttribute('aria-expanded', 'false');
  });

  it('блок «Продолжить» целиком открывает тайтл, а кнопки серии работают отдельно', async () => {
    const api = fakeApi();
    await renderScreen(api);
    await userEvent.click(await screen.findByRole('button', { name: 'Открыть тайтл: Бездомный бог' }));
    expect(screen.getByLabelText('адрес')).toHaveTextContent('?title=1');
    await userEvent.click(screen.getByRole('button', { name: 'Отметить серию 4' }));
    await vi.waitFor(() => expect(api.calls.find((c) => c.method === 'PATCH')?.body).toEqual({ progress: 4 }));
  });

  it('«Отметить серию» перезапрашивает только зависимое от записей, а не весь дневник', async () => {
    const api = fakeApi();
    await renderScreen(api);
    const mark = await screen.findByRole('button', { name: 'Отметить серию 4' });
    await vi.waitFor(() => expect(api.calls.some((c) => c.path === '/v1/me/diary/groups')).toBe(true));
    const before = api.calls.length;
    await userEvent.click(mark);
    await vi.waitFor(() => expect(api.calls.some((c) => c.method === 'PATCH')).toBe(true));
    await vi.waitFor(() => expect(api.calls.slice(before).some((c) => c.path === '/v1/me/diary/groups')).toBe(true));
    const after = api.calls.slice(before).filter((c) => c.method === 'GET').map((c) => c.path);
    expect(after).not.toContain('/v1/me/diary/settings');
    expect(after).not.toContain('/v1/me/diary/list-view');
    expect(after).not.toContain('/v1/me/diary/facets'); // жанры не меняются от серии без смены статуса
  });

  it('сбой фонового обновления списка не стирает уже показанный список', async () => {
    const api = fakeApi();
    let broken = false;
    let failures = 0;
    const inner = api.fetchImpl;
    api.fetchImpl = async (input: RequestInfo | URL) => {
      if (broken && new URL((input as Request).url).pathname.endsWith('/v1/me/diary/groups')) {
        failures += 1;
        return new Response('{}', { status: 500, headers: { 'content-type': 'application/problem+json' } });
      }
      return inner(input);
    };
    await renderScreen(api);
    expect((await screen.findAllByText('Бездомный бог')).length).toBeGreaterThan(0);
    broken = true;
    await userEvent.click(await screen.findByRole('button', { name: 'Отметить серию 4' }));
    await vi.waitFor(() => expect(failures).toBeGreaterThan(0));
    await new Promise((r) => setTimeout(r, 50));
    expect(screen.queryByText('Не удалось загрузить дневник. Обновите страницу.')).toBeNull();
    expect(screen.getAllByText('Бездомный бог').length).toBeGreaterThan(0);
  });
});
