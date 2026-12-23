import { commonResources, createI18n } from '@anime-hub/i18n';
import { UiProvider } from '@anime-hub/ui';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import type { ReactNode } from 'react';
import { I18nextProvider } from 'react-i18next';
import { MemoryRouter } from 'react-router';
import { afterEach, expect, it, vi } from 'vitest';
import site from '../../../locales/ru/site.json';
import { ForYouBlock, PopularBlock, RandomBlock } from './index';

afterEach(() => vi.unstubAllGlobals());

const title = (id: number) => ({ id, name: `Тайтл ${id}`, name_orig: '', kind: 'tv', year: 2020, score: 8, sources: [] });
const rec = (id: number, extra: object = {}) => ({ title: title(id), tag: 'new', similar_to: [], matched_genres: [], matched_tags: [], ...extra });

/** Рисует блок на ответах API: функция вызывается на каждый запрос. */
async function show(ui: ReactNode, answers: Record<string, () => unknown>) {
  vi.stubGlobal('fetch', async (input: RequestInfo | URL) => {
    const request = input as Request;
    const body = answers[`${request.method} ${new URL(request.url).pathname.replace(/^\/api/, '')}`]?.();
    return new Response(JSON.stringify(body ?? {}), { status: body ? 200 : 404, headers: { 'content-type': 'application/json' } });
  });
  const i18n = await createI18n({ ru: { ...commonResources.ru, site } });
  return render(
    <I18nextProvider i18n={i18n}>
      <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
        <UiProvider><MemoryRouter>{ui}</MemoryRouter></UiProvider>
      </QueryClientProvider>
    </I18nextProvider>,
  );
}
const rowOf = async (name: string) => (await screen.findByRole('button', { name })).closest('li')!;

it('популярное: число зрителей только там, где его прислал API, и статус в дневнике', async () => {
  await show(<PopularBlock />, { 'GET /v1/site/popular': () => ({ items: [{ title: title(1), watchers: 5, status: null }, { title: title(2), watchers: null, status: 'watching' }] }) });
  expect(await rowOf('Тайтл 1')).toHaveTextContent('сегодня смотрят 5 человек');
  const second = await rowOf('Тайтл 2');
  expect(second).toHaveTextContent('2020 · оценка 8');
  expect(second).not.toHaveTextContent('смотрят');
  expect(within(second).getByText('в дневнике: смотрю')).toBeInTheDocument();
});

it('сбой не выдаётся за пустой список', async () => {
  await show(<PopularBlock />, {});
  expect(await screen.findByRole('alert')).toHaveTextContent('Не удалось загрузить тайтлы');
});

it('для вас: три совета с объяснением; рекомендации выключены — блока нет', async () => {
  const long = { similar_to: ['Монстр', 'Берсерк'], watched_with: 'Ван-Пис', matched_genres: ['драма', 'детектив', 'триллер'] };
  const items = [rec(1, long), rec(2, { tag: 'in_plans' }), rec(3, { matched_genres: ['драма', 'детектив', 'триллер'] }), rec(4)];
  const { unmount } = await show(<ForYouBlock />, { 'GET /v1/me/recommendations': () => ({ items }) });
  // на главной — одна причина, а не всё сразу
  expect(within(await rowOf('Тайтл 1')).getByText('похоже на «Монстр»')).toBeInTheDocument();
  expect(within(await rowOf('Тайтл 3')).getByText('вы любите: драма и детектив')).toBeInTheDocument();
  expect(within(await rowOf('Тайтл 2')).getByText('в дневнике: в планах')).toBeInTheDocument();
  // четвёртый совет оставлен «Вашему вечеру»
  expect(screen.queryByText('Тайтл 4')).toBeNull();
  expect(screen.getByRole('link', { name: 'Все рекомендации' })).toHaveAttribute('href', '/recommendations');
  unmount();
  await show(<ForYouBlock />, {});
  expect(screen.getByRole('heading', { name: 'Для вас' })).toBeInTheDocument();
  await waitFor(() => expect(screen.queryByRole('heading', { name: 'Для вас' })).toBeNull());
});

it('случайное: добавленное сразу отмечено, новые тайтлы — только по кнопке', async () => {
  let asked = 0;
  await show(<RandomBlock />, {
    'GET /v1/site/random': () => ({ items: [title(++asked * 10)] }),
    'POST /v1/me/diary/entries': () => ({ created: true, entry: { title: title(10), status: 'planned', progress: 0 } }),
  });
  const row = await rowOf('Тайтл 10');
  await userEvent.click(within(row).getByRole('button', { name: 'Добавить в дневник: Тайтл 10' }));
  expect(await within(row).findByText('в дневнике: в планах')).toBeInTheDocument();
  expect(asked).toBe(1);
  await userEvent.click(screen.getByRole('button', { name: 'Другие' }));
  expect(await rowOf('Тайтл 20')).toBeInTheDocument();
  expect(screen.queryByText('Тайтл 10')).toBeNull();
});
