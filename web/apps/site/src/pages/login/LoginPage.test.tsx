import { commonResources, createI18n } from '@anime-hub/i18n';
import { UiProvider } from '@anime-hub/ui';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render, screen } from '@testing-library/react';
import { I18nextProvider } from 'react-i18next';
import { MemoryRouter } from 'react-router';
import { afterEach, describe, expect, it, vi } from 'vitest';
import site from '../../../locales/ru/site.json';
import { LoginPage } from './index';

afterEach(() => { vi.unstubAllGlobals(); document.documentElement.removeAttribute('data-enter'); });

describe('страница входа сайта', () => {
  it('стоит на каркасе приложения, берёт вид у публичного API и не просит тариф: сессии ещё нет', async () => {
    const paths: string[] = [];
    vi.stubGlobal('fetch', async (input: RequestInfo | URL) => {
      const path = new URL((input as Request).url).pathname.replace('/api', '');
      paths.push(path);
      const ok = (b: unknown) => new Response(JSON.stringify(b), { status: 200, headers: { 'content-type': 'application/json' } });
      if (path === '/v1/auth/telegram/widget') return ok({ bot_username: 'hub_bot', state: 's1' });
      if (path === '/v1/site/appearance') return ok({ holiday: 'auto', season: 'auto', fx: true, updated_at: '2026-12-01T00:00:00Z' });
      return new Response('{}', { status: 401, headers: { 'content-type': 'application/problem+json' } });
    });
    const i18n = await createI18n({ ru: { ...commonResources.ru, site } });
    const { container } = render(
      <I18nextProvider i18n={i18n}>
        <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
          <UiProvider><MemoryRouter><LoginPage /></MemoryRouter></UiProvider>
        </QueryClientProvider>
      </I18nextProvider>,
    );
    expect(screen.getByRole('heading', { level: 1, name: 'Anime Hub' })).toBeInTheDocument();
    expect(screen.getByRole('heading', { level: 3, name: 'Вход через Telegram' })).toBeInTheDocument();
    await vi.waitFor(() => expect(container.querySelector('script')?.dataset.telegramLogin).toBe('hub_bot'));
    await vi.waitFor(() => expect(paths).toContain('/v1/site/appearance'));
    expect(paths).not.toContain('/v1/me/entitlements');
  });
});
