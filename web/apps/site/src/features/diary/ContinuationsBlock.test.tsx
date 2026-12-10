import { commonResources, createI18n } from '@anime-hub/i18n';
import { UiProvider } from '@anime-hub/ui';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { I18nextProvider } from 'react-i18next';
import { MemoryRouter } from 'react-router';
import { afterEach, describe, expect, it, vi } from 'vitest';
import site from '../../../locales/ru/site.json';
import { ContinuationsBlock } from './ContinuationsBlock';

const brief = (id: number, name: string, extra: object = {}) => ({ id, name, name_orig: name, release_status: 'released', episodes_aired: 12, episodes_total: 12, kind: 'tv', year: 2024, sources: [], ...extra });
const item = (id: number, after: number, extra: object = {}) => ({
  title: brief(id, `Сезон ${id}`, { release_status: 'ongoing', episodes_aired: 9 }),
  after: brief(after, `Сезон ${after}`),
  in_progress: false,
  approximate: false,
  ...extra,
});

function fakeApi(response: () => Response) {
  const calls: { method: string; path: string; body: unknown }[] = [];
  const ok = (body: unknown) => new Response(JSON.stringify(body), { status: 200, headers: { 'content-type': 'application/json' } });
  vi.stubGlobal('fetch', async (input: RequestInfo | URL) => {
    const req = input as Request;
    const path = new URL(req.url).pathname.replace('/api', '');
    calls.push({ method: req.method, path, body: req.method === 'GET' ? null : await req.clone().json().catch(() => null) });
    if (path === '/v1/me') return ok({ user_id: 1, timezone: 'UTC' });
    if (path === '/v1/me/recommendations/continuations') return response();
    if (path === '/v1/me/diary/entries' && req.method === 'POST') return new Response('{}', { status: 201, headers: { 'content-type': 'application/json' } });
    return new Response('{}', { status: 404, headers: { 'content-type': 'application/problem+json' } });
  });
  return { calls, ok };
}

async function renderBlock() {
  const i18n = await createI18n({ ru: { ...commonResources.ru, site } });
  return render(
    <I18nextProvider i18n={i18n}>
      <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
        <UiProvider><MemoryRouter><ContinuationsBlock /></MemoryRouter></UiProvider>
      </QueryClientProvider>
    </I18nextProvider>,
  );
}

afterEach(() => vi.unstubAllGlobals());

describe('блок «Продолжения»', () => {
  it('показывает продолжение, чьё оно, состояние выхода и добавляет в дневник', async () => {
    const api = fakeApi(() => new Response(JSON.stringify({ items: [item(2, 1, { title: brief(2, 'Сезон 2', { release_status: 'ongoing', episodes_aired: 9 }), next_episode_at: '2026-12-13T14:30:00Z' }), item(4, 3, { in_progress: true, approximate: true })] }), { status: 200, headers: { 'content-type': 'application/json' } }));
    await renderBlock();
    expect(await screen.findByRole('heading', { name: 'Продолжения' })).toBeInTheDocument();
    expect(screen.getByText('Продолжение: Сезон 1')).toBeInTheDocument();
    expect(screen.getByText('Продолжение того, что вы смотрите: Сезон 3')).toBeInTheDocument();
    expect(await screen.findByText(/Выходит: 9 из 12 · следующая серия/)).toBeInTheDocument();
    expect(screen.getByText(/список может быть неполным/)).toBeInTheDocument();
    const [first] = screen.getAllByRole('button', { name: 'В дневник' });
    await userEvent.click(first as HTMLElement);
    await vi.waitFor(() => expect(api.calls.find((c) => c.method === 'POST')?.body).toMatchObject({ title_id: 2, status: 'planned' }));
  });

  it('пока функция выключена (404) или продолжений нет, блока нет', async () => {
    for (const response of [() => new Response('{}', { status: 404, headers: { 'content-type': 'application/problem+json' } }), () => new Response(JSON.stringify({ items: [] }), { status: 200, headers: { 'content-type': 'application/json' } })]) {
      const api = fakeApi(response);
      const { unmount } = await renderBlock();
      await vi.waitFor(() => expect(api.calls.some((c) => c.path === '/v1/me/recommendations/continuations')).toBe(true));
      await new Promise((r) => setTimeout(r, 30));
      expect(screen.queryByRole('heading', { name: 'Продолжения' })).toBeNull();
      unmount();
      vi.unstubAllGlobals();
    }
  });
});
