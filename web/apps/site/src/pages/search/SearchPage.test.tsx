import { commonResources, createI18n } from '@anime-hub/i18n';
import { UiProvider } from '@anime-hub/ui';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { I18nextProvider } from 'react-i18next';
import { MemoryRouter, Route, Routes, useLocation } from 'react-router';
import { afterEach, describe, expect, it, vi } from 'vitest';
import site from '../../../locales/ru/site.json';
import { CatalogPage } from '../catalog';
import { SearchPage } from '.';

const item = (id: number, name: string, status?: string) => ({
  title: { id, name, name_orig: name, slug: `t-${id}`, kind: 'tv', year: 2027, release_status: 'released', episodes_aired: 12, sources: [] }, aired_on: '2027-01-07', genres: [], side: false, status,
});
const genre = (slug: string, name: string) => ({ slug, name, titles: 40, group: 'genre' });

async function open(path: string) {
  const asked: string[] = [];
  let planned = false;
  vi.stubGlobal('fetch', async (input: RequestInfo | URL) => {
    const req = input as Request;
    const url = new URL(req.url);
    const q = url.searchParams;
    const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status, headers: { 'content-type': status < 400 ? 'application/json' : 'application/problem+json' } });
    const route = `${req.method} ${url.pathname.replace('/api', '')}`;
    if (route === 'GET /v1/me/profile' || route === 'GET /v1/me') return json({ features: {} });
    if (route === 'GET /v1/catalog/sources') return json({ default_source: 'shikimori', manga: true, sources: [{ code: 'shikimori', name: 'Shikimori', manga: true }] });
    if (route === 'GET /v1/public/shelves') return json({ seasons: [], genres: q.get('media') === 'manga' ? [genre('drama', 'Драма')] : [genre('fantasy', 'Фэнтези'), genre('drama', 'Драма')], fresh: [], years: { from: 1980, to: 2027 } });
    if (route === 'POST /v1/me/diary/entries') { planned = true; return json({ created: true, entry: { status: 'planned' } }, 201); }
    if (route === 'GET /v1/catalog/selection') {
      asked.push(`${q.get('media')}|${q.get('genres')}|${q.get('period')}|${q.get('offset')}`);
      const picked = q.get('genres') !== '';
      if (q.get('offset') === '2') return json({ title: 'x', caption: '3 тайтла', total: 3, approximate: false, items: [item(3, 'Монстр')] });
      return json({ title: 'x', caption: picked ? '2 тайтла' : '3 тайтла', total: picked ? 2 : 3, approximate: false, items: [item(1, 'Фрирен', 'watching'), item(2, 'Берсерк', planned ? 'planned' : undefined)] });
    }
    if (route === 'GET /v1/catalog/source-search') return json({ source: 'catalog', status: 'ok', retryable: false, page: 1, has_more: false, cached: false, franchises: [], items: [{ source: 'catalog', external_id: '9', title_id: 9, display_name: 'Наруто', names: [], can_add: true }] });
    return json({ status: 404, code: 'not_found', type: 'x', title: 'x' }, 404);
  });
  const i18n = await createI18n({ ru: { ...commonResources.ru, site } });
  const Where = () => { const { pathname, search } = useLocation(); return <output data-testid="where">{pathname + search}</output>; };
  render(
    <I18nextProvider i18n={i18n}>
      <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
        <UiProvider><MemoryRouter initialEntries={[path]}><Routes><Route path="/search" element={<SearchPage />} /><Route path="*" element={<CatalogPage />} /></Routes><Where /></MemoryRouter></UiProvider>
      </QueryClientProvider>
    </I18nextProvider>,
  );
  return asked;
}

const where = () => screen.getByTestId('where').textContent;
afterEach(() => vi.unstubAllGlobals());

describe('каталог вошедшего', () => {
  it('пока строка пуста — популярное: статус или «В дневник» на карточке, нажатие открывает шторку, список продолжается', async () => {
    await open('/search');
    expect(screen.getByRole('heading', { level: 1, name: 'Каталог' })).toBeInTheDocument();
    const list = await screen.findByRole('list', { name: 'Сейчас популярно' });
    expect(within(list).getByText('Смотрю')).toBeInTheDocument();
    await userEvent.click(within(list).getByRole('button', { name: 'Добавить в дневник: Берсерк' }));
    expect(await within(list).findByText('В планах')).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Показать ещё' }));
    expect(await screen.findByRole('button', { name: 'Монстр' })).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Показать ещё' })).toBeNull();
    await userEvent.click(screen.getByRole('button', { name: 'Фрирен' }));
    expect(where()).toBe('/search?title=1');
  });

  it('условия остаются в этом же экране, сброс их убирает; источники нужны только поиску', async () => {
    const asked = await open('/search');
    await userEvent.click(await screen.findByRole('button', { name: 'Жанры' }));
    expect(screen.queryByRole('button', { name: 'Shikimori' })).toBeNull();
    await userEvent.click(screen.getByRole('button', { name: 'Фэнтези' }));
    await userEvent.click(screen.getByRole('button', { name: 'Показать' }));
    expect(where()).toBe('/search?genres=fantasy');
    expect(await screen.findByText('2 тайтла')).toBeInTheDocument();
    expect(asked).toContain('anime|fantasy||0');
    await userEvent.click(screen.getByRole('link', { name: 'Сбросить' }));
    expect(where()).toBe('/search');

    await userEvent.type(screen.getByRole('searchbox', { name: 'Поиск тайтлов' }), 'наруто');
    expect(await screen.findByText('Наруто')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Shikimori' })).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Жанры' })).toBeNull();
  });

  it('жанра в этом разделе нет — условие отпадает', async () => {
    const asked = await open('/search?media=manga&genres=fantasy,drama');
    await vi.waitFor(() => expect(asked).toEqual(['manga|drama||0']));
    expect(await screen.findByRole('button', { name: 'Драма' })).toBeInTheDocument();
  });

  it('раздел и подборка открытого каталога у вошедшего открываются здесь же', async () => {
    await open('/manga?genres=drama');
    await vi.waitFor(() => expect(where()).toBe('/search?media=manga&genres=drama'));
  });
});
