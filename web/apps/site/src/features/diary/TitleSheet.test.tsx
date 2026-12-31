import { commonResources, createI18n } from '@anime-hub/i18n';
import { UiProvider } from '@anime-hub/ui';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { fireEvent, render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { I18nextProvider } from 'react-i18next';
import { MemoryRouter } from 'react-router';
import { afterEach, describe, expect, it, vi } from 'vitest';
import site from '../../../locales/ru/site.json';
import { useContinue } from './hooks';
import { TitleSheetHost } from './TitleSheetHost';

const title = { id: 1, name: 'Данданн', name_orig: 'Dandadan', release_status: 'ongoing', episodes_aired: 9, episodes_total: 12, kind: 'tv', year: 2024, franchise_id: 7, sources: [{ code: 'shikimori', name: 'Shikimori' }, { code: 'kitsu', name: 'Kitsu' }] };
const entry = { title, status: 'watching', progress: 6, rating: null, updated_at: '2026-01-01T00:00:00Z', completed_now: false };
const franchise = {
  approximate: false, entries: [entry], hidden: 0, id: 7, main_only: false, name: 'Данданн', titles_total: 2,
  titles: [{ id: 1, name: 'Данданн', kind: 'tv', year: 2024, status: 'watching', progress: 6 }, { id: 2, name: 'Данданн: фильм', kind: 'movie', year: 2026 }],
};

interface Call { method: string; path: string; body: unknown }

/** Ссылка «где смотрю» у записи 1: состояние фальшивого API (задаётся и читается тестами). */
const link: { current: null | { url: string; host: string; status: string; updated_at: string }; reject: number | null } = { current: null, reject: null };

function fakeApi(detail?: Promise<Response>, player = false, note?: string) {
  const calls: Call[] = [];
  vi.stubGlobal('fetch', async (input: RequestInfo | URL) => {
    const req = input as Request;
    const path = new URL(req.url).pathname.replace('/api', '');
    calls.push({ method: req.method, path, body: req.method === 'GET' ? null : await req.clone().json().catch(() => null) });
    const ok = (body: unknown) => new Response(JSON.stringify(body), { status: 200, headers: { 'content-type': 'application/json' } });
    switch (`${req.method} ${path}`) {
      case 'GET /v1/me/diary/links': return ok({ items: [], players: player ? [{ title_id: 1, season: 1, iframe_url: 'https://player.example/series/1' }] : [] });
      case 'GET /v1/me': return ok({ user_id: 1, timezone: 'UTC' });
      case 'GET /v1/me/diary/entries': return ok({ items: [entry] });
      case 'GET /v1/me/diary/entries/1': return detail ?? ok({ ...entry, note });
      case 'GET /v1/me/diary/franchises/7': return ok(franchise);
      case 'GET /v1/catalog/sources': return ok({ default_source: 'shikimori', sources: [{ code: 'shikimori', name: 'Shikimori' }, { code: 'anilibria', name: 'AniLiberty' }, { code: 'annict', name: 'Annict' }, { code: 'kitsu', name: 'Kitsu' }] });
      case 'GET /v1/catalog/titles/5': return ok({ dub_subscribed: false, dub_subscription_available: false, tags: [{ key: 'isekai', ru: 'Исекай', level: null }], levels: [{ key: 'darkness', ru: 'Мрачность', level: 3 }, { key: 'comedy', ru: 'Юмор', level: 1 }], title: { id: 5, score: 8.4, name: 'Новинка', name_orig: 'Shinkou', genres: ['Экшен', 'Комедия'], description: 'Короткое описание.', franchise_id: 7, episodes_aired: 0, episodes_total: 12, kind: 'tv', year: 2026, links: [], release_status: 'anons', upcoming: [{ episode: 1, at: '2026-12-13T14:30:00Z', estimated: false }, { episode: 2, at: '2026-12-20T14:30:00Z', estimated: true }], sources: [{ code: 'shikimori', name: 'Shikimori' }, { code: 'kitsu', name: 'Kitsu' }] } });
      case 'PATCH /v1/me/diary/entries/1': return ok(entry);
      case 'GET /v1/me/diary/entries/2': return new Response('{}', { status: 404, headers: { 'content-type': 'application/problem+json' } });
      case 'GET /v1/catalog/titles/2': return ok({ dub_subscribed: false, dub_subscription_available: false, tags: [], levels: [], title: { id: 2, name: 'Данданн: фильм', name_orig: 'Dandadan Movie', genres: [], episodes_aired: 1, episodes_total: 1, kind: 'movie', year: 2026, links: [], release_status: 'anons', sources: [] } });
      case 'PUT /v1/me/diary/titles/1/source': return ok({ title_id: 1, source: (calls.at(-1)!.body as { source: string | null }).source, has_data: true, franchise: { id: 7, titles: 1 } });
      case 'PUT /v1/me/diary/titles/5/source': return ok({ title_id: 5, source: 'kitsu', has_data: true, franchise: null });
      case 'PUT /v1/me/diary/franchises/7/source': return ok({ updated: 2, missing: 0 });
      case 'GET /v1/me/diary/entries/1/link':
        return link.current ? ok(link.current) : new Response('{}', { status: 404, headers: { 'content-type': 'application/problem+json' } });
      case 'PUT /v1/me/diary/entries/1/link': {
        const url = (calls.at(-1)!.body as { url: string }).url;
        if (link.reject === 400 || link.reject === 409) return new Response(JSON.stringify({ type: 'x', title: 'x', status: link.reject, code: 'invalid', detail: 'x' }), { status: link.reject, headers: { 'content-type': 'application/problem+json' } });
        link.current = { url: url.startsWith('http') ? url : `https://${url}`, host: new URL(url.startsWith('http') ? url : `https://${url}`).host, status: 'pending', updated_at: '2026-01-01T00:00:00Z' };
        return ok(link.current);
      }
      case 'DELETE /v1/me/diary/entries/1/link': link.current = null; return new Response(null, { status: 204 });
      case 'DELETE /v1/me/diary/entries/1': return new Response(null, { status: 204 });
      case 'POST /v1/me/diary/entries': return ok(entry);
      case 'POST /v1/me/diary/franchises/7/add-all': return ok({ added: 1, existing: 1, limit_reached: false, skipped: 0, source: 'shikimori' });
      default: return new Response('{}', { status: 404, headers: { 'content-type': 'application/problem+json' } });
    }
  });
  return calls;
}

function ActiveContinue() {
  useContinue();
  return null;
}

async function renderAt(url: string, withContinue = false) {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  if (withContinue) client.setQueryData(['diary', 'continue'], entry);
  const i18n = await createI18n({ ru: { ...commonResources.ru, site } });
  return render(
    <I18nextProvider i18n={i18n}>
      <QueryClientProvider client={client}>
        <UiProvider><MemoryRouter initialEntries={[url]}>{withContinue && <ActiveContinue />}<TitleSheetHost /></MemoryRouter></UiProvider>
      </QueryClientProvider>
    </I18nextProvider>,
  );
}

afterEach(() => { vi.unstubAllGlobals(); link.current = null; link.reject = null; });

describe('шторка карточки тайтла', () => {
  it('открывает только iframe провайдера и сохраняет его при переключении кинотеатра', async () => {
    fakeApi(undefined, true);
    await renderAt('/?title=1');
    const name = 'Смотреть Данданн в Vibix';
    const button = await screen.findByRole('button', { name }, { timeout: 5000 });
    expect(screen.queryByTitle(name)).toBeNull();
    await userEvent.click(button);
    const frame = screen.getByTitle(name);
    expect(frame).toHaveAttribute('src', 'https://player.example/series/1');
    await userEvent.click(screen.getByRole('button', { name: 'Кинотеатр' }));
    expect(screen.getByRole('dialog', { name }).className).toMatch(/viewport/);
    expect(screen.getByTitle(name)).toBe(frame);
    await userEvent.click(screen.getByRole('button', { name: 'Закрыть плеер' }));
    expect(screen.queryByTitle(name)).toBeNull();
  });

  it('показывает открытую запись до ответа API, затем заменяет её актуальной', async () => {
    let finish!: (response: Response) => void;
    const calls = fakeApi(new Promise<Response>((resolve) => { finish = resolve; }));
    await renderAt('/?title=1', true);
    const dialog = await screen.findByRole('dialog', { name: 'Данданн' });
    expect(await within(dialog).findByText('6 / 12')).toBeInTheDocument();
    finish(Response.json({ ...entry, progress: 8 }));
    expect(await within(dialog).findByText('8 / 12')).toBeInTheDocument();
    expect(calls.filter((c) => c.path === '/v1/me/diary/entries/1')).toHaveLength(1);
  });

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

  it('перешли к другому тайтлу внутри шторки: стрелка возвращает к прежнему', async () => {
    fakeApi();
    await renderAt('/?title=1');
    const dialog = await screen.findByRole('dialog', { name: 'Данданн' });
    expect(within(dialog).queryByRole('button', { name: 'Назад' })).toBeNull();
    await userEvent.click(await within(dialog).findByRole('button', { name: 'Следующий тайтл франшизы: Данданн: фильм' }));
    await userEvent.click(await screen.findByRole('button', { name: 'Назад' }));
    expect(await screen.findByRole('dialog', { name: 'Данданн' })).toBeInTheDocument();
    expect(await screen.findByText('6 / 12')).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Назад' })).toBeNull();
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

  it('заметка доступна без микрофона и отправляется только по кнопке сохранения', async () => {
    const calls = fakeApi();
    await renderAt('/?title=1');
    const add = () => screen.findByRole('button', { name: 'Добавить заметку' });
    const field = () => screen.getByRole('textbox', { name: 'Личная заметка' });
    const save = () => screen.getByRole('button', { name: 'Сохранить заметку' });
    await userEvent.click(await add());
    expect(screen.queryByRole('button', { name: 'Продиктовать заметку' })).toBeNull();
    fireEvent.change(field(), { target: { value: '★'.repeat(1001) } });
    expect(save()).toBeDisabled();
    await userEvent.click(screen.getByRole('button', { name: 'Отмена' }));
    expect(calls.some((c) => c.method === 'PATCH' || c.path === '/v1/me/speech')).toBe(false);
    await userEvent.click(await add());
    const text = '🌸'.repeat(1000);
    fireEvent.change(field(), { target: { value: text } });
    await userEvent.click(save());
    await vi.waitFor(() => expect(calls.filter((c) => c.method === 'PATCH').map((c) => c.body)).toEqual([{ note: text }]));
  });

  it('очищает личную заметку явным действием с note=null', async () => {
    const calls = fakeApi(undefined, false, 'Старый текст');
    await renderAt('/?title=1');
    await userEvent.click(await screen.findByRole('button', { name: 'Изменить заметку' }));
    await userEvent.clear(screen.getByRole('textbox', { name: 'Личная заметка' }));
    await userEvent.click(screen.getByRole('button', { name: 'Удалить заметку' }));
    await vi.waitFor(() => expect(calls.find((c) => c.method === 'PATCH')?.body).toEqual({ note: null }));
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
    await userEvent.click(within(dialog).getByRole('button', { name: 'Добавить всю франшизу (1)' }));
    await vi.waitFor(() => expect(calls.some((c) => c.path === '/v1/me/diary/franchises/7/add-all')).toBe(true));
  });

  it('тайтл вне дневника: карточка каталога и «В дневник»', async () => {
    const calls = fakeApi();
    await renderAt('/?title=5');
    const dialog = await screen.findByRole('dialog');
    expect(await within(dialog).findByText('Короткое описание.')).toBeInTheDocument();
    expect(within(dialog).getByText('Экшен · Комедия')).toBeInTheDocument();
    // факты: плитки, наши теги и уровни с пометкой, что это наша разметка
    expect(within(dialog).getByText('8,4')).toBeInTheDocument();
    expect(within(dialog).getByText('Исекай')).toBeInTheDocument();
    const levels = within(dialog).getByRole('list', { name: 'Уровни' });
    expect(levels).toHaveTextContent('Мрачность');
    expect(levels).toHaveTextContent('3 из 3');
    expect(within(dialog).getByText(/По нашей разметке тегов/)).toBeInTheDocument();
    await userEvent.click(within(dialog).getByRole('button', { name: 'В дневник' }));
    await vi.waitFor(() => expect(calls.find((c) => c.method === 'POST')?.body).toMatchObject({ title_id: 5, status: 'planned' }));
  });

  it('у неразмеченного тайтла блоков тегов и уровней нет', async () => {
    fakeApi();
    await renderAt('/?title=2');
    const dialog = await screen.findByRole('dialog');
    expect(await within(dialog).findByText('Данданн: фильм')).toBeInTheDocument();
    expect(within(dialog).queryByRole('list', { name: 'Уровни' })).toBeNull();
    expect(within(dialog).queryByText(/По нашей разметке/)).toBeNull();
  });

  it('в шторке расписание выходов: ближайшая серия по данным источника, следующие помечены прогнозом', async () => {
    fakeApi();
    await renderAt('/?title=5');
    const dialog = await screen.findByRole('dialog');
    expect(await within(dialog).findByText('Серия 1')).toBeInTheDocument();
    expect(within(dialog).getByText('Серия 2')).toBeInTheDocument();
    expect(within(dialog).getByText('прогноз')).toBeInTheDocument();
    expect(within(dialog).getByText(/Ближайшая серия — по данным Shikimori/)).toBeInTheDocument();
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
    // быстрый выбор раскрывается по нажатию на «N / M»
    await userEvent.click(await within(dialog).findByRole('button', { name: /: выбрать серию$/ }));
    await userEvent.click(within(dialog).getByRole('button', { name: 'Серия 9: Данданн' }));
    await userEvent.click(within(dialog).getByRole('button', { name: 'С нуля' }));
    // вышло 9 из 12: невышедшие серии не нажимаются, «все» — это все вышедшие
    expect(within(dialog).getByRole('button', { name: 'Серия 10: Данданн (ещё не вышла)' })).toBeDisabled();
    await userEvent.click(within(dialog).getByRole('button', { name: 'Все вышедшие' }));
    await vi.waitFor(() => expect(calls.filter((c) => c.method === 'PATCH').map((c) => c.body)).toEqual([{ progress: 9 }, { progress: 0 }, { progress: 9 }]));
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

  it('ссылка «где смотрю»: добавить — уходит в API, показывается «Смотреть» с проверкой сайта; изменить и удалить', async () => {
    const calls = fakeApi();
    await renderAt('/?title=1');
    const dialog = await screen.findByRole('dialog');
    await userEvent.click(await within(dialog).findByRole('button', { name: 'Добавить ссылку' }));
    await userEvent.type(within(dialog).getByRole('textbox', { name: 'Ссылка на сайт или страницу' }), 'anime.example.com/dandadan');
    await userEvent.click(within(dialog).getByRole('button', { name: 'Сохранить' }));
    await vi.waitFor(() => expect(calls.find((c) => c.method === 'PUT' && c.path.endsWith('/link'))?.body).toEqual({ url: 'anime.example.com/dandadan' }));
    const watch = await within(dialog).findByRole('link', { name: 'Смотреть: anime.example.com' });
    expect(watch).toHaveAttribute('href', 'https://anime.example.com/dandadan');
    expect(watch).toHaveAttribute('rel', 'noopener noreferrer');
    expect(within(dialog).getByText('Сайт ещё проверяют модераторы; ссылка уже работает.')).toBeInTheDocument();
    await userEvent.click(within(dialog).getByRole('button', { name: 'Удалить' }));
    expect(await within(dialog).findByRole('button', { name: 'Добавить ссылку' })).toBeInTheDocument();
    expect(calls.some((c) => c.method === 'DELETE' && c.path.endsWith('/link'))).toBe(true);
  });

  it('ссылка: неподходящий адрес и отклонённый сайт объяснены, поле остаётся', async () => {
    link.reject = 400;
    fakeApi();
    await renderAt('/?title=1');
    const dialog = await screen.findByRole('dialog');
    await userEvent.click(await within(dialog).findByRole('button', { name: 'Добавить ссылку' }));
    await userEvent.type(within(dialog).getByRole('textbox', { name: 'Ссылка на сайт или страницу' }), '127.0.0.1');
    await userEvent.click(within(dialog).getByRole('button', { name: 'Сохранить' }));
    expect(await within(dialog).findByText(/Не похоже на подходящую ссылку/)).toBeInTheDocument();
    link.reject = 409;
    await userEvent.click(within(dialog).getByRole('button', { name: 'Сохранить' }));
    expect(await within(dialog).findByText(/не прошёл проверку модераторов/)).toBeInTheDocument();
    expect(within(dialog).getByRole('textbox', { name: 'Ссылка на сайт или страницу' })).toHaveValue('127.0.0.1');
  });

  it('из шторки записи можно сразу добавить всю франшизу, не открывая состав отдельно', async () => {
    const calls = fakeApi();
    await renderAt('/?title=1');
    const dialog = await screen.findByRole('dialog');
    await userEvent.click(await within(dialog).findByRole('button', { name: 'Добавить всю франшизу (1)' }));
    await vi.waitFor(() => expect(calls.some((c) => c.path === '/v1/me/diary/franchises/7/add-all')).toBe(true));
    expect(await within(dialog).findByText(/Добавлено: 1, уже было: 1/)).toBeInTheDocument();
  });

  it('карточка тайтла вне дневника сразу показывает его франшизу и «Добавить всю франшизу»', async () => {
    const calls = fakeApi();
    await renderAt('/?title=5');
    const dialog = await screen.findByRole('dialog');
    expect(await within(dialog).findByText('Данданн: фильм')).toBeInTheDocument();
    await userEvent.click(within(dialog).getByRole('button', { name: 'Добавить всю франшизу (1)' }));
    await vi.waitFor(() => expect(calls.some((c) => c.path === '/v1/me/diary/franchises/7/add-all')).toBe(true));
  });

  it('смена источника данных: выбор уходит в API, предложение «применить ко всей франшизе» — по согласию', async () => {
    const calls = fakeApi();
    await renderAt('/?title=1');
    const dialog = await screen.findByRole('dialog');
    await userEvent.click(await within(dialog).findByRole('combobox', { name: 'Источник данных' }));
    // выбрать можно любой допущенный источник, а не только те, где тайтл уже известен (у него их два)
    expect(await screen.findByRole('option', { name: 'Annict' })).toBeInTheDocument();
    expect(screen.getByRole('option', { name: 'AniLiberty' })).toBeInTheDocument();
    await userEvent.click(screen.getByRole('option', { name: 'Kitsu' }));
    await vi.waitFor(() => expect(calls.find((c) => c.path === '/v1/me/diary/titles/1/source')?.body).toEqual({ source: 'kitsu' }));
    expect(await within(dialog).findByText(/Применить этот источник и к остальным тайтлам франшизы \(1\)\?/)).toBeInTheDocument();
    await userEvent.click(within(dialog).getByRole('button', { name: 'Применить' }));
    await vi.waitFor(() => expect(calls.find((c) => c.path === '/v1/me/diary/franchises/7/source')?.body).toEqual({ source: 'kitsu' }));
    expect(await within(dialog).findByText(/Источник применён к тайтлам: 2/)).toBeInTheDocument();
  });

  it('при добавлении из каталога можно выбрать источник данных: сначала запись, затем выбор источника', async () => {
    const calls = fakeApi();
    await renderAt('/?title=5');
    const dialog = await screen.findByRole('dialog');
    await userEvent.click(await within(dialog).findByRole('combobox', { name: 'Источник данных' }));
    await userEvent.click(await screen.findByRole('option', { name: 'Kitsu' }));
    await userEvent.click(within(dialog).getByRole('button', { name: 'В дневник' }));
    await vi.waitFor(() => expect(calls.find((c) => c.method === 'PUT' && c.path === '/v1/me/diary/titles/5/source')?.body).toEqual({ source: 'kitsu' }));
    const order = calls.filter((c) => c.method !== 'GET').map((c) => `${c.method} ${c.path}`);
    expect(order.indexOf('POST /v1/me/diary/entries')).toBeLessThan(order.indexOf('PUT /v1/me/diary/titles/5/source'));
  });
});
