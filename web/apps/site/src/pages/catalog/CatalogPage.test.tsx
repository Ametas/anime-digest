import { commonResources, createI18n } from '@anime-hub/i18n';
import { UiProvider } from '@anime-hub/ui';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render, screen, within } from '@testing-library/react';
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
  '/v1/public/shelves?media=anime': { seasons: years, genres: [ref('fantasy', 'Фэнтези'), ref('drama', 'Драма')], fresh: years.slice(0, 1), franchises: [ref('7-titans', 'Титаны')] },
  '/v1/public/shelf?address=anime%2Fseason%2Fwinter-2027': shelf({ kind: 'season', slug: 'winter-2027', title: 'Аниме зимы 2027', caption: '87 премьер' }),
  '/v1/public/shelf?address=anime%2Fgenre%2Ffantasy': shelf({ kind: 'genre', slug: 'fantasy', title: 'Фэнтези: лучшее аниме', caption: '2 из 900', total: 900 }),
  '/v1/public/shelf?address=anime': shelf({ title: 'Каталог аниме' }),
  '/v1/public/shelf?address=anime%2Ffranchise%2F7-old': shelf({ kind: 'franchise', slug: '7-titans', title: 'Титаны', caption: 'порядок просмотра: 1 часть', approximate: true, items: [{ ...item(1, 'Титаны'), side: false }, { ...item(2, 'Спецвыпуск'), side: true }] }),
};

function Where() {
  return <output data-testid="where">{useLocation().pathname}</output>;
}

async function open(path: string) {
  vi.stubGlobal('fetch', async (input: RequestInfo | URL) => {
    const url = new URL((input as Request).url);
    const hit = answers[url.pathname.replace('/api', '') + url.search];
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
  it('сезон: подпись, карточки с датой премьеры и соседние сезоны, без лишних блоков', async () => {
    await open('/anime/season/winter-2027/');
    expect(await screen.findByRole('heading', { level: 1, name: /Аниме зимы 2027/ })).toBeInTheDocument();
    expect(document.title).toBe('Аниме зимы 2027');
    expect(screen.getByText('87 премьер')).toBeInTheDocument();
    expect(screen.getAllByText('Премьера 7 января')).toHaveLength(2);
    expect(screen.getByRole('link', { name: 'Фрирен' })).toHaveAttribute('href', '/anime/1-t-1');
    const seasons = await screen.findByRole('navigation', { name: 'Сезоны' });
    expect(within(seasons).getByRole('link', { name: 'Зима 2027' })).toHaveAttribute('aria-current', 'page');
    expect(within(seasons).getAllByRole('link')).toHaveLength(12);
    await userEvent.click(within(seasons).getByRole('button', { name: 'Ещё 2' }));
    expect(within(seasons).getAllByRole('link')).toHaveLength(14);
    expect(screen.queryByRole('navigation', { name: 'Жанры и темы' })).toBeNull();
    expect(await screen.findByRole('link', { name: 'Каталог аниме' })).toHaveAttribute('href', '/anime');
  });

  it('жанр: места по порядку, сколько всего и соседние жанры', async () => {
    await open('/anime/genre/fantasy');
    const list = await screen.findByRole('list', { name: 'Фэнтези: лучшее аниме' });
    expect(within(list).getByText('2')).toBeInTheDocument();
    expect(screen.getByText('2 из 900')).toBeInTheDocument();
    expect(screen.getByRole('link', { name: 'Драма' })).toHaveAttribute('href', '/anime/genre/drama');
  });

  it('раздел: сезоны и жанры сверху; выключенной манги нет', async () => {
    await open('/anime');
    expect(await screen.findByRole('heading', { name: 'Сейчас популярно' })).toBeInTheDocument();
    expect(await screen.findByRole('navigation', { name: 'Жанры и темы' })).toBeInTheDocument();
    expect(screen.queryByRole('link', { name: 'Каталог манги' })).toBeNull();
  });

  it('франшиза: основная история отдельно от дополнительного, чужое слово в адресе меняется на настоящее', async () => {
    await open('/anime/franchise/7-old');
    await vi.waitFor(() => expect(screen.getByTestId('where')).toHaveTextContent('/anime/franchise/7-titans'));
    // новый адрес не запрашивали: заглушка на него ответила бы 404
    const main = await screen.findByRole('list', { name: 'Основная история' });
    expect(within(main).getByRole('link', { name: 'Титаны' })).toBeInTheDocument();
    expect(screen.getByText('деление приблизительное')).toBeInTheDocument();
    expect(within(screen.getByRole('list', { name: 'Спецвыпуски и побочные истории' })).getByRole('link', { name: 'Спецвыпуск' })).toBeInTheDocument();
  });

  it('незнакомый жанр — «такой страницы нет», а не вечная загрузка', async () => {
    await open('/anime/genre/nope');
    expect(await screen.findByText('Такой страницы нет')).toBeInTheDocument();
  });
});
