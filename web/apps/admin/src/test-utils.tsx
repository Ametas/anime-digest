import { commonResources, createI18n } from '@anime-hub/i18n';
import { UiProvider } from '@anime-hub/ui';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render } from '@testing-library/react';
import type { ReactNode } from 'react';
import { I18nextProvider } from 'react-i18next';
import { createMemoryRouter, RouterProvider } from 'react-router';
import { vi } from 'vitest';
import admin from '../locales/ru/admin.json';

export interface Call { method: string; path: string; query: string; body: unknown; headers: Headers }

type Handler = (call: Call) => { status?: number; body?: unknown; delay?: number } | undefined;

/** Подменяет `fetch`: обработчик получает метод, путь без `/api`, тело и заголовки; неизвестное — 404 problem+json. Возвращает журнал вызовов. */
export function stubApi(handler: Handler): Call[] {
  const calls: Call[] = [];
  vi.stubGlobal('fetch', async (input: RequestInfo | URL, init?: RequestInit) => {
    const req = input instanceof Request ? input : new Request(input, init);
    const text = await req.clone().text();
    const call: Call = { method: req.method, path: new URL(req.url).pathname.replace('/api', ''), query: new URL(req.url).search, body: text ? JSON.parse(text) : undefined, headers: req.headers };
    calls.push(call);
    const out = handler(call);
    if (!out) return new Response(JSON.stringify({ title: 'not found', code: 'not_found' }), { status: 404, headers: { 'content-type': 'application/problem+json' } });
    if (out.delay) await new Promise((resolve) => setTimeout(resolve, out.delay));
    const status = out.status ?? 200;
    return new Response(status === 204 ? null : JSON.stringify(out.body ?? {}), { status, headers: { 'content-type': status >= 400 ? 'application/problem+json' : 'application/json' } });
  });
  return calls;
}

/** Маршрутизатор с данными, как в приложении: экраны с несохранёнными правками держат переход через `useBlocker`. */
export async function renderApp(ui: ReactNode, route = '/') {
  const i18n = await createI18n({ ru: { ...commonResources.ru, admin } });
  const router = createMemoryRouter([{ path: '*', element: ui }], { initialEntries: [route] });
  return render(
    <I18nextProvider i18n={i18n}>
      <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
        <UiProvider><RouterProvider router={router} /></UiProvider>
      </QueryClientProvider>
    </I18nextProvider>,
  );
}

export const ME = { status: 200, body: { name: 'admin:tg42', telegram_id: 42 } };
