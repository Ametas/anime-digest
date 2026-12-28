import { commonResources, createI18n } from '@anime-hub/i18n';
import { UiProvider } from '@anime-hub/ui';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { I18nextProvider } from 'react-i18next';
import { MemoryRouter, useLocation } from 'react-router';
import { afterEach, expect, it, vi } from 'vitest';
import site from '../../../locales/ru/site.json';
import { ChannelFeed, MorningDigest } from './index';

afterEach(() => vi.unstubAllGlobals());

const post = (id: number, extra: object = {}) => ({
  id, rubric: 'news', author: 'aya', title: `Пост ${id}`, text: 'Короткий текст.', posted_at: '2026-12-22T15:00:00Z', url: `https://t.me/hub/${id}`, titles: [], ...extra,
});

function Where() {
  return <output aria-label="адрес">{useLocation().search}</output>;
}

/** Рисует дайджест и ленту рядом, как на главной; возвращает запросы. */
async function show(pages: Record<string, object>) {
  const calls: string[] = [];
  vi.stubGlobal('fetch', async (input: RequestInfo | URL) => {
    const { search, pathname } = new URL((input as Request).url);
    if (!pathname.endsWith('/site/channel')) return new Response(JSON.stringify(pages[pathname.replace(/^\/api/, '')] ?? {}), { status: 200, headers: { 'content-type': 'application/json' } });
    calls.push(search);
    return new Response(JSON.stringify(pages[search] ?? {}), { status: pages[search] ? 200 : 500, headers: { 'content-type': 'application/json' } });
  });
  const i18n = await createI18n({ ru: { ...commonResources.ru, site } });
  render(
    <I18nextProvider i18n={i18n}>
      <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
        <UiProvider><MemoryRouter><MorningDigest /><ChannelFeed /><Where /></MemoryRouter></UiProvider>
      </QueryClientProvider>
    </I18nextProvider>,
  );
  return calls;
}

it('показывает дайджест, посты с рубрикой и голосом, старые — по кнопке', async () => {
  const text = `${'слово '.repeat(90)}конец`;
  const calls = await show({
    '': {
      digest: post(9, { rubric: null, author: 'yuki', title: 'Доброе утро', text: 'Сегодня тихо.', reaction: { author: 'kai', text: 'Тихо? Сейчас разгоним!' } }), next: 7,
      posts: [post(8, { text, titles: [{ id: 5, name: 'Монстр', sources: [] }] }), post(7, { rubric: null, author: null, title: null, text: 'Пишу сам' })],
    },
    '?before=7': { digest: null, next: null, posts: [post(6)] },
  });
  const digest = (await screen.findByText('Доброе утро')).closest('article')!;
  expect(within(digest).getByText('Утренний дайджест')).toBeInTheDocument();
  expect(digest, 'появляется так же, как остальные блоки').toHaveAttribute('data-rise');
  expect(within(digest).getByText('Юки').parentElement).toHaveTextContent('Юкиархивариус');
  expect(within(digest).getByRole('figure')).toHaveTextContent('Тихо? Сейчас разгоним!Кай');
  // оба блока берут один ответ
  expect(calls).toEqual(['']);
  const news = screen.getByText('Пост 8').closest('article')!;
  expect(within(news).getByText('Новости')).toBeInTheDocument();
  expect(within(news).getByRole('link', { name: 'Открыть в Telegram' })).toHaveAttribute('href', 'https://t.me/hub/8');
  expect(within(news).queryByText(/конец/)).toBeNull();
  await userEvent.click(within(news).getByRole('button', { name: 'Читать дальше' }));
  expect(within(news).getByText(/конец/)).toBeInTheDocument();
  // тайтлы поста — слайдер обложек
  const slider = within(news).getByRole('group', { name: 'Тайтлы поста' });
  await userEvent.click(within(slider).getByRole('button', { name: 'Монстр' }));
  expect(screen.getByLabelText('адрес')).toHaveTextContent('?title=5');
  expect(within(screen.getByText('Пишу сам').closest('article')!).queryByRole('group')).toBeNull();
  expect(within(screen.getByText('Пишу сам').closest('article')!).getByText('Редакция')).toBeInTheDocument();
  await userEvent.click(screen.getByRole('button', { name: 'Более старые посты' }));
  expect(await screen.findByText('Пост 6')).toBeInTheDocument();
  expect(screen.queryByRole('button', { name: 'Более старые посты' })).toBeNull();
});

it('пустой канал и сбой не похожи друг на друга', async () => {
  await show({ '': { digest: null, posts: [], next: null } });
  expect(await screen.findByText('В паблике пока нет постов')).toBeInTheDocument();
  expect(screen.getByText('Сегодняшний выпуск появится здесь, как только выйдет в паблике.')).toBeInTheDocument();
});

it('при сбое говорит об ошибке', async () => {
  await show({});
  expect(await screen.findByRole('alert')).toHaveTextContent('Не удалось загрузить ленту');
});

it('нажатие на дайджест открывает тайтлы дня, каждый можно добавить в дневник', async () => {
  const row = (id: number, extra: object) => ({ title: { id, name: `Тайтл ${id}`, sources: [] }, episodes: [1], at: '2026-12-22T15:30:00Z', aired: false, dub: false, premiere: false, finale: false, status: null, ...extra });
  await show({
    '': { digest: post(9, { rubric: null, title: 'Доброе утро' }), posts: [], next: null },
    '/v1/me': { timezone: 'Europe/Moscow' },
    '/v1/site/channel/9/titles': { day: '2026-12-22', titles: [row(1, { episodes: [11, 12], finale: true }), row(2, { dub: true, aired: true, status: 'watching' })] },
  });
  await userEvent.click(await screen.findByRole('button', { name: 'Тайтлы выпуска' }));
  const sheet = await screen.findByRole('dialog', { name: 'Что сегодня выходит' });
  expect((await within(sheet).findAllByRole('heading', { level: 3 })).map((h) => h.textContent)).toEqual(['Уже с русской озвучкой', 'Ещё выйдут']);
  expect(await within(sheet).findByText('серии 11, 12 · 18:30 · финал')).toBeInTheDocument();
  expect(within(sheet).getByText('в дневнике: смотрю')).toBeInTheDocument();
  expect(within(sheet).getByRole('button', { name: 'Добавить в дневник: Тайтл 1' })).toBeInTheDocument();
  // тайтл открывается поверх списка, список в адресе остаётся
  await userEvent.click(within(sheet).getByRole('button', { name: 'Тайтл 1' }));
  expect(screen.getByLabelText('адрес')).toHaveTextContent('?issue=9&title=1');
});

it('кому русская озвучка не нужна, тем серия с ней — просто вышедшая', async () => {
  await show({
    '': { digest: post(9, { rubric: null, title: 'Доброе утро' }), posts: [], next: null },
    '/v1/me': { timezone: 'Europe/Moscow', ru_dubs: false },
    '/v1/site/channel/9/titles': { day: '2026-12-22', titles: [{ title: { id: 2, name: 'Тайтл 2', sources: [] }, episodes: [1], at: '2026-12-22T15:30:00Z', aired: true, dub: true, premiere: false, finale: false, status: null }] },
  });
  await userEvent.click(await screen.findByRole('button', { name: 'Тайтлы выпуска' }));
  const sheet = await screen.findByRole('dialog', { name: 'Что сегодня выходит' });
  await within(sheet).findByRole('button', { name: 'Тайтл 2' });
  expect(within(sheet).queryByRole('heading', { name: 'Уже с русской озвучкой' })).toBeNull();
});
