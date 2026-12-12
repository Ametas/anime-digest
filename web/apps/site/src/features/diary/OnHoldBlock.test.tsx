import { commonResources, createI18n } from '@anime-hub/i18n';
import { UiProvider } from '@anime-hub/ui';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { I18nextProvider } from 'react-i18next';
import { MemoryRouter } from 'react-router';
import { afterEach, describe, expect, it, vi } from 'vitest';
import site from '../../../locales/ru/site.json';
import { OnHoldBlock } from './OnHoldBlock';

const brief = (id: number, name: string, extra: object = {}) => ({ id, name, name_orig: name, release_status: 'released', episodes_aired: 12, episodes_total: 12, kind: 'tv', year: 2024, sources: [], ...extra });
const held = (id: number, progress: number, extra: object = {}) => ({ title: brief(id, `Тайтл ${id}`, extra), progress, held_at: '2026-12-01T10:00:00Z' });

function fakeApi(status: number, items: unknown[] = []) {
  const calls: { method: string; path: string; body: unknown }[] = [];
  vi.stubGlobal('fetch', async (input: RequestInfo | URL) => {
    const req = input as Request;
    const path = new URL(req.url).pathname.replace('/api', '');
    calls.push({ method: req.method, path, body: req.method === 'GET' ? null : await req.clone().json().catch(() => null) });
    const ok = (body: unknown, code = 200) => new Response(JSON.stringify(body), { status: code, headers: { 'content-type': code === 200 ? 'application/json' : 'application/problem+json' } });
    if (path === '/v1/me/recommendations/on-hold') return status === 200 ? ok({ items }) : ok({}, status);
    if (path.startsWith('/v1/me/diary/entries/') && req.method === 'PATCH') return ok({ completed_now: false });
    return ok({}, 404);
  });
  return calls;
}

async function renderBlock() {
  const i18n = await createI18n({ ru: { ...commonResources.ru, site } });
  return render(
    <I18nextProvider i18n={i18n}>
      <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
        <UiProvider><MemoryRouter><OnHoldBlock /></MemoryRouter></UiProvider>
      </QueryClientProvider>
    </I18nextProvider>,
  );
}

afterEach(() => vi.unstubAllGlobals());

describe('блок «Вернуться к отложенному»', () => {
  it('показывает, на какой серии остановились, и возвращает тайтл в «Смотрю»', async () => {
    const calls = fakeApi(200, [held(1, 5), held(2, 3, { episodes_total: null })]);
    await renderBlock();
    expect(await screen.findByRole('heading', { name: 'Вернуться к отложенному' })).toBeInTheDocument();
    expect(screen.getByText('Остановились на серии 5 из 12')).toBeInTheDocument();
    expect(screen.getByText('Просмотрено серий: 3')).toBeInTheDocument();
    await userEvent.click(screen.getAllByRole('button', { name: 'Вернуться' })[0]!);
    const patch = calls.find((c) => c.method === 'PATCH');
    expect(patch?.path).toBe('/v1/me/diary/entries/1');
    expect(patch?.body).toEqual({ status: 'watching' });
  });

  it('без отложенного и при выключенной функции блока нет', async () => {
    for (const [status, items] of [[200, []], [404, []]] as const) {
      const calls = fakeApi(status, [...items]);
      const { unmount } = await renderBlock();
      await vi.waitFor(() => expect(calls.some((c) => c.path === '/v1/me/recommendations/on-hold')).toBe(true));
      await new Promise((r) => setTimeout(r, 30));
      expect(screen.queryByRole('heading', { name: 'Вернуться к отложенному' })).toBeNull();
      unmount();
    }
  });
});
