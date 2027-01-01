import { commonResources, createI18n } from '@anime-hub/i18n';
import { UiProvider } from '@anime-hub/ui';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { I18nextProvider } from 'react-i18next';
import { createMemoryRouter, RouterProvider } from 'react-router';
import { afterEach, describe, expect, it, vi } from 'vitest';
import site from '../../locales/ru/site.json';
import { routes } from './routes';

const profile = { user_id: 1, display_name: 'Тест', language: 'ru', timezone: 'UTC', status: 'active', referral_code: 'r', created_at: '2026-01-01T00:00:00Z', settings: {} };
const json = (status: number, body: unknown) =>
  Promise.resolve(new Response(JSON.stringify(body), { status, headers: { 'content-type': status < 400 ? 'application/json' : 'application/problem+json' } }));

/** Профиль только на `/v1/me`, остальное 404: экраны за шторкой не получают чужих данных вместо своих. */
const onlyProfile: typeof fetch = (input) => (new URL((input as Request).url).pathname.endsWith('/v1/me') ? json(200, profile) : json(404, { status: 404, title: 'Not found' }));

async function renderAt(path: string, fetchImpl: typeof fetch = () => json(200, profile)) {
  vi.stubGlobal('fetch', fetchImpl);
  const i18n = await createI18n({ ru: { ...commonResources.ru, site } });
  const router = createMemoryRouter(routes, { initialEntries: [path] });
  render(
    <I18nextProvider i18n={i18n}>
      <QueryClientProvider client={new QueryClient()}>
        <UiProvider><RouterProvider router={router} /></UiProvider>
      </QueryClientProvider>
    </I18nextProvider>,
  );
  return router;
}

afterEach(() => vi.unstubAllGlobals());

describe('маршруты сайта', () => {
  it('главная открывается лениво, заголовок из переводов', async () => {
    await renderAt('/');
    expect(await screen.findByRole('heading', { level: 1, name: 'Главная' })).toBeInTheDocument();
  });

  it('экраны-заглушки показывают своё название', async () => {
    await renderAt('/schedule');
    expect(await screen.findByRole('heading', { level: 1, name: 'Расписание' })).toBeInTheDocument();
  });

  it('неизвестный адрес ведёт на главную', async () => {
    const router = await renderAt('/нет-такого');
    expect(await screen.findByRole('heading', { level: 1, name: 'Главная' })).toBeInTheDocument();
    expect(router.state.location.pathname).toBe('/');
  });
});

describe('вход и выход', () => {
  it('в настройках имя из профиля и кнопка выхода', async () => {
    await renderAt('/?settings=account', onlyProfile);
    // Первая загрузка ленивой шторки настроек: на занятой машине она не укладывается в обычную секунду ожидания.
    expect(await screen.findByText('Вы вошли как Тест', {}, { timeout: 5000 })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Выйти' })).toBeInTheDocument();
  });

  it('капсула навигации: разделы по подписям, текущий отмечен', async () => {
    await renderAt('/schedule');
    const nav = await screen.findByRole('navigation', { name: 'Разделы' });
    expect(nav).toBeInTheDocument();
    expect(screen.getByRole('link', { name: 'Расписание' })).toHaveAttribute('aria-current', 'page');
    expect(screen.getByRole('link', { name: 'Дневник' })).not.toHaveAttribute('aria-current');
    expect(screen.getByRole('link', { name: 'Тариф' })).toHaveAttribute('href', '/pro');
  });

  it('включённые функции приходят с профилем: пункт меню есть сразу и без своего запроса', async () => {
    const asked: string[] = [];
    await renderAt('/schedule', (input) => {
      const path = new URL((input as Request).url).pathname.replace('/api', '');
      asked.push(path);
      return path === '/v1/me' ? json(200, { ...profile, features: { recommendations: true, identify: false } }) : json(404, { status: 404, title: 'Not found' });
    });
    await screen.findByRole('navigation', { name: 'Разделы' });
    expect(screen.getByRole('link', { name: 'Рекомендации' })).toBeInTheDocument();
    expect(screen.queryByRole('link', { name: 'Что за аниме' })).toBeNull();
    expect(asked).not.toContain('/v1/me/recommendations/facets');
    expect(asked).not.toContain('/v1/me/identify');
  });

  it('без сессии (401) ведёт на страницу входа и не показывает экран', async () => {
    const assign = vi.fn();
    vi.stubGlobal('location', { ...window.location, assign, origin: window.location.origin });
    await renderAt('/schedule', () => json(401, { title: 'Unauthorized', status: 401 }));
    await vi.waitFor(() => expect(assign).toHaveBeenCalledWith('/login.html'));
    expect(screen.queryByRole('heading', { level: 1, name: 'Расписание' })).toBeNull();
  });

  it('страница тайтла открыта гостю: без сессии свой каркас с «Войти», на вход не уводит', async () => {
    const assign = vi.fn();
    vi.stubGlobal('location', { ...window.location, assign, origin: window.location.origin });
    const card = { title: { id: 5, name: 'Врата Штейна', slug: 'steins-gate', name_orig: 'Steins;Gate', release_status: 'released', episodes_aired: 24, genres: [], links: [], upcoming: [], sources: [] }, entry: null, dub_subscribed: false, dub_subscription_available: false, tags: [], levels: [] };
    await renderAt('/anime/5-steins-gate', (input) => {
      const path = new URL((input as Request).url).pathname;
      if (path.endsWith('/v1/public/titles/5')) return json(200, card);
      if (path.endsWith('/v1/public/titles/5/similar')) return json(200, { items: [] });
      return json(401, { status: 401, title: 'Unauthorized' });
    });
    expect(await screen.findByRole('heading', { level: 1, name: 'Врата Штейна' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Войти' })).toBeInTheDocument();
    expect(screen.queryByRole('navigation', { name: /Разделы/ })).toBeNull();
    expect(assign).not.toHaveBeenCalled();
  });

  it('страница манги тоже открыта гостю: главы, похожая манга, только публичные ручки', async () => {
    const assign = vi.fn();
    vi.stubGlobal('location', { ...window.location, assign, origin: window.location.origin });
    const manga = (id: number, name: string, slug: string) => ({ id, name, slug, name_orig: name, kind: 'manga', year: 1989, release_status: 'released', episodes_aired: 0, episodes_total: null, manga: { chapters_total: 382, volumes_total: 41 }, genres: [], links: [], upcoming: [], sources: [] });
    const paths: string[] = [];
    await renderAt('/manga/7-berserk', (input) => {
      const path = new URL((input as Request).url).pathname.replace('/api', '');
      paths.push(path);
      if (path === '/v1/public/titles/7') return json(200, { title: { ...manga(7, 'Берсерк', 'berserk'), latest_chapter: { number: 386, at: '2026-07-09T12:00:00Z', url: null }, links: [{ provider: 'mangaupdates', url: 'https://www.mangaupdates.com/series/njeqwry' }] }, entry: null, dub_subscribed: false, dub_subscription_available: false, tags: [], levels: [] });
      if (path === '/v1/public/titles/7/similar') return json(200, { items: [manga(8, 'Клеймор', 'claymore')] });
      return json(401, { status: 401, title: 'Unauthorized' });
    });
    expect(await screen.findByRole('heading', { level: 1, name: 'Берсерк' })).toBeInTheDocument();
    expect(await screen.findByRole('heading', { level: 2, name: 'Нравится тем же читателям' })).toBeInTheDocument();
    expect(screen.getByText('386, вышла 9 июля на английском')).toBeInTheDocument();
    expect(screen.getByRole('link', { name: 'MangaUpdates' })).toHaveAttribute('href', 'https://www.mangaupdates.com/series/njeqwry');
    expect(screen.getByRole('link', { name: 'Клеймор' })).toHaveAttribute('href', '/manga/8-claymore');
    expect(screen.getByRole('button', { name: 'Войти' })).toBeInTheDocument();
    expect(assign).not.toHaveBeenCalled();
    expect(paths.filter((x) => x !== '/v1/me' && !x.startsWith('/v1/public/'))).toEqual([]);
  });

  it('главная гостю — лендинг: популярное и тарифы из публичных ручек, личные ручки не трогаются, на вход не уводит', async () => {
    const assign = vi.fn();
    vi.stubGlobal('location', { ...window.location, assign, origin: window.location.origin });
    const paths: string[] = [];
    const brief = { id: 5, name: 'Врата Штейна', slug: 'steins-gate', name_orig: 'Steins;Gate', release_status: 'released', episodes_aired: 24, sources: [] };
    const plan = (code: string, name: string, price: number, rank: number) => ({ code, name, price_stars: price, rank, period_days: price ? 30 : null, features: [] });
    await renderAt('/', (input) => {
      const path = new URL((input as Request).url).pathname.replace('/api', '');
      paths.push(path);
      if (path === '/v1/public/titles/popular') return json(200, { items: [brief] });
      if (path === '/v1/public/plans') return json(200, [plan('free', 'Free', 0, 0), plan('pro', 'Pro', 300, 1)]);
      return json(401, { status: 401, title: 'Unauthorized' });
    });
    expect(await screen.findByRole('heading', { level: 1, name: /Дневник аниме/ })).toBeInTheDocument();
    expect(await screen.findByRole('link', { name: 'Врата Штейна' })).toHaveAttribute('href', '/anime/5-steins-gate');
    expect(await screen.findByRole('button', { name: 'Попробовать Pro' })).toBeInTheDocument();
    expect(screen.queryByRole('heading', { level: 1, name: 'Главная' })).toBeNull();
    expect(assign).not.toHaveBeenCalled();
    expect(paths.filter((p) => p !== '/v1/me' && !p.startsWith('/v1/public/'))).toEqual([]);
  });

  it('сбой API (не 401) — сообщение, а не редирект', async () => {
    const assign = vi.fn();
    vi.stubGlobal('location', { ...window.location, assign, origin: window.location.origin });
    await renderAt('/', () => json(500, { title: 'boom', status: 500 }));
    expect(await screen.findByRole('alert', {}, { timeout: 5000 })).toHaveTextContent('Не удалось загрузить профиль');
    expect(assign).not.toHaveBeenCalled();
  });

  it('выход отправляет POST с защитным заголовком и уходит на страницу входа', async () => {
    const assign = vi.fn();
    vi.stubGlobal('location', { ...window.location, assign, origin: window.location.origin });
    const calls: Request[] = [];
    await renderAt('/?settings=account', (input) => {
      const req = input as Request;
      calls.push(req);
      return req.url.endsWith('/v1/auth/logout') ? Promise.resolve(new Response(null, { status: 204 })) : onlyProfile(input);
    });
    (await screen.findByRole('button', { name: 'Выйти' })).click();
    await vi.waitFor(() => expect(assign).toHaveBeenCalledWith('/login.html'));
    const logout = calls.find((c) => c.url.endsWith('/v1/auth/logout'));
    expect(logout?.method).toBe('POST');
    expect(logout?.headers.get('x-requested-with')).toBe('anime-hub');
  });
});

describe('настройки шторкой', () => {
  it('пункт меню открывает шторку поверх текущего экрана, а закрытие возвращает адрес', async () => {
    const router = await renderAt('/schedule', onlyProfile);
    expect(await screen.findByRole('heading', { level: 1, name: 'Расписание' })).toBeInTheDocument();
    await userEvent.click(screen.getByRole('link', { name: 'Настройки' }));
    const dialog = await screen.findByRole('dialog', { name: 'Настройки' });
    expect(await within(dialog).findByRole('button', { name: 'Тест' })).toBeInTheDocument();
    expect(router.state.location.pathname).toBe('/schedule');
    expect(router.state.location.search).toBe('?settings=1');
    // экран остаётся под шторкой (для скринридера он скрыт, пока шторка открыта)
    expect(screen.getByRole('heading', { level: 1, name: 'Расписание', hidden: true })).toBeInTheDocument();
    await userEvent.click(within(dialog).getByRole('button', { name: 'Закрыть' }));
    await vi.waitFor(() => expect(screen.queryByRole('dialog', { name: 'Настройки' })).not.toBeInTheDocument());
    expect(router.state.location.search).toBe('');
  });

  it('ссылка ?settings=1 открывает шторку над нужным экраном (расписание), другие параметры сохраняются', async () => {
    const router = await renderAt('/schedule?day=mon&settings=1', onlyProfile);
    expect(await screen.findByRole('dialog', { name: 'Настройки' })).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Закрыть' }));
    await vi.waitFor(() => expect(router.state.location.search).toBe('?day=mon'));
  });

  it('меню «Ещё» (узкий экран): остальные разделы с подписями и тариф; переход закрывает меню, настройки открываются вместо него', async () => {
    const router = await renderAt('/schedule', onlyProfile);
    expect(await screen.findByRole('heading', { level: 1, name: 'Расписание' })).toBeInTheDocument();
    await userEvent.click(screen.getByRole('link', { name: 'Ещё' }));
    const dialog = await screen.findByRole('dialog', { name: 'Ещё' });
    expect(router.state.location.search).toBe('?menu=1');
    // главные разделы стоят внизу на прежних местах, над ними — остальные
    for (const name of ['Главная', 'Дневник', 'Расписание', 'Каталог']) expect(within(dialog).getByRole('link', { name })).toBeInTheDocument();
    for (const name of ['Статистика', 'Друзья', 'Профиль', 'Тариф', 'Настройки']) expect(within(dialog).getByRole('link', { name })).toBeInTheDocument();
    await userEvent.click(within(dialog).getByRole('link', { name: 'Настройки' }));
    expect(await screen.findByRole('dialog', { name: 'Настройки' })).toBeInTheDocument();
    expect(router.state.location.search).toBe('?settings=1');
    await router.navigate('/schedule?menu=1');
    await userEvent.click(within(await screen.findByRole('dialog', { name: 'Ещё' })).getByRole('link', { name: 'Статистика' }));
    await vi.waitFor(() => expect(router.state.location.pathname).toBe('/stats'));
    expect(router.state.location.search).toBe('');
    await vi.waitFor(() => expect(screen.queryByRole('dialog', { name: 'Ещё' })).not.toBeInTheDocument());
    // открыт раздел из меню — на узком экране подсвечена кнопка «Ещё»
    expect(screen.getByRole('link', { name: 'Ещё' })).toHaveAttribute('data-current', 'true');
  });

  it('телефон: раздел открывается поверх списка, «Назад» возвращает к списку, а из вложенного экрана — в раздел', async () => {
    const router = await renderAt('/schedule?settings=1', onlyProfile);
    await userEvent.click(await screen.findByRole('button', { name: 'Внешний вид' }, { timeout: 5000 }));
    expect(await screen.findByRole('dialog', { name: 'Внешний вид' })).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Маскот на фоне' }));
    expect(await screen.findByRole('dialog', { name: 'Маскот' })).toBeInTheDocument();
    expect(router.state.location.search).toBe('?settings=mascot');
    await userEvent.click(screen.getByRole('button', { name: 'Назад' }));
    expect(await screen.findByRole('dialog', { name: 'Внешний вид' })).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Назад' }));
    expect(await screen.findByRole('dialog', { name: 'Настройки' })).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Назад' })).toBeNull();
    expect(router.state.location.search).toBe('?settings=1');
  });

  it('пришли в раздел по ссылке: «Назад» ведёт к списку, а не из настроек', async () => {
    const router = await renderAt('/schedule?settings=subs', onlyProfile);
    await userEvent.click(await screen.findByRole('button', { name: 'Назад' }));
    expect(router.state.location.search).toBe('?settings=notify');
    await userEvent.click(screen.getByRole('button', { name: 'Назад' }));
    expect(router.state.location.search).toBe('?settings=1');
    expect(router.state.location.pathname).toBe('/schedule');
  });

  it('шторка «Как меня видят» открывается из настроек и закрывается, не закрывая их', async () => {
    const router = await renderAt('/schedule?settings=privacy', onlyProfile);
    await userEvent.click(await screen.findByRole('button', { name: 'Кто видит мой дневник' }, { timeout: 5000 }));
    const sheet = await screen.findByRole('dialog', { name: 'Как меня видят' });
    await userEvent.click(within(sheet).getByRole('button', { name: 'Закрыть' }));
    expect(await screen.findByRole('dialog', { name: 'Приватность и голос' })).toBeInTheDocument();
    expect(router.state.location.search).toBe('?settings=privacy');
  });

  it('широкая шторка: список разделов рядом с разделом, разделы сменяются в одной записи истории', async () => {
    vi.stubGlobal('matchMedia', (query: string) => ({ matches: query.includes('min-width: 66rem'), media: query, addEventListener() {}, removeEventListener() {}, addListener() {}, removeListener() {}, dispatchEvent: () => false }));
    const router = await renderAt('/schedule?settings=1', onlyProfile);
    const nav = await screen.findByRole('navigation', { name: 'Разделы настроек' }, { timeout: 5000 });
    expect(within(nav).getByRole('link', { name: 'Аккаунт и вход' })).toHaveAttribute('aria-current', 'page');
    await userEvent.click(within(nav).getByRole('link', { name: 'Внешний вид' }));
    expect(await screen.findByRole('heading', { level: 2, name: 'Внешний вид' })).toBeInTheDocument();
    // маскот здесь же, отдельного экрана для него нет
    expect(screen.getByRole('radio', { name: 'Рэй' })).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Назад' })).toBeNull();
    expect(router.state.historyAction).toBe('REPLACE');
  });

  it('старый адрес /settings ведёт на главную с открытой шторкой', async () => {
    const router = await renderAt('/settings', onlyProfile);
    expect(await screen.findByRole('dialog', { name: 'Настройки' })).toBeInTheDocument();
    expect(router.state.location.pathname).toBe('/');
  });
});
