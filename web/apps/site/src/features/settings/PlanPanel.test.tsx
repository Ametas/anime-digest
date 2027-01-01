import { commonResources, createI18n } from '@anime-hub/i18n';
import { UiProvider } from '@anime-hub/ui';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render, screen } from '@testing-library/react';
import { I18nextProvider } from 'react-i18next';
import { MemoryRouter } from 'react-router';
import { afterEach, describe, expect, it, vi } from 'vitest';
import site from '../../../locales/ru/site.json';
import { PlanPanel } from './PlanPanel';

afterEach(() => vi.unstubAllGlobals());

describe('«Тариф» в настройках', () => {
  it('тариф и остаток лимита из API, ссылка на страницу тарифа', async () => {
    vi.stubGlobal('fetch', async (input: RequestInfo | URL) => {
      const path = new URL((input as Request).url).pathname.replace('/api', '');
      const ok = (b: unknown) => new Response(JSON.stringify(b), { status: 200, headers: { 'content-type': 'application/json' } });
      if (path === '/v1/me/entitlements') return ok({ features: [], plan: { code: 'free', name: 'Free' } });
      if (path === '/v1/me/diary/summary') return ok({ counts: {}, total: 9, grouped: {}, grouped_total: 9, used: 9, limit: 50, remaining: 41 });
      return new Response('{}', { status: 404, headers: { 'content-type': 'application/problem+json' } });
    });
    const i18n = await createI18n({ ru: { ...commonResources.ru, site } });
    render(
      <I18nextProvider i18n={i18n}>
        <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
          <UiProvider><MemoryRouter><PlanPanel /></MemoryRouter></UiProvider>
        </QueryClientProvider>
      </I18nextProvider>,
    );
    expect(await screen.findByText('Free')).toBeInTheDocument();
    expect(await screen.findByText(/9 из 50 записей/)).toBeInTheDocument();
    expect(screen.getByRole('progressbar', { name: 'Занято записей' })).toBeInTheDocument();
    expect(screen.getByRole('link', { name: 'Тариф и оплата' })).toHaveAttribute('href', '/pro');
  });
});
