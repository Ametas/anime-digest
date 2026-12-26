import { commonResources, createI18n } from '@anime-hub/i18n';
import { UiProvider } from '@anime-hub/ui';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { I18nextProvider } from 'react-i18next';
import { MemoryRouter } from 'react-router';
import { afterEach, describe, expect, it, vi } from 'vitest';
import site from '../../../locales/ru/site.json';
import { RecommendationsScreen } from './RecommendationsScreen';

const brief = (id: number, name: string, extra: object = {}) => ({ id, name, name_orig: `${name} Orig`, release_status: 'released', episodes_aired: 12, episodes_total: 12, kind: 'tv', year: 2024, score: 8.1, sources: [], ...extra });
const rec = (id: number, extra: object = {}) => ({ title: brief(id, `Тайтл ${id}`), tag: 'fresh', in_progress: false, genres: ['Драма'], matched_genres: [], matched_tags: [], similar_to: [], watched_with: null, tags: [], approximate: false, synopsis: null, ...extra });
const facets = {
  kinds: ['tv', 'movie'], year_min: 2000, year_max: 2024, genres: [{ id: 7, name: 'Драма' }, { id: 8, name: 'Комедия' }],
  tags: [{ key: 'isekai', ru: 'Исекай', kind: 'flag', count: 40 }, { key: 'harem', ru: 'Гарем', kind: 'flag', count: 12 }, { key: 'fanservice', ru: 'Фансервис', kind: 'level', count: 90 }],
  tagged_titles: 90, visible_titles: 100, tones: ['light', 'dark'], moods: ['romance', 'action', 'deep'],
};
const taste = {
  signal_titles: 40, rated_titles: 38, franchises: 22,
  typical_genres: [{ name: 'Экшен', count: 12 }],
  typical_tags: [{ key: 'game_world', ru: 'Игровой мир', bucket: null, count: 9 }, { key: 'fanservice', ru: 'Фансервис', bucket: 'high', count: 5 }],
  fit: { validation: 0.04, trust: 0, rated_franchises: 20 },
};
const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status, headers: { 'content-type': status === 200 ? 'application/json' : 'application/problem+json' } });

function fakeApi(opts: { enabled?: boolean; items?: unknown[]; pool?: number; profileReady?: boolean; untaggedHidden?: number | null; hidden?: unknown[]; manga?: boolean } = {}) {
  const { enabled = true, items = [], pool = items.length, profileReady = true, untaggedHidden = null, hidden = [], manga = false } = opts;
  const queries: URLSearchParams[] = [];
  const calls: { method: string; path: string; body: unknown }[] = [];
  vi.stubGlobal('fetch', async (input: RequestInfo | URL) => {
    const req = input as Request;
    const url = new URL(req.url);
    const path = url.pathname.replace('/api', '');
    if (req.method !== 'GET') calls.push({ method: req.method, path, body: await req.clone().json().catch(() => null) });
    if (path === '/v1/catalog/sources') return json({ manga, sources: [] });
    if (path === '/v1/me/recommendations/facets' && url.searchParams.get('media') === 'manga') return json({ ...facets, kinds: ['manga', 'manhwa'], tags: [], tones: [], moods: [] });
    if (path === '/v1/me/recommendations/facets') return enabled ? json(facets) : json({}, 404);
    if (path === '/v1/me/recommendations') { queries.push(url.searchParams); return json({ items, pool, offset: 0, truncated: false, profile_ready: profileReady, untagged_hidden: untaggedHidden }); }
    if (path === '/v1/me/diary/settings') return json({ list_public: false, notify_new_episodes: false, group_franchises: true, main_story_only: true });
    if (path === '/v1/me/recommendations/continuations') return json({ items: [] });
    if (path === '/v1/me/recommendations/taste/export') return json({ entries: [{ title_id: 1, name: 'A', status: 'completed', rating: 9, signal: 0.9, features: ['game_world'] }] });
    if (path === '/v1/me/recommendations/taste') return json(taste);
    if (path === '/v1/me/recommendations/dismissed' && req.method === 'GET') return json({ items: hidden });
    if (path.startsWith('/v1/me/recommendations/dismissed/')) return new Response(null, { status: 204 });
    if (path === '/v1/me/diary/entries' && req.method === 'POST') return json({}, 200);
    return json({}, 404);
  });
  return { queries, calls };
}

async function renderScreen() {
  const i18n = await createI18n({ ru: { ...commonResources.ru, site } });
  return render(
    <I18nextProvider i18n={i18n}>
      <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
        <UiProvider><MemoryRouter><RecommendationsScreen /></MemoryRouter></UiProvider>
      </QueryClientProvider>
    </I18nextProvider>,
  );
}

afterEach(() => vi.unstubAllGlobals());

/** Открывает шторку фильтров и, если нужно, её раздел. */
async function openFilters(section?: string) {
  await userEvent.click(await screen.findByRole('button', { name: /^Фильтры/ }));
  const sheet = await screen.findByRole('dialog', { name: 'Фильтры' });
  if (section) await userEvent.click(within(sheet).getByRole('button', { name: new RegExp(`^${section}`) }));
  return within(sheet);
}

describe('страница «Рекомендации»', () => {
  it('показывает размер пула, «лучшее совпадение» у первого и «почему подходит» из фактов API', async () => {
    fakeApi({ pool: 2, items: [rec(1, { matched_genres: ['Драма', 'Комедия'], synopsis: 'Короткий сюжет.' }), rec(2, { tag: 'sequel', after: brief(9, 'Первый сезон'), in_progress: true }), rec(3, { tag: 'in_plans' })] });
    await renderScreen();
    expect(await screen.findByText('Подходящих тайтлов: 2')).toBeInTheDocument();
    expect(screen.getAllByText('Лучшее совпадение')).toHaveLength(1);
    expect(screen.getByText('Короткий сюжет.')).toBeInTheDocument();
    expect(screen.getByText(/Любимые жанры: Драма и Комедия/)).toBeInTheDocument();
    expect(screen.getByText(/Продолжение того, что вы смотрите: Первый сезон/)).toBeInTheDocument();
    expect(screen.getByText('В ваших планах')).toBeInTheDocument();
  });

  it('название — кнопка прямо в колонке строки: иначе сдвиг по наведению сжал бы растянутую кнопку и карточка не открывалась бы целиком', async () => {
    fakeApi({ items: [rec(1, { tag: 'prequel' })] });
    await renderScreen();
    const open = await screen.findByRole('button', { name: 'Тайтл 1' });
    // кнопка — потомок колонки, а колонка — прямой потомок строки; значки лежат рядом с кнопкой, а не вокруг неё
    expect(open.parentElement?.parentElement).toHaveAttribute('data-row');
    expect(open.parentElement?.parentElement?.tagName).toBe('LI');
  });

  it('фильтры и переключатели правил уходят в запрос; умолчание побочных историй берётся из настройки дневника', async () => {
    const api = fakeApi({ items: [rec(1)] });
    await renderScreen();
    await screen.findByText('Подходящих тайтлов: 1');
    // «только основная история» включена в настройке дневника → побочные выключены
    expect(api.queries.at(-1)?.get('include_side')).toBe('false');
    const sheet = await openFilters('Что показывать');
    await userEvent.click(sheet.getByRole('button', { name: 'Драма' }));
    await userEvent.click(sheet.getByRole('button', { name: 'Фильм' }));
    await userEvent.click(sheet.getByRole('switch', { name: 'Побочные истории' }));
    await vi.waitFor(() => {
      const q = api.queries.at(-1);
      expect(q?.get('genres')).toBe('7');
      expect(q?.get('kinds')).toBe('movie');
      expect(q?.get('include_side')).toBe('true');
    });
    // шторка закрывается главной кнопкой, выбранное видно чипами и снимается по одному
    await userEvent.click(sheet.getByRole('button', { name: 'Показать тайтлы: 1' }));
    expect(screen.getByRole('button', { name: 'Фильтры: 2' })).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Убрать фильтр: Фильм' }));
    await vi.waitFor(() => expect(api.queries.at(-1)?.get('kinds')).toBeNull());
    expect(api.queries.at(-1)?.get('genres')).toBe('7');
  });

  it('когда подходящее закончилось, подсказывает ослабить условия и сбрасывает фильтры', async () => {
    const api = fakeApi({ items: [], pool: 0 });
    await renderScreen();
    expect(await screen.findByText('Подходящее закончилось')).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Сбросить фильтры' })).toBeNull();
    const sheet = await openFilters();
    await userEvent.click(sheet.getByRole('button', { name: 'Комедия' }));
    await vi.waitFor(() => expect(api.queries.at(-1)?.get('genres')).toBe('8'));
    await userEvent.keyboard('{Escape}');
    await userEvent.click(await screen.findByRole('button', { name: 'Сбросить фильтры' }));
    // запрос без фильтров уже в кеше, поэтому проверяем сам экран: жанр снят, кнопки сброса больше нет
    await vi.waitFor(() => expect(screen.queryByRole('button', { name: 'Убрать фильтр: Комедия' })).toBeNull());
    expect(screen.queryByRole('button', { name: 'Сбросить фильтры' })).toBeNull();
  });

  it('без профиля вкуса говорит, что порядок по оценке', async () => {
    fakeApi({ items: [rec(1)], profileReady: false });
    await renderScreen();
    expect(await screen.findByText(/Пока мало оценок/)).toBeInTheDocument();
  });

  it('пока функция выключена (404), говорит об этом и ничего не запрашивает', async () => {
    const api = fakeApi({ enabled: false });
    await renderScreen();
    expect(await screen.findByText('Рекомендации пока недоступны')).toBeInTheDocument();
    expect(api.queries).toHaveLength(0);
  });
  it('«почему подходит» называет похожие любимые, любимые жанры и теги, у уровня с корзиной', async () => {
    fakeApi({ items: [rec(1, { similar_to: ['Sword Art Online'], matched_genres: ['Драма'], matched_tags: [{ key: 'isekai', ru: 'Исекай', bucket: null }, { key: 'fanservice', ru: 'Фансервис', bucket: 'high' }] })] });
    await renderScreen();
    expect(await screen.findByText(/Похоже на то, что вы смотрели: Sword Art Online\. Любимые жанры: Драма\. Знакомые мотивы: Исекай и Фансервис: высокий\./)).toBeInTheDocument();
  });

  it('«почему подходит» первым называет тайтл дневника, с которым его смотрят вместе', async () => {
    fakeApi({ items: [rec(1, { watched_with: 'Мастера Меча Онлайн', similar_to: ['Sword Art Online'] })] });
    await renderScreen();
    expect(await screen.findByText(/Его часто смотрят вместе с «Мастера Меча Онлайн»\. Похоже на то, что вы смотрели: Sword Art Online\./)).toBeInTheDocument();
  });

  it('тон — одна шкала, независимые настроения складываются; всё вместе уходит в запрос одним списком', async () => {
    const { queries } = fakeApi({ items: [rec(1)] });
    await renderScreen();
    const tone = await screen.findByRole('radiogroup', { name: 'Тон' });
    expect(within(tone).getAllByRole('radio').map((r) => r.textContent)).toEqual(['Полегче', 'Как обычно', 'Помрачнее']);
    expect(within(tone).getByRole('radio', { name: 'Как обычно' })).toHaveAttribute('aria-checked', 'true');
    await userEvent.click(within(tone).getByRole('radio', { name: 'Полегче' }));
    await userEvent.click(screen.getByRole('button', { name: 'Романтика' }));
    await userEvent.click(screen.getByRole('button', { name: 'Подумать' }));
    await waitFor(() => expect(queries.at(-1)?.get('moods')).toBe('light,romance,deep'));
    // другое положение шкалы просто заменяет тон; переключатели остаются как были, в любом порядке нажатий
    await userEvent.click(within(tone).getByRole('radio', { name: 'Помрачнее' }));
    await waitFor(() => expect(queries.at(-1)?.get('moods')).toBe('dark,romance,deep'));
    expect(screen.getByRole('button', { name: 'Романтика' })).toHaveAttribute('aria-pressed', 'true');
    expect(queries[0]?.get('moods')).toBeNull();
  });

  it('теги: нужные, исключённые и уровни уходят в запрос, тег на карточке виден, а число неразмеченных объяснено', async () => {
    const { queries } = fakeApi({ items: [rec(1, { tags: [{ key: 'isekai', ru: 'Исекай', level: null }, { key: 'fanservice', ru: 'Фансервис', level: 3 }] })], untaggedHidden: 7 });
    await renderScreen();
    // на карточке признаки без уровней: «Фансервис: 3» новичку ничего не говорит
    expect((await screen.findByLabelText('Теги тайтла')).textContent).toBe('Исекай');
    expect(screen.getByText(/Ещё 7 тайтлов подошли бы по остальным условиям, но у них нет тегов/)).toBeInTheDocument();

    const sheet = await openFilters('Теги');
    expect(sheet.getByText('Теги поставлены у 90 из 100 тайтлов каталога.')).toBeInTheDocument();
    await userEvent.click(sheet.getByRole('button', { name: 'Исекай' }));
    await userEvent.click(sheet.getByRole('button', { name: /^Уровни/ }));
    await userEvent.click(within(sheet.getByRole('radiogroup', { name: 'Фансервис' })).getByRole('radio', { name: 'Высокий' }));
    await userEvent.click(sheet.getByRole('radio', { name: 'Без них' }));
    await userEvent.click(sheet.getByRole('button', { name: 'Гарем' }));
    await vi.waitFor(() => {
      const q = queries[queries.length - 1]!;
      expect(q.get('tags')).toBe('isekai');
      expect(q.get('tags_not')).toBe('harem');
      expect(q.get('levels')).toBe('fanservice:2-3');
    });
    // выбранный как нужный тег снимается из исключённых и наоборот
    await userEvent.click(sheet.getByRole('radio', { name: 'Только с ними' }));
    await userEvent.click(sheet.getByRole('button', { name: 'Гарем' }));
    await vi.waitFor(() => {
      const q = queries[queries.length - 1]!;
      expect(q.get('tags')).toBe('isekai,harem');
      expect(q.get('tags_not')).toBeNull();
    });
  });

  it('«Что я знаю о вашем вкусе» называет характерные для истории жанры и теги и честно говорит, влияют ли оценки', async () => {
    fakeApi({ items: [] });
    await renderScreen();
    await userEvent.click(await screen.findByRole('button', { name: 'Мой вкус' }));
    const block = await screen.findByRole('dialog', { name: 'Что я знаю о вашем вкусе' });
    await within(block).findByText('Экшен');
    expect(block).toHaveTextContent('по 40 вашим тайтлам, это 22 франшиз');
    expect(block).toHaveTextContent('Экшен');
    expect(block).toHaveTextContent('Игровой мир');
    expect(block).toHaveTextContent('Фансервис: высокий');
    expect(block).not.toHaveTextContent('Заходит хуже');
    expect(block).toHaveTextContent('Оценки влияют на порядок только на 0%: проверка на новых франшизах');
    expect(block).toHaveTextContent('дала 0,04');
  });

  it('кнопка «Скопировать данные вкуса» кладёт выгрузку в буфер обмена', async () => {
    fakeApi({ items: [] });
    const written: string[] = [];
    Object.defineProperty(navigator, 'clipboard', { configurable: true, value: { writeText: async (v: string) => { written.push(v); } } });
    await renderScreen();
    await userEvent.click(await screen.findByRole('button', { name: 'Мой вкус' }));
    await userEvent.click(await screen.findByRole('button', { name: 'Скопировать данные вкуса' }));
    expect(await screen.findByText(/Данные вкуса скопированы/)).toBeInTheDocument();
    expect(JSON.parse(written[0] ?? '{}').entries[0].name).toBe('A');
  });

  it('«Уже смотрел» добавляет тайтл как просмотренный с выбранной оценкой', async () => {
    const api = fakeApi({ items: [rec(1)] });
    await renderScreen();
    await userEvent.click(await screen.findByRole('button', { name: 'Уже смотрел' }));
    await userEvent.click(screen.getByRole('radio', { name: '9' }));
    expect(await screen.findByText('В дневнике')).toBeInTheDocument();
    const post = api.calls.find((c) => c.path === '/v1/me/diary/entries');
    expect(post?.body).toMatchObject({ title_id: 1, status: 'completed', rating: 9 });
  });

  it('«Уже смотрел» без оценки и «Отмена» не добавляют лишнего', async () => {
    const api = fakeApi({ items: [rec(1)] });
    await renderScreen();
    await userEvent.click(await screen.findByRole('button', { name: 'Уже смотрел' }));
    await userEvent.click(screen.getByRole('button', { name: 'Отмена' }));
    expect(api.calls.filter((c) => c.path === '/v1/me/diary/entries')).toHaveLength(0);
    await userEvent.click(screen.getByRole('button', { name: 'Уже смотрел' }));
    await userEvent.click(screen.getByRole('button', { name: 'Без оценки' }));
    await screen.findByText('В дневнике');
    const post = api.calls.find((c) => c.path === '/v1/me/diary/entries');
    expect(post?.body).toMatchObject({ title_id: 1, status: 'completed' });
    expect((post?.body as { rating?: number }).rating).toBeUndefined();
  });

  it('«Не интересно» сворачивает карточку, «Отменить» возвращает её', async () => {
    const api = fakeApi({ items: [rec(1)] });
    await renderScreen();
    await userEvent.click(await screen.findByRole('button', { name: 'Не интересно' }));
    expect(await screen.findByText(/и его франшиза скрыты из подбора/)).toBeInTheDocument();
    expect(api.calls).toContainEqual(expect.objectContaining({ method: 'PUT', path: '/v1/me/recommendations/dismissed/1' }));
    await userEvent.click(screen.getByRole('button', { name: 'Отменить' }));
    expect(await screen.findByRole('button', { name: 'Тайтл 1' })).toBeInTheDocument();
    expect(api.calls).toContainEqual(expect.objectContaining({ method: 'DELETE', path: '/v1/me/recommendations/dismissed/1' }));
  });

  it('у тайтла из «планов» кнопок «Уже смотрел» и «Не интересно» нет', async () => {
    fakeApi({ items: [rec(1, { tag: 'in_plans' })] });
    await renderScreen();
    await screen.findByText('В ваших планах');
    expect(screen.queryByRole('button', { name: 'Уже смотрел' })).toBeNull();
    expect(screen.queryByRole('button', { name: 'Не интересно' })).toBeNull();
  });

  it('«Скрытое из подбора» показывает скрытые тайтлы и возвращает их', async () => {
    const api = fakeApi({ items: [], hidden: [{ title: brief(7, 'Скрытый тайтл'), dismissed_at: '2026-12-12T10:00:00Z' }] });
    await renderScreen();
    await userEvent.click(await screen.findByRole('button', { name: /Скрытое из подбора \(1\)/ }));
    expect(screen.getByText('Скрытый тайтл')).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Вернуть' }));
    await waitFor(() => expect(api.calls).toContainEqual(expect.objectContaining({ method: 'DELETE', path: '/v1/me/recommendations/dismissed/7' })));
  });

  it('раздел «Манга»: свой список и слова, без того, чего у манги нет', async () => {
    const berserk = rec(7, { title: brief(7, 'Берсерк', { kind: 'manga', manga: { chapters_total: null, volumes_total: null } }), original_of: 'Берсерк (сериал)', watched_with: 'Клеймор' });
    const { queries, calls } = fakeApi({ items: [berserk], manga: true, profileReady: false });
    await renderScreen();
    await userEvent.click(await screen.findByRole('button', { name: 'Романтика' }));
    await userEvent.click(screen.getByRole('radio', { name: 'Манга' }));
    await waitFor(() => expect(queries.at(-1)?.get('media')).toBe('manga'));
    // настроение осталось в аниме
    expect(queries.at(-1)?.get('moods')).toBeNull();
    expect(await screen.findByText(/Та же история, что в аниме «Берсерк \(сериал\)» из вашего дневника\. Нравится тем же, кому «Клеймор»\./)).toBeInTheDocument();
    expect(screen.getByText(/Прочитанного пока мало/)).toBeInTheDocument();
    expect(screen.queryByText('Лучшее совпадение')).not.toBeInTheDocument();
    for (const name of ['Мой вкус', 'Романтика']) expect(screen.queryByRole('button', { name })).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Фильтры' }));
    await userEvent.click(await screen.findByRole('button', { name: 'Что показывать' }));
    expect(await screen.findByRole('switch', { name: 'Из моих планов' })).toBeInTheDocument();
    expect(screen.getByRole('switch', { name: 'Приквелы' })).toBeInTheDocument();
    expect(screen.queryByRole('switch', { name: 'Побочные истории' })).not.toBeInTheDocument();
    await userEvent.keyboard('{Escape}');
    await userEvent.click(await screen.findByRole('button', { name: 'Уже читал' }));
    await userEvent.click(screen.getByRole('radio', { name: '9' }));
    expect(calls.at(-1)?.body).toMatchObject({ title_id: 7, status: 'completed', rating: 9 });
  });

  it('пока манга выключена, переключателя раздела нет', async () => {
    fakeApi({ items: [rec(1)] });
    await renderScreen();
    expect(await screen.findByRole('button', { name: 'Тайтл 1' })).toBeInTheDocument();
    expect(screen.queryByRole('radio', { name: 'Манга' })).not.toBeInTheDocument();
  });
});
