import { commonResources, createI18n } from '@anime-hub/i18n';
import { UiProvider } from '@anime-hub/ui';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { I18nextProvider } from 'react-i18next';
import { MemoryRouter } from 'react-router';
import { afterEach, describe, expect, it, vi } from 'vitest';
import site from '../../../locales/ru/site.json';
import { GuestHome } from './GuestHome';

const brief = (id: number, name: string, slug: string, orig: string) => ({ id, name, slug, name_orig: orig, release_status: 'released', episodes_aired: 12, sources: [] });

async function renderHome() {
  const paths: string[] = [];
  vi.stubGlobal('fetch', async (input: RequestInfo | URL) => {
    const url = new URL((input as Request).url);
    const path = url.pathname.replace('/api', '');
    paths.push(path);
    const ok = (body: unknown) => new Response(JSON.stringify(body), { status: 200, headers: { 'content-type': 'application/json' } });
    if (path === '/v1/public/titles/popular') return ok({ items: [brief(1, 'Ковбой Бибоп', 'cowboy-bebop', 'Cowboy Bebop'), brief(2, 'Монстр', 'monster', 'Monster')] });
    if (path === '/v1/public/titles/search') {
      const q = url.searchParams.get('q') ?? '';
      return ok({ items: q.startsWith('monst') ? [brief(2, 'Монстр', 'monster', 'Monster'), brief(3, 'Монстры', 'monsters', 'Monsters')] : [] });
    }
    if (path === '/v1/public/plans') return ok([{ code: 'free', name: 'Free', price_stars: 0, rank: 0, features: [{ key: 'diary_entries', kind: 'limit', enabled: true, limit: 500, period: 'total' }] }]);
    return new Response('{}', { status: 401, headers: { 'content-type': 'application/problem+json' } });
  });
  const i18n = await createI18n({ ru: { ...commonResources.ru, site } });
  render(
    <I18nextProvider i18n={i18n}>
      <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
        <UiProvider><MemoryRouter><GuestHome /></MemoryRouter></UiProvider>
      </QueryClientProvider>
    </I18nextProvider>,
  );
  return paths;
}

afterEach(() => vi.unstubAllGlobals());

describe('гостевая главная', () => {
  it('разделы по заголовкам, тарифы из публичной ручки, вход — на страницу входа', async () => {
    const assign = vi.fn();
    vi.stubGlobal('location', { ...window.location, assign, origin: window.location.origin });
    const paths = await renderHome();
    for (const name of ['Каталог', 'Всё про ваше аниме в одном месте', 'Живёт в Telegram', 'Перенесите список за минуту', 'Тарифы', 'Вопросы']) {
      expect(screen.getByRole('heading', { level: 2, name })).toBeInTheDocument();
    }
    expect(await screen.findByRole('button', { name: 'Начать бесплатно' })).toBeInTheDocument();
    await userEvent.click(screen.getAllByRole('button', { name: 'Войти через Telegram' })[0]!);
    expect(assign).toHaveBeenCalledWith('/login.html');
    expect(paths.every((p) => p.startsWith('/v1/public/'))).toBe(true);
  });

  it('поле ищет по всему каталогу через публичную ручку, пустое — снова популярное', async () => {
    const paths = await renderHome();
    expect(await screen.findByRole('link', { name: 'Ковбой Бибоп' })).toBeInTheDocument();
    const field = screen.getByRole('searchbox', { name: 'Поиск по каталогу' });
    await userEvent.type(field, 'monst');
    // «Монстры» нет среди популярного: значит, ответ пришёл из поиска по каталогу, а не из фильтра показанного
    expect(await screen.findByRole('link', { name: 'Монстры' })).toBeInTheDocument();
    expect(screen.queryByRole('link', { name: 'Ковбой Бибоп' })).toBeNull();
    expect(paths.filter((p) => p === '/v1/public/titles/search')).toHaveLength(1);
    await userEvent.clear(field);
    await userEvent.type(field, 'ёж');
    expect(await screen.findByText(/Ничего не нашли по «ёж»/)).toBeInTheDocument();
    expect(screen.queryByText(/после входа/)).toBeNull();
    await userEvent.clear(field);
    expect(await screen.findByRole('link', { name: 'Ковбой Бибоп' })).toBeInTheDocument();
  });

  it('пример дневника: ±1 серия меняет счётчик и подсказку, у конца сезона — продолжение', async () => {
    await renderHome();
    expect(screen.getByText('6 / 12')).toBeInTheDocument();
    const more = screen.getByRole('button', { name: 'Серией больше' });
    await userEvent.click(more);
    expect(screen.getByText('7 / 12')).toBeInTheDocument();
    expect(screen.getByText('Сегодня в 18:30 — 8 серия')).toBeInTheDocument();
    for (let i = 0; i < 5; i++) await userEvent.click(more);
    expect(screen.getByText('Сезон досмотрен — 2 сезон в июле')).toBeInTheDocument();
    expect(more).toBeDisabled();
  });

  it('пример дневника: быстрые клики вниз до нуля и обратно не размножают счётчик', async () => {
    await renderHome();
    const less = screen.getByRole('button', { name: 'Серией меньше' });
    const more = screen.getByRole('button', { name: 'Серией больше' });
    for (let i = 0; i < 6; i++) await userEvent.click(less);
    expect(screen.getByText('0 / 12')).toBeInTheDocument();
    // раньше ключ счётчика (номер серии) совпадал с ключом искр (число кликов), и React оставлял лишние копии
    for (let i = 0; i < 4; i++) await userEvent.click(more);
    expect(screen.getAllByText(/^\d+ \/ 12$/)).toHaveLength(1);
    expect(screen.getByText('4 / 12')).toBeInTheDocument();
  });

  it('вкладки возможностей: подбор меняет порядок по тону, маскот отвечает выбранным характером', async () => {
    await renderHome();
    await userEvent.click(screen.getByRole('tab', { name: 'Подбор' }));
    await userEvent.click(screen.getByRole('radio', { name: 'Полегче' }));
    const first = screen.getAllByRole('listitem').find((li) => li.textContent?.includes('Почему:'));
    expect(first).toHaveTextContent('Девочка, покорившая время');
    await userEvent.click(screen.getByRole('tab', { name: 'Маскот' }));
    expect(screen.getByText(/Сделаю вид, что не заметила/)).toBeInTheDocument();
  });
});
