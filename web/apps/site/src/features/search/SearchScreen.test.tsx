import { commonResources, createI18n } from '@anime-hub/i18n';
import { UiProvider } from '@anime-hub/ui';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { I18nextProvider } from 'react-i18next';
import { MemoryRouter, useLocation } from 'react-router';
import { afterEach, describe, expect, it, vi } from 'vitest';
import site from '../../../locales/ru/site.json';
import { SearchScreen } from './SearchScreen';

const hit = (id: string, name: string, extra: object = {}) => ({
  source: 'shikimori', external_id: id, display_name: name, names: [{ name: `${name} (orig)`, kind: 'orig' }], kind: 'tv', year: 2011, episodes_total: 12,
  can_add: true, dub_subscription_available: false, side_story: false, ...extra,
});

/** Тайтл каталога в общем поиске: источник у него `catalog`, а `title_id` известен сразу. */
const known = (id: number, name: string, extra: object = {}) => hit(String(id), name, { source: 'catalog', title_id: id, ...extra });

interface Call { method: string; path: string; query: URLSearchParams; body: unknown }

function fakeApi(opts: { sources?: object[]; status?: string; hits?: object[]; addStatus?: number; addCode?: string; statuses?: string[]; groups?: object[]; limitSecs?: number; catalog?: object[] } = {}) {
  let searches = 0;
  const calls: Call[] = [];
  const sources = opts.sources ?? [{ code: 'shikimori', name: 'Shikimori' }, { code: 'annict', name: 'Annict' }];
  const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status, headers: { 'content-type': status < 400 ? 'application/json' : 'application/problem+json' } });
  const fetchImpl = async (input: RequestInfo | URL) => {
    const req = input as Request;
    const url = new URL(req.url);
    const call: Call = { method: req.method, path: url.pathname.replace('/api', ''), query: url.searchParams, body: req.method === 'GET' ? null : await req.clone().json().catch(() => null) };
    calls.push(call);
    switch (`${req.method} ${call.path}`) {
      case 'GET /v1/catalog/sources': return json({ default_source: sources.length ? (sources[0] as { code: string }).code : null, sources });
      case 'GET /v1/catalog/source-search': {
        const catalog = opts.catalog ?? [known(7, 'Из каталога')];
        const source = call.query.get('source');
        // источник не назван: API сам смотрит в каталог, а если там пусто, идёт в источник по умолчанию
        if (source === 'catalog' || (source === null && catalog.length > 0)) {
          return json({ source: 'catalog', status: catalog.length ? 'ok' : 'empty', retryable: false, page: 1, has_more: false, cached: false, items: catalog, franchises: opts.groups ?? [] });
        }
        const items = opts.hits ?? [hit('1', 'Бездомный бог'), hit('2', 'Монстр', { in_diary: 'watching' }), hit('3', 'Закрытый', { can_add: false, can_add_reason: 'store_on_add_disabled' })];
        const status = opts.statuses ? (opts.statuses[Math.min(searches, opts.statuses.length - 1)] ?? 'ok') : (opts.status ?? 'ok');
        searches += 1;
        const empty = status === 'unavailable' || status === 'rate_limited';
        return json({ source: source ?? 'shikimori', status, retryable: empty, retry_after_secs: status === 'rate_limited' ? (opts.limitSecs ?? 1) : null, page: 1, has_more: false, cached: false, items: empty ? [] : items, franchises: opts.groups ?? [], attribution: { text: 'Shikimori' } });
      }
      case 'POST /v1/me/diary/entries/from-source':
        if (opts.addStatus) return json({ type: 'x', title: 'x', status: opts.addStatus, code: opts.addCode ?? 'internal', detail: 'x' }, opts.addStatus);
        return json({ created: true, entry: {} }, 201);
      case 'POST /v1/me/diary/franchises/7/add-all': return json({ added: 3, existing: 0, limit_reached: false, skipped: 0, source: 'catalog' });
      case 'POST /v1/me/diary/franchises/from-source': return json({ added: 2, existing: 1, limit_reached: false, skipped: 0, source: 'shikimori' });
      case 'POST /v1/me/diary/entries': return json({ created: true, entry: {} }, 201);
      default: return json({ type: 'x', title: 'nf', status: 404, code: 'not_found', detail: 'x' }, 404);
    }
  };
  return { calls, fetchImpl };
}

/** Запросы дальше каталога: они тратят лимит чужого сайта. */
const beyond = (api: ReturnType<typeof fakeApi>) => api.calls.filter((c) => c.path === '/v1/catalog/source-search' && c.query.get('source') !== 'catalog');

async function renderScreen(api: ReturnType<typeof fakeApi>) {
  vi.stubGlobal('fetch', api.fetchImpl);
  const i18n = await createI18n({ ru: { ...commonResources.ru, site } });
  return render(
    <I18nextProvider i18n={i18n}>
      <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
        <UiProvider><MemoryRouter><SearchScreen>каталог</SearchScreen><Where /></MemoryRouter></UiProvider>
      </QueryClientProvider>
    </I18nextProvider>,
  );
}

/** Показывает адрес: по нему видно, какая шторка открыта. */
function Where() {
  return <output aria-label="адрес">{useLocation().search}</output>;
}

/** Выбрать источник или режим. Пока строка пуста, их не видно, поэтому сначала ставим букву и убираем её: выбор остаётся. */
async function pick(name: string) {
  const field = await screen.findByRole('searchbox', { name: 'Поиск тайтлов' });
  const empty = (field as HTMLInputElement).value === '';
  if (empty) await userEvent.type(field, 'я');
  await userEvent.click(await screen.findByRole('button', { name }));
  if (empty) await userEvent.clear(field);
}

/** Ввод с Enter: запрос уходит сразу, без паузы набора. */
const type = async (text: string) => userEvent.type(await screen.findByRole('searchbox', { name: 'Поиск тайтлов' }), `${text}{Enter}`);
/** Ввод без Enter: запрос уйдёт только после паузы. */
/** Выбрать источник чипом, а потом ввести запрос: по умолчанию ищется свой каталог. */
const typeLive = async (text: string) => {
  await pick('Shikimori');
  await type(text);
};
const typeSlowly = async (text: string) => userEvent.type(await screen.findByRole('searchbox', { name: 'Поиск тайтлов' }), text);

afterEach(() => vi.unstubAllGlobals());

/** Название в строке результата: совпадение подсвечено `<mark>`, поэтому ищем по тексту всего узла. */
const titleOf = (name: string) => screen.findByText((_, el) => el?.tagName === 'BUTTON' && el.textContent === name);

describe('экран поиска', () => {
  it('пустая строка показывает каталог; до двух символов запрос не уходит', async () => {
    const api = fakeApi();
    await renderScreen(api);
    expect(screen.getByText('каталог')).toBeInTheDocument();
    await type('б');
    expect(screen.queryByText('каталог')).toBeNull();
    await new Promise((r) => setTimeout(r, 400));
    expect(api.calls.some((c) => c.path === '/v1/catalog/source-search')).toBe(false);
  });

  it('при очистке сразу возвращает каталог, не ждёт паузы источника', async () => {
    await renderScreen(fakeApi());
    await pick('Shikimori');
    await typeSlowly('бог');
    await titleOf('Бездомный бог');
    await userEvent.clear(screen.getByRole('searchbox'));
    expect(screen.getByText('каталог')).toBeInTheDocument();
    expect(screen.queryByText('Найдено: 3')).toBeNull();
  });

  it('ищет в выбранном источнике и показывает результаты с атрибуцией', async () => {
    const api = fakeApi();
    await renderScreen(api);
    await typeLive('бог');
    expect(await titleOf('Бездомный бог')).toBeInTheDocument();
    expect(screen.getByText('Найдено: 3')).toBeInTheDocument();
    expect(beyond(api)[0]?.query.get('source')).toBe('shikimori');
    expect(screen.getByText('Данные: Shikimori')).toBeInTheDocument();
  });

  it('метка «В дневнике» вместо кнопки, отказ источника объяснён и кнопка заблокирована', async () => {
    await renderScreen(fakeApi());
    await typeLive('бог');
    expect(await screen.findByText('в дневнике: смотрю')).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Добавить в дневник: Монстр' })).toBeNull();
    expect(screen.getByRole('button', { name: 'Добавить в дневник: Закрытый' })).toBeDisabled();
    expect(screen.getByText('Источник не разрешает сохранять этот тайтл.')).toBeInTheDocument();
  });

  it('«Добавить» шлёт источник и внешний идентификатор', async () => {
    const api = fakeApi();
    await renderScreen(api);
    await typeLive('бог');
    await userEvent.click(await screen.findByRole('button', { name: 'Добавить в дневник: Бездомный бог' }));
    await vi.waitFor(() => expect(api.calls.find((c) => c.path === '/v1/me/diary/entries/from-source')?.body).toEqual({ status: 'planned', source: 'shikimori', external_id: '1' }));
  });

  it('лимит тарифа из API показан сообщением', async () => {
    await renderScreen(fakeApi({ addStatus: 429, addCode: 'limit_exceeded' }));
    await typeLive('бог');
    await userEvent.click(await screen.findByRole('button', { name: 'Добавить в дневник: Бездомный бог' }));
    expect(await screen.findByText('Достигнут лимит записей вашего тарифа.')).toBeInTheDocument();
  });

  it('подсвечивает совпадение, запоминает запрос и подставляет его из «Недавно»', async () => {
    window.localStorage.clear();
    await renderScreen(fakeApi());
    await typeLive('бог');
    await titleOf('Бездомный бог');
    expect(document.querySelector('mark')).toHaveTextContent('бог');
    await userEvent.click(screen.getByRole('button', { name: 'Очистить' }));
    expect(await screen.findByRole('button', { name: 'бог' })).toBeInTheDocument();
  });

  it('источник не отвечает — понятное сообщение и повтор', async () => {
    await renderScreen(fakeApi({ status: 'unavailable' }));
    await typeLive('бог');
    expect(await screen.findByText(/Источник сейчас не отвечает/)).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Повторить' })).toBeInTheDocument();
  });

  it('смена источника ведёт запрос в него', async () => {
    const api = fakeApi();
    await renderScreen(api);
    await typeLive('бог');
    await titleOf('Бездомный бог');
    await pick('Annict');
    await vi.waitFor(() => expect(api.calls.some((c) => c.query.get('source') === 'annict')).toBe(true));
  });

  it('без живых источников ищет по каталогу и добавляет по title_id', async () => {
    const api = fakeApi({ sources: [] });
    await renderScreen(api);
    await type('кат');
    await userEvent.click(await screen.findByRole('button', { name: 'Добавить в дневник: Из каталога' }));
    await vi.waitFor(() => expect(api.calls.find((c) => c.method === 'POST' && c.path === '/v1/me/diary/entries')?.body).toEqual({ status: 'planned', title_id: 7 }));
  });

  it('набор буква за буквой даёт один запрос после паузы, а не по запросу на каждую букву', async () => {
    const api = fakeApi();
    await renderScreen(api);
    await pick('Shikimori');
    await typeSlowly('гильдия');
    await titleOf('Бездомный бог');
    const searches = beyond(api);
    expect(searches).toHaveLength(1);
    expect(searches[0]!.query.get('q')).toBe('гильдия');
  });

  it('по названию открывается шторка: тайтл из каталога по id, тайтл только у источника по ссылке на источник', async () => {
    const api = fakeApi({ hits: [hit('1', 'Только у источника'), hit('2', 'Уже в каталоге', { title_id: 42 })] });
    await renderScreen(api);
    await typeLive('тест');
    await userEvent.click(await titleOf('Только у источника'));
    expect(screen.getByLabelText('адрес')).toHaveTextContent('?src=shikimori%3A1');
    await userEvent.click(await titleOf('Уже в каталоге'));
    expect(screen.getByLabelText('адрес')).toHaveTextContent('?title=42');
  });

  it('после добавления в уведомлении есть переход в дневник', async () => {
    await renderScreen(fakeApi());
    await typeLive('бог');
    await userEvent.click(await screen.findByRole('button', { name: 'Добавить в дневник: Бездомный бог' }));
    // очередь уведомлений общая на файл тестов: ищем среди всех, а не ровно одно
    expect((await screen.findAllByRole('button', { name: 'Перейти в дневник' })).length).toBeGreaterThan(0);
  });

  it('при «слишком много запросов» идёт обратный отсчёт и запрос повторяется сам', async () => {
    const api = fakeApi({ statuses: ['rate_limited', 'ok'], limitSecs: 1 });
    await renderScreen(api);
    await typeLive('бог');
    expect(await screen.findByText(/Слишком много запросов/)).toBeInTheDocument();
    expect(screen.getByText(/Повтор через 1 с/)).toBeInTheDocument();
    // через секунду отсчёта запрос уходит сам, без нажатия
    await vi.waitFor(() => expect(beyond(api)).toHaveLength(2), { timeout: 4000 });
    await titleOf('Бездомный бог');
  });

  it('«По франшизам»: франшизы одной строкой, «Добавить всю франшизу» шлёт источник и тайтл франшизы', async () => {
    const api = fakeApi({
      sources: [{ code: 'shikimori', name: 'Shikimori', capabilities: { franchises: true } }],
      hits: [hit('1', 'Монстр: сезон 1'), hit('2', 'Монстр: сезон 2'), hit('9', 'Одиночка')],
      groups: [
        { source: 'shikimori', external_id: '1', group_key: 'shikimori:5', name: 'Монстр', titles: 2, in_diary: 0, lookup: false },
        { source: 'shikimori', external_id: '9', group_key: 'shikimori:9', name: 'Одиночка', titles: 1, in_diary: 0, lookup: false },
      ],
    });
    await renderScreen(api);
    await pick('Shikimori');
    await pick('По франшизам');
    await type('монстр');
    const add = await screen.findByRole('button', { name: 'Добавить в дневник всю франшизу: Монстр' });
    expect(api.calls.some((c) => c.path === '/v1/catalog/source-search' && c.query.get('group') === 'true')).toBe(true);
    // группа из одного тайтла — обычная строка тайтла, не франшиза
    expect(screen.getByRole('button', { name: 'Добавить в дневник: Одиночка' })).toBeInTheDocument();
    await userEvent.click(add);
    await vi.waitFor(() => expect(api.calls.find((c) => c.path === '/v1/me/diary/franchises/from-source')?.body).toEqual({ source: 'shikimori', external_id: '1' }));
    await userEvent.click(screen.getByRole('button', { name: 'Состав франшизы: Монстр' }));
    expect(screen.getByLabelText('адрес')).toHaveTextContent('?sfr=shikimori%3A1');
  });

  it('сначала каталог: запрос идёт в каталог, источник не трогаем, «Не нашли?» ведёт к источнику', async () => {
    const api = fakeApi();
    await renderScreen(api);
    await type('кат');
    await titleOf('Из каталога');
    expect(api.calls.some((c) => c.query.get('source') === 'catalog')).toBe(true);
    expect(beyond(api)).toEqual([]);
    await userEvent.click(screen.getByRole('button', { name: 'Не нашли? Искать у источника Shikimori' }));
    await vi.waitFor(() => expect(api.calls.some((c) => c.query.get('source') === 'shikimori')).toBe(true));
    await titleOf('Бездомный бог');
  });

  it('в каталоге пусто — тот же запрос уходит без источника: куда идти, решает API', async () => {
    const api = fakeApi({ catalog: [] });
    await renderScreen(api);
    await type('бог');
    expect(await screen.findByText('В каталоге такого нет, ищем у источника Shikimori.')).toBeInTheDocument();
    await titleOf('Бездомный бог');
    const live = beyond(api);
    expect(live).toHaveLength(1);
    expect(live[0]!.query.get('q')).toBe('бог');
    expect(live[0]!.query.has('source')).toBe(false);
  });

  it('набор по буквам в каталог не создаёт запросов к источнику', async () => {
    const api = fakeApi({ catalog: [known(7, 'Бог')] });
    await renderScreen(api);
    await typeSlowly('бог');
    await titleOf('Бог');
    expect(beyond(api)).toEqual([]);
  });

  it('«По франшизам» работает и в каталоге: тайтлы одной франшизы одной строкой, состав и «Добавить всю» по франшизе каталога', async () => {
    const api = fakeApi({
      catalog: [known(1, 'Монстр: фильм'), known(2, 'Монстр'), known(3, 'Одиночка'), known(4, 'Монстр: второй сезон')],
      groups: [
        { source: 'catalog', external_id: '2', title_id: 2, group_key: 'catalog:7', franchise_id: 7, name: 'Монстр', titles: 3, in_diary: 0, lookup: false },
        { source: 'catalog', external_id: '3', title_id: 3, group_key: null, franchise_id: null, name: 'Одиночка', titles: 1, in_diary: 0, lookup: false },
      ],
    });
    await renderScreen(api);
    await pick('По франшизам');
    await type('монстр');
    const add = await screen.findByRole('button', { name: 'Добавить в дневник всю франшизу: Монстр' });
    expect(screen.getByText(/3 тайтла в выдаче/)).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Добавить в дневник: Одиночка' })).toBeInTheDocument();
    await userEvent.click(add);
    await vi.waitFor(() => expect(api.calls.some((c) => c.path === '/v1/me/diary/franchises/7/add-all')).toBe(true));
    await userEvent.click(screen.getByRole('button', { name: 'Состав франшизы: Монстр' }));
    expect(screen.getByLabelText('адрес')).toHaveTextContent('?franchise=7');
    expect(beyond(api)).toEqual([]); // это каталог: источник не трогаем
  });
});
