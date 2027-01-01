import { commonResources, createI18n } from '@anime-hub/i18n';
import { UiProvider } from '@anime-hub/ui';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { I18nextProvider } from 'react-i18next';
import { MemoryRouter, Route, Routes, useLocation } from 'react-router';
import { afterEach, describe, expect, it, vi } from 'vitest';
import site from '../../../locales/ru/site.json';
import { CharacterPage } from '../character';
import { TitlePage } from '.';

const brief = (id: number, name: string, slug: string, extra: object = {}) => ({ id, name, slug, name_orig: name, release_status: 'released', episodes_aired: 12, episodes_total: 12, kind: 'tv', year: 2018, score: 8, sources: [], ...extra });
const title = {
  ...brief(5, 'Врата Штейна', 'steins-gate', { name_orig: 'Steins;Gate', year: 2011, episodes_total: 24, episodes_aired: 24, score: 9.1 }),
  description: 'Окабэ Ринтаро собирает «телефонную микроволновку».', genres: ['Фантастика', 'Триллер'], links: [{ provider: 'shikimori', url: 'https://shikimori.io/animes/9253' }],
  upcoming: [], franchise_id: 7, aired_on: '2011-04-06', duration_min: 24, age_rating: 'pg_13', other_names: ['Врата Штайнера', 'シュタインズ・ゲート'], sources: [{ code: 'shikimori', name: 'Shikimori' }],
};
const card = { title, entry: null, dub_subscribed: false, dub_subscription_available: false, tags: [{ key: 'time', ru: 'путешествия во времени', level: null }], levels: [{ key: 'drama', ru: 'Драма', level: 3 }] };
const entry = { title: brief(5, 'Врата Штейна', 'steins-gate'), status: 'watching', progress: 14, rating: null, updated_at: '2026-01-01T00:00:00Z', completed_now: false };
const franchise = (mainOnly: boolean) => ({
  approximate: false, entries: [], hidden: mainOnly ? 1 : 0, id: 7, main_only: mainOnly, name: 'Врата Штейна', titles_total: 2,
  titles: [
    { id: 5, name: 'Врата Штейна', slug: 'steins-gate', kind: 'tv', year: 2011 },
    ...(mainOnly ? [] : [{ id: 8, name: 'Петля Полиомании', slug: 'oukoubakko', kind: 'ova', year: 2012 }]),
    { id: 6, name: 'Врата Штейна 0', slug: 'steins-gate-0', kind: 'tv', year: 2018 },
  ],
});

const heroes = [
  { id: 71, name: 'Ринтаро Окабэ', image_url: null, voices: [{ id: 1, name: 'Мамору Мияно' }] },
  { id: 72, name: 'Курису Макисэ', image_url: null, voices: [] },
];
const okabe = {
  id: 71, name: 'Ринтаро Окабэ', name_orig: 'Rintarou Okabe', name_ja: '岡部 倫太郎', slug: 'rintarou-okabe', image_url: null, description: 'Безумный учёный.',
  titles: [brief(5, 'Врата Штейна', 'steins-gate')],
  voices: [{ id: 1, name: 'Мамору Мияно', name_ja: '宮野 真守', image_url: null, title_ids: [5], roles: [{ character_id: 80, name: 'Лайт Ягами', image_url: null, title: brief(12, 'Тетрадь смерти', 'death-note') }] }],
};

function fakeApi(inDiary: boolean, guest = false, extra: object = {}) {
  const calls: { method: string; path: string; query: string }[] = [];
  vi.stubGlobal('fetch', async (input: RequestInfo | URL) => {
    const req = input as Request;
    const url = new URL(req.url);
    const path = url.pathname.replace('/api', '');
    calls.push({ method: req.method, path, query: url.search });
    const ok = (body: unknown) => new Response(JSON.stringify(body), { status: 200, headers: { 'content-type': 'application/json' } });
    const missing = () => new Response('{}', { status: 404, headers: { 'content-type': 'application/problem+json' } });
    const unauthorized = () => new Response(JSON.stringify({ status: 401, title: 'Unauthorized', type: 'x', code: 'unauthorized' }), { status: 401, headers: { 'content-type': 'application/problem+json' } });
    if (path === '/v1/public/titles/5/answers') return ok({ items: [{ question: 'С чего начать смотреть «Врата Штейна»?', answer: 'С него и начинать.' }] });
    if (path === '/v1/public/titles/5/characters') return ok({ items: heroes });
    if (path === '/v1/public/characters/71') return ok(okabe);
    if (path.startsWith('/v1/public/characters/')) return missing();
    if (guest) {
      if (path === '/v1/me') return unauthorized();
      if (path === '/v1/public/titles/5') return ok(card);
      if (path === '/v1/public/titles/5/similar') return ok({ items: [brief(11, 'Монстр', 'monster', { year: 2004 })] });
      if (path === '/v1/public/franchises/7') return ok(franchise(url.searchParams.get('main_only') !== 'false'));
      return unauthorized();
    }
    if (path === '/v1/catalog/titles/5') return ok({ ...card, ...extra });
    if (path === '/v1/catalog/titles/5/similar') return ok({ page: '5-steins-gate', items: [brief(11, 'Монстр', 'monster', { year: 2004 })] });
    if (path === '/v1/me/diary/franchises/7') return ok(franchise(url.searchParams.get('main_only') === 'true'));
    if (path === '/v1/me/diary/entries/5') return inDiary ? ok(entry) : missing();
    if (path === '/v1/me') return ok({ user_id: 1, timezone: 'UTC' });
    return missing();
  });
  return calls;
}

function Where() {
  return <output data-testid="where">{useLocation().pathname}</output>;
}

async function renderAt(path: string) {
  const i18n = await createI18n({ ru: { ...commonResources.ru, site } });
  return render(
    <I18nextProvider i18n={i18n}>
      <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
        <UiProvider>
          <MemoryRouter initialEntries={[path]}>
            <Routes><Route path="/anime/:ref" element={<TitlePage />} /><Route path="/character/:ref" element={<CharacterPage />} /></Routes>
            <Where />
          </MemoryRouter>
        </UiProvider>
      </QueryClientProvider>
    </I18nextProvider>,
  );
}

afterEach(() => vi.unstubAllGlobals());

describe('страница тайтла', () => {
  it('заголовок с сервера остаётся, а при уходе вкладка называется как сайт', async () => {
    fakeApi(false);
    const full = 'Врата Штейна (2011) — аниме-сериал, 24 серии';
    document.title = full;
    const page = await renderAt('/anime/5-steins-gate');
    await screen.findByRole('heading', { level: 1, name: 'Врата Штейна' });
    expect(document.title).toBe(full);
    page.unmount();
    expect(document.title).toBe('Neksa');
  });

  it('мнение маскота: на широком экране открыто, на телефоне раскрывается нажатием', async () => {
    const opinion = { opinion: { mascot: 'aya', text: 'Микроволновка отправляет сообщения, и это лучшая часть.' } };
    fakeApi(false, false, opinion);
    const wide = await renderAt('/anime/5-steins-gate');
    const block = await screen.findByRole('region', { name: /Мнение Аи/ });
    expect(within(block).getByText(opinion.opinion.text)).toBeInTheDocument();
    expect(await within(block).findByRole('link', { name: 'Монстр' })).toHaveAttribute('href', '/anime/11-monster');
    expect(within(block).queryByRole('button')).not.toBeInTheDocument();
    wide.unmount();

    vi.stubGlobal('matchMedia', (media: string) => ({ media, matches: media.includes('52rem'), addEventListener: () => {}, removeEventListener: () => {} }));
    await renderAt('/anime/5-steins-gate');
    const quote = await screen.findByRole('region', { name: /Мнение Аи/ });
    // текст в разметке целиком и до раскрытия
    expect(within(quote).getByText(opinion.opinion.text)).toBeInTheDocument();
    expect(within(quote).queryByRole('link')).not.toBeInTheDocument();
    await userEvent.click(within(quote).getByRole('button', { name: 'Показать мнение целиком', expanded: false }));
    expect(await within(quote).findByRole('link', { name: 'Монстр' })).toBeInTheDocument();
    await userEvent.click(within(quote).getByRole('button', { name: 'Свернуть мнение', expanded: true }));
    expect(within(quote).queryByRole('link')).not.toBeInTheDocument();
  });

  it('мнения нет — нет и блока', async () => {
    fakeApi(false);
    await renderAt('/anime/5-steins-gate');
    await screen.findByRole('heading', { level: 1, name: 'Врата Штейна' });
    expect(screen.queryByRole('region', { name: /Мнение/ })).not.toBeInTheDocument();
  });

  it('показывает героя, описание, жанры, уровни и подробности; адрес с неверным словом заменяется каноническим', async () => {
    fakeApi(false);
    await renderAt('/anime/5-wrong-word');
    expect(await screen.findByRole('heading', { level: 1, name: 'Врата Штейна' })).toBeInTheDocument();
    expect(screen.getByText('Steins;Gate')).toBeInTheDocument();
    await vi.waitFor(() => expect(screen.getByTestId('where')).toHaveTextContent('/anime/5-steins-gate'));
    expect(document.title).toBe('Врата Штейна 2011');
    expect(screen.getByText('Окабэ Ринтаро собирает «телефонную микроволновку».')).toBeInTheDocument();
    const answers = await screen.findByRole('region', { name: 'Коротко о главном' });
    expect(within(answers).getByRole('heading', { level: 3, name: 'С чего начать смотреть «Врата Штейна»?' })).toBeInTheDocument();
    expect(within(answers).getByText('С него и начинать.')).toBeInTheDocument();
    expect(screen.getByText('Фантастика')).toBeInTheDocument();
    expect(screen.getByText('путешествия во времени')).toBeInTheDocument();
    expect(screen.getByText('24 минуты')).toBeInTheDocument();
    expect(screen.getByText('13+')).toBeInTheDocument();
    expect(screen.getByText('Врата Штайнера · シュタインズ・ゲート')).toBeInTheDocument();
    expect(screen.getByRole('link', { name: 'Shikimori' })).toHaveAttribute('href', 'https://shikimori.io/animes/9253');
    // тайтла нет в дневнике — кнопка добавления
    expect(await screen.findByRole('button', { name: 'В дневник' })).toBeInTheDocument();
  });

  it('у записи дневника — компактная панель: статус, серии и оценка', async () => {
    fakeApi(true);
    await renderAt('/anime/5-steins-gate');
    const panel = await screen.findByRole('region', { name: 'Запись в дневнике' });
    expect(within(panel).getByRole('radio', { name: 'Смотрю' })).toBeChecked();
    expect(within(panel).getByRole('button', { name: /14 \/ 12: выбрать серию/ })).toBeInTheDocument();
  });

  it('франшиза по порядку: ссылки на страницы, текущий отмечен, переключатель показывает побочные; «С этим смотрят» — ссылки', async () => {
    const calls = fakeApi(false);
    await renderAt('/anime/5-steins-gate');
    const rail = await screen.findByRole('group', { name: 'Франшиза по порядку' });
    expect(within(rail).getByRole('link', { name: 'Врата Штейна 0' })).toHaveAttribute('href', '/anime/6-steins-gate-0');
    expect(within(rail).getByRole('link', { name: 'Врата Штейна' })).toHaveAttribute('aria-current', 'page');
    expect(within(rail).queryByRole('link', { name: 'Петля Полиомании' })).toBeNull();
    await userEvent.click(screen.getByRole('switch', { name: 'Только основная история' }));
    // лента перерисовывается с новым составом
    expect(await screen.findByRole('link', { name: 'Петля Полиомании' })).toHaveAttribute('href', '/anime/8-oukoubakko');
    expect(calls.some((c) => c.path === '/v1/me/diary/franchises/7' && c.query.includes('main_only=false'))).toBe(true);
    const similar = await screen.findByRole('group', { name: 'С этим смотрят' });
    expect(within(similar).getByRole('link', { name: 'Монстр' })).toHaveAttribute('href', '/anime/11-monster');
    expect(screen.getByRole('link', { name: 'Все похожие' })).toHaveAttribute('href', '/anime/like/5-steins-gate');
  });

  it('главные герои: нажатие открывает персонажа, описание закрыто до нажатия, роль сэйю ведёт на аниме', async () => {
    fakeApi(false, true);
    await renderAt('/anime/5-steins-gate');
    const rail = await screen.findByRole('group', { name: 'Главные герои' });
    expect(within(rail).getByText('Мамору Мияно')).toBeInTheDocument();
    await userEvent.click(within(rail).getByRole('button', { name: 'Ринтаро Окабэ' }));
    const sheet = await screen.findByRole('dialog', { name: 'Ринтаро Окабэ' });
    expect(await within(sheet).findByText('岡部 倫太郎')).toBeInTheDocument();
    expect(within(sheet).getByText('В аниме: Врата Штейна')).toBeInTheDocument();
    expect(within(sheet).queryByText('Безумный учёный.')).not.toBeInTheDocument();
    await userEvent.click(within(sheet).getByRole('button', { name: 'Описание, возможны спойлеры' }));
    expect(within(sheet).getByText('Безумный учёный.')).toBeInTheDocument();
    expect(within(sheet).getByRole('link', { name: 'Лайт Ягами, Тетрадь смерти' })).toHaveAttribute('href', '/anime/12-death-note');
    expect(within(sheet).getByRole('link', { name: 'Страница персонажа' })).toHaveAttribute('href', '/character/71-rintarou-okabe');
    await userEvent.click(within(sheet).getByRole('button', { name: 'Закрыть' }));
    await vi.waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());
  });

  it('ссылка на персонажа сразу открывает шторку', async () => {
    fakeApi(false);
    await renderAt('/anime/5-steins-gate?character=71');
    expect(await screen.findByRole('dialog', { name: 'Ринтаро Окабэ' })).toBeInTheDocument();
  });

  it('страница персонажа открыта гостю, адрес без слова становится полным', async () => {
    fakeApi(false, true);
    await renderAt('/character/71');
    expect(await screen.findByRole('heading', { level: 1, name: 'Ринтаро Окабэ' })).toBeInTheDocument();
    expect(screen.getByRole('link', { name: 'Врата Штейна' })).toHaveAttribute('href', '/anime/5-steins-gate');
    expect(screen.queryByText('Безумный учёный.')).not.toBeInTheDocument();
    await vi.waitFor(() => expect(screen.getByTestId('where')).toHaveTextContent('/character/71-rintarou-okabe'));
    expect(document.title).toBe('Ринтаро Окабэ из аниме «Врата Штейна»');
  });

  it('неизвестный персонаж — так и говорим', async () => {
    fakeApi(false, true);
    await renderAt('/character/999');
    expect(await screen.findByText('Такого персонажа нет', undefined, { timeout: 5000 })).toBeInTheDocument();
  });

  it('не число вместо id — «Такого тайтла нет»', async () => {
    fakeApi(false);
    await renderAt('/anime/steins-gate');
    expect(await screen.findByText('Такого тайтла нет')).toBeInTheDocument();
  });

  it('гость: данные из публичных ручек, вместо дневника — вход, личных запросов нет', async () => {
    const calls = fakeApi(false, true);
    await renderAt('/anime/5-steins-gate');
    expect(await screen.findByRole('heading', { level: 1, name: 'Врата Штейна' })).toBeInTheDocument();
    expect(await screen.findByRole('button', { name: 'Добавить в дневник' })).toBeInTheDocument();
    expect(await screen.findByRole('link', { name: 'Монстр' })).toHaveAttribute('href', '/anime/11-monster');
    const paths = calls.map((c) => c.path);
    expect(paths).toContain('/v1/public/titles/5');
    expect(paths.some((p) => p.startsWith('/v1/catalog/') || p.startsWith('/v1/me/'))).toBe(false);
  });
});
