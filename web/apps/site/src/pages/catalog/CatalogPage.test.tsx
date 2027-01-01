import { commonResources, createI18n } from '@anime-hub/i18n';
import { UiProvider } from '@anime-hub/ui';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { cleanup, render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { I18nextProvider } from 'react-i18next';
import { MemoryRouter, useLocation } from 'react-router';
import { afterEach, describe, expect, it, vi } from 'vitest';
import site from '../../../locales/ru/site.json';
import { CatalogPage } from '.';

const ref = (slug: string, name: string) => ({ slug, name, titles: 40 });
const years = Array.from({ length: 14 }, (_, i) => ref(`winter-${2027 - i}`, `Зима ${2027 - i}`));
const item = (id: number, name: string) => ({
  title: { id, name, name_orig: name, slug: `t-${id}`, kind: 'tv', year: 2027, release_status: 'anons', episodes_aired: 0, sources: [] },
  aired_on: '2027-01-07', genres: ['Фэнтези', 'Экшен'],
});
const shelf = (extra: object) => ({ name: 'x', approximate: false, total: 2, items: [item(1, 'Фрирен'), item(2, 'Берсерк')], ...extra });
const answers: Record<string, unknown> = {
  '/v1/public/shelves?media=anime': { seasons: years, genres: [{ ...ref('fantasy', 'Фэнтези'), group: 'genre' }, { ...ref('drama', 'Драма'), group: 'genre' }, { ...ref('isekai', 'Исэкай'), group: 'theme' }], fresh: years.slice(0, 1), years: { from: 1980, to: 2027 } },
  '/v1/public/shelf?address=anime%2Fseason%2Fwinter-2027': shelf({ kind: 'season', slug: 'winter-2027', title: 'Аниме зимы 2027', caption: '87 премьер' }),
  '/v1/public/shelf?address=anime%2Fgenre%2Ffantasy': shelf({ kind: 'genre', slug: 'fantasy', title: 'Фэнтези: лучшее аниме', caption: '2 из 900', total: 900 }),
  '/v1/public/selection?media=anime&offset=0&genres=fantasy%2Cisekai&period=': shelf({ title: 'Каталог аниме', caption: '18 тайтлов' }),
  '/v1/public/selection?media=anime&offset=0&genres=fantasy&period=2026-07..2027-03': shelf({ title: 'Каталог аниме', caption: '2 тайтла', items: [] }),
  '/v1/public/shelf?address=anime': shelf({ title: 'Каталог аниме', total: 4 }),
  '/v1/public/selection?media=anime&offset=2&genres=&period=': shelf({ title: 'Каталог аниме', total: 4, items: [item(2, 'Берсерк'), item(3, 'Монстр')] }),
  '/v1/public/titles/search?q=%D0%BD%D0%B0%D1%80%D1%83%D1%82%D0%BE&media=anime': { items: [item(9, 'Наруто').title] },
  '/v1/public/titles/search?q=zzz&media=anime': { items: [] },
  '/v1/public/shelf?address=anime%2Ffranchise%2F7-old': shelf({ kind: 'franchise', slug: '7-titans', title: 'Титаны', caption: 'порядок просмотра: 1 часть', approximate: true, answers: [{ question: 'Что можно пропустить в «Титаны»?', answer: 'Спецвыпуск.' }], items: [{ ...item(1, 'Титаны'), side: false }, { ...item(2, 'Спецвыпуск'), side: true }] }),
  '/v1/public/shelf?address=anime%2Flike%2F5-old': shelf({ kind: 'like', slug: '5-steins-gate', title: 'Аниме, похожие на «Врата Штейна»', caption: '2 тайтла', answers: [{ question: 'Что посмотреть, если понравилось «Врата Штейна»?', answer: 'Фрирен.' }] }),
};

function Where() {
  const { pathname, search } = useLocation();
  return <output data-testid="where">{pathname + search}</output>;
}

const where = () => screen.getByTestId('where').textContent;

async function open(path: string) {
  vi.stubGlobal('fetch', async (input: RequestInfo | URL) => {
    const url = new URL((input as Request).url);
    const path = url.pathname.replace('/api', '') + url.search;
    // порядок жанров в запросе роли не играет
    const hit = answers[path.replace('isekai%2Cfantasy', 'fantasy%2Cisekai')];
    return new Response(JSON.stringify(hit ?? { status: 404, title: 'x', type: 'x', code: 'not_found' }), { status: hit ? 200 : 404, headers: { 'content-type': hit ? 'application/json' : 'application/problem+json' } });
  });
  const i18n = await createI18n({ ru: { ...commonResources.ru, site } });
  render(
    <I18nextProvider i18n={i18n}>
      <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
        <UiProvider><MemoryRouter initialEntries={[path]}><CatalogPage /><Where /></MemoryRouter></UiProvider>
      </QueryClientProvider>
    </I18nextProvider>,
  );
}

afterEach(() => vi.unstubAllGlobals());

describe('открытый каталог', () => {
  it('сезон: подпись, карточки с датой премьеры и он же в выборе периода, без лишних блоков', async () => {
    await open('/anime/season/winter-2027/');
    expect(await screen.findByRole('heading', { level: 1, name: /Аниме зимы 2027/ })).toBeInTheDocument();
    expect(document.title).toBe('Аниме зимы 2027');
    expect(screen.getByText('87 премьер')).toBeInTheDocument();
    expect(screen.getAllByText('Премьера 7 января')).toHaveLength(2);
    expect(screen.getByRole('link', { name: 'Фрирен' })).toHaveAttribute('href', '/anime/1-t-1');
    expect(await screen.findByRole('button', { name: 'Зима 2027' })).toBeInTheDocument();
    expect(screen.queryByRole('navigation')).toBeNull();
    expect(await screen.findByRole('link', { name: 'Каталог аниме' })).toHaveAttribute('href', '/anime');
  });

  it('жанр: места по порядку, сколько всего и он же в выборе жанров', async () => {
    await open('/anime/genre/fantasy');
    const list = await screen.findByRole('list', { name: 'Фэнтези: лучшее аниме' });
    expect(within(list).getByText('2')).toBeInTheDocument();
    expect(screen.getByText('2 из 900')).toBeInTheDocument();
    expect(await screen.findByRole('button', { name: 'Фэнтези' })).toBeInTheDocument();
  });

  it('раздел: выбор сверху, популярное под ним; название раздела один раз', async () => {
    await open('/anime');
    expect(await screen.findByRole('heading', { name: 'Сейчас популярно' })).toBeInTheDocument();
    expect(await screen.findByRole('button', { name: 'Жанры' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Когда вышло' })).toBeInTheDocument();
    expect(screen.queryByText('Порядок просмотра')).toBeNull();
    expect(screen.queryByRole('link', { name: 'Сбросить' })).toBeNull();
    // название раздела — только в заголовке: ни своего, ни соседнего рядом нет
    expect(screen.getAllByText(/^Каталог (аниме|манги)/)).toHaveLength(1);
  });

  it('жанры: поиск, разделы и несколько сразу; один открывает свою страницу', async () => {
    await open('/anime');
    await userEvent.click(await screen.findByRole('button', { name: 'Жанры' }));
    const panel = within(screen.getByRole('dialog', { name: 'Жанры и темы' }));
    expect(within(panel.getByRole('group', { name: 'Темы' })).getAllByRole('button')).toHaveLength(1);
    await userEvent.type(panel.getByRole('searchbox'), 'исэ');
    expect(panel.queryByRole('button', { name: 'Фэнтези' })).toBeNull();
    await userEvent.click(panel.getByRole('button', { name: 'Исэкай' }));
    await userEvent.clear(panel.getByRole('searchbox'));
    await userEvent.click(panel.getByRole('button', { name: 'Фэнтези' }));
    expect(where()).toBe('/anime');
    await userEvent.click(panel.getByRole('button', { name: 'Показать' }));
    expect(where()).toBe('/anime?genres=isekai,fantasy');
    expect(await screen.findByText('18 тайтлов')).toBeInTheDocument();

    await userEvent.click(await screen.findByRole('button', { name: 'Фэнтези, Исэкай' }));
    await userEvent.click(screen.getByRole('button', { name: 'Исэкай', pressed: true }));
    await userEvent.click(screen.getByRole('button', { name: 'Показать' }));
    expect(where()).toBe('/anime/genre/fantasy');
  });

  it('период: одно нажатие — сезон со своей страницей, два — диапазон вместе с жанром; пусто — подсказка и сброс', async () => {
    await open('/anime');
    await userEvent.click(await screen.findByRole('button', { name: 'Когда вышло' }));
    // смена года — ещё не выбор: кнопка ждёт, а подсказка говорит чего
    const show = screen.getByRole('button', { name: 'Показать' });
    await userEvent.click(screen.getByRole('combobox', { name: 'Год в левом календаре' }));
    await userEvent.keyboard('{ArrowDown}{Enter}');
    expect(show).toBeDisabled();
    expect(screen.getByText('Выберите месяц, сезон или весь год')).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Зима 2027' }));
    await userEvent.click(show);
    expect(where()).toBe('/anime/season/winter-2027');
    cleanup();

    await open('/anime/genre/fantasy');
    await userEvent.click(await screen.findByRole('button', { name: 'Когда вышло' }));
    await userEvent.click(screen.getByRole('button', { name: 'Зима 2027' }));
    await userEvent.click(screen.getByRole('button', { name: 'июль 2026' }));
    expect(within(screen.getByRole('dialog')).getByRole('status')).toHaveTextContent('июль 2026 — март 2027');
    await userEvent.click(screen.getByRole('button', { name: 'Показать' }));
    expect(where()).toBe('/anime?genres=fantasy&period=2026-07..2027-03');
    expect(await screen.findByText('Ничего не нашлось')).toBeInTheDocument();
    await userEvent.click(screen.getByRole('link', { name: 'Сбросить' }));
    expect(where()).toBe('/anime');
  });

  it('поиск идёт по всему разделу: поле держит фокус, запрос в адресе, очистка возвращает список', async () => {
    await open('/anime/genre/fantasy');
    const field = screen.getByRole('searchbox', { name: 'Поиск по всем аниме' });
    await screen.findByRole('button', { name: 'Фэнтези' });
    await userEvent.type(field, 'наруто');
    expect(await screen.findByRole('link', { name: 'Наруто' })).toBeInTheDocument();
    expect(field).toHaveFocus();
    await vi.waitFor(() => expect(new URLSearchParams(where()!.split('?')[1]).get('q')).toBe('наруто'));
    expect(screen.queryByRole('link', { name: 'Фрирен' })).toBeNull();
    expect(screen.getAllByText('Каталог аниме')).toHaveLength(1);
    expect(screen.queryByRole('button', { name: 'Фэнтези' })).toBeNull();
    await userEvent.clear(field);
    expect(await screen.findByRole('link', { name: 'Фрирен' })).toBeInTheDocument();
    await vi.waitFor(() => expect(where()).toBe('/anime/genre/fantasy'));
    cleanup();

    await open('/anime?q=zzz');
    expect(await screen.findByText(/Ничего не нашли по «zzz»/)).toBeInTheDocument();
  });

  it('«Показать ещё» продолжает список без повторов и пропадает в конце', async () => {
    await open('/anime');
    const more = await screen.findByRole('button', { name: 'Показать ещё' });
    await userEvent.click(more);
    expect(await screen.findByRole('link', { name: 'Монстр' })).toBeInTheDocument();
    expect(screen.getAllByRole('link', { name: 'Берсерк' })).toHaveLength(1);
    expect(screen.queryByRole('button', { name: 'Показать ещё' })).toBeNull();
  });

  it('франшиза: основная история отдельно от дополнительного, чужое слово в адресе меняется на настоящее', async () => {
    await open('/anime/franchise/7-old');
    await vi.waitFor(() => expect(screen.getByTestId('where')).toHaveTextContent('/anime/franchise/7-titans'));
    expect(within(screen.getByRole('region', { name: 'Коротко о главном' })).getByRole('heading', { name: 'Что можно пропустить в «Титаны»?' })).toBeInTheDocument();
    // новый адрес не запрашивали: заглушка на него ответила бы 404
    const main = await screen.findByRole('list', { name: 'Основная история' });
    expect(within(main).getByRole('link', { name: 'Титаны' })).toBeInTheDocument();
    expect(screen.getByText('деление приблизительное')).toBeInTheDocument();
    expect(within(screen.getByRole('list', { name: 'Спецвыпуски и побочные истории' })).getByRole('link', { name: 'Спецвыпуск' })).toBeInTheDocument();
  });

  it('похожие на тайтл: ответ, список с общими жанрами и настоящий адрес; условий и поиска нет', async () => {
    await open('/anime/like/5-old');
    await vi.waitFor(() => expect(screen.getByTestId('where')).toHaveTextContent('/anime/like/5-steins-gate'));
    expect(screen.getByRole('heading', { level: 1, name: 'Аниме, похожие на «Врата Штейна»' })).toBeInTheDocument();
    expect(screen.getByText('Фрирен.')).toBeInTheDocument();
    expect(screen.getAllByText('Общее: Фэнтези, Экшен')).toHaveLength(2);
    expect(screen.queryByRole('searchbox')).toBeNull();
  });

  it('незнакомый жанр — «такой страницы нет», а не вечная загрузка', async () => {
    await open('/anime/genre/nope');
    expect(await screen.findByText('Такой страницы нет')).toBeInTheDocument();
  });
});
